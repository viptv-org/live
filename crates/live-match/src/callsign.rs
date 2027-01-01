use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

const CALL: &str = r"(?:[KW][A-Z]{2,3}|C[A-Z]{3})";
const SUB: &str = r"(?:-(?:DT|TV|LD|CD|LP|HD|D)(?P<sub>\d{1,2})?)?";

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).unwrap_or_else(|e| panic!("{pattern}: {e}"))
}

const NETWORKS: &str = r"(?:PBS\s+KIDS|ABC|CBS|NBC|FOX|CW|PBS|MNT|MYNETWORK|MYNET|MY ?TV|IND|INDEPENDENT|TELEMUNDO|UNIVISION|UNIMAS|ION|CBC|CTV|GLOBAL|CITY(?:TV)?|ME ?TV|COZI|ANTENNA ?TV|GRIT|BOUNCE|COMET|LAFF|HEROES)";

static AFTER_DASH: LazyLock<Regex> = LazyLock::new(|| {
    regex(&format!(
        r"\b{NETWORKS}(?:\s*\d+)?\s*[-–]\s*(?P<call>{CALL}){SUB}\s*(?:HD|FHD)?\s*$"
    ))
});
static IN_BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!(r"\(\s*(?P<call>{CALL}){SUB}\s*\)")));
static WHOLE: LazyLock<Regex> = LazyLock::new(|| regex(&format!(r"^(?P<call>{CALL}){SUB}$")));
static NETWORK_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"^(?:ABC|CBS|NBC|FOX|CW|PBS|MNT|MYN|ION|UNI|TEL|IND)(?P<call>[KW][A-Z]{3})$")
});
static NETWORK_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!(r"(?i)\b(?P<net>{NETWORKS})\b")));
static NON_LINEAR: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)\b(?:24/7|24-7|24x7|ppv|event|events|nfl\s+teams|nba\s+teams|mlb\s+teams|nhl\s+teams|vod|league\s+two|national\s+league)\b",
    )
});
static LOCAL_GROUP: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)\b(?:local|locals|regional|abc|cbs|nbc|fox|cw|pbs|mynet|my\s?tv|affiliate|cbc|ctv|global|citytv|usa\s+channels)\b",
    )
});
static NA_CONTEXT: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?i)(?:^|\b)(?:us|usa|ca|can|canada|united\s+states|north\s+america)(?:\b|$)")
});
static STATE_PIPE: LazyLock<Regex> = LazyLock::new(|| regex(r"^[A-Z]{2}\s*\|"));
static TOKEN_CALL: LazyLock<Regex> =
    LazyLock::new(|| regex(&format!(r"\b(?P<call>{CALL})(?P<sfx>{SUB})\b")));
static EPG_CALL: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)(?:^|[._-])(?:abc|cbs|nbc|fox|cw|pbs|my|mnt|ion|uni|tel|ind|news|cbc|ctv)?(?:\d{1,2})?(?P<call>[kw][a-z]{2,3}|c[a-z]{3})(?:(?:dt|d|tv|ld|cd)(?P<sub>\d{1,2})?)?(?:[._-]|$)",
    )
});
static BARE_EPG_CALL: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)^(?P<call>[kw][a-z]{2,3}|c[a-z]{3})(?:dt(?P<sub>\d{1,2})?)?$"));

const COMMON_WORDS: &[&str] = &[
    "CHAT", "CITY", "KEEN", "KEEP", "KENS", "KEPT", "KICK", "KIDS", "KILL", "KIND", "KING", "KISS",
    "KITE", "KNOW", "KOIN", "KOLD", "KONG", "WAGE", "WAIT", "WAKE", "WALA", "WALK", "WALL", "WANE",
    "WANT", "WARM", "WARN", "WASH", "WAVE", "WAVY", "WEAK", "WEAR", "WEEK", "WELL", "WENT", "WERE",
    "WEST", "WETV", "WHAT", "WHEN", "WHOM", "WIDE", "WIFE", "WILD", "WILL", "WIND", "WINE", "WING",
    "WINK", "WINS", "WIRE", "WISE", "WISH", "WOLF", "WOOD", "WORD", "WORK", "WORN",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StationMatch {
    pub call_sign: String,
    pub subchannel: u8,
    pub network_hint: Option<String>,
    pub from_epg_id: bool,
}

pub fn call_sign(name: &str) -> Option<String> {
    extract_station(name, None, None).map(|s| s.call_sign)
}

pub fn extract_station(
    name: &str,
    group: Option<&str>,
    epg_id: Option<&str>,
) -> Option<StationMatch> {
    let group_str = group.unwrap_or_default();
    if NON_LINEAR.is_match(name) || NON_LINEAR.is_match(group_str) {
        return None;
    }

    let net_hint = extract_network_hint(name).or_else(|| extract_network_hint(group_str));
    let upper = name.to_uppercase();

    for re in [&AFTER_DASH, &IN_BRACKETS] {
        for captures in re.captures_iter(&upper) {
            if let Some(call) = station_call(&captures) {
                let sub = parse_sub(&captures);
                return Some(StationMatch {
                    call_sign: call.to_owned(),
                    subchannel: sub,
                    network_hint: net_hint,
                    from_epg_id: false,
                });
            }
        }
    }

    let in_local_cat = LOCAL_GROUP.is_match(group_str)
        && (NA_CONTEXT.is_match(group_str)
            || NA_CONTEXT.is_match(name)
            || STATE_PIPE.is_match(name.trim()));
    let has_broadcast_context = in_local_cat || net_hint.is_some();

    let mut best: Option<(String, u8)> = None;
    for captures in TOKEN_CALL.captures_iter(&upper) {
        let Some(call_match) = captures.name("call") else {
            continue;
        };
        let call = call_match.as_str();
        if call == "WEST" || !live_regions::is_known_any_broadcast_call_sign(call) {
            continue;
        }
        let sfx = captures.name("sfx").map_or("", |m| m.as_str());
        let has_suffix = sfx.starts_with('-');
        let start = call_match.start();
        let end = call_match.end();
        let in_parens = start > 0
            && end < upper.len()
            && upper.as_bytes()[start - 1] == b'('
            && upper.as_bytes()[end] == b')';

        if COMMON_WORDS.contains(&call) {
            if !(in_local_cat || in_parens || has_suffix || net_hint.is_some()) {
                continue;
            }
            if !in_parens && !has_suffix && name.get(start..end).is_some_and(|orig| orig != call) {
                continue;
            }
        } else if !(has_broadcast_context || in_parens || has_suffix) {
            continue;
        }

        let sub = parse_sub(&captures);
        let replace = best
            .as_ref()
            .is_none_or(|(_, prev_sub)| sub > 0 && *prev_sub == 0);
        if replace || best.as_ref().is_some_and(|(_, prev_sub)| *prev_sub == sub) {
            best = Some((call.to_owned(), sub));
        }
    }

    if let Some((call, sub)) = best {
        return Some(StationMatch {
            call_sign: call,
            subchannel: sub,
            network_hint: net_hint,
            from_epg_id: false,
        });
    }

    if (in_local_cat || (net_hint.is_some() && NA_CONTEXT.is_match(name)))
        && let Some(raw_epg) = epg_id
        && let Some((call, sub)) = extract_epg_call_sign(raw_epg)
        && !COMMON_WORDS.contains(&call.as_str())
    {
        return Some(StationMatch {
            call_sign: call,
            subchannel: sub,
            network_hint: net_hint,
            from_epg_id: true,
        });
    }

    None
}

pub fn epg_id_conflicts_with_station(station: &StationMatch, epg_id: &str) -> bool {
    if station.from_epg_id {
        return false;
    }
    let Some((epg_call, epg_sub)) = extract_epg_call_sign(epg_id) else {
        return false;
    };
    if !epg_call.eq_ignore_ascii_case(&station.call_sign) {
        return true;
    }
    station.subchannel > 1 && epg_sub <= 1
}

pub(crate) fn extract_network_hint(text: &str) -> Option<String> {
    let raw = NETWORK_TOKEN.captures(text)?.name("net")?.as_str();
    let compact: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase();
    let canonical = match compact.as_str() {
        "PBSKIDS" => "PBS KIDS",
        "MNT" | "MYNET" | "MYNETWORK" | "MYTV" => "MYNET",
        "IND" | "INDEPENDENT" => "IND",
        "CITY" | "CITYTV" => "CITYTV",
        "METV" => "METV",
        "ANTENNATV" => "ANTENNA TV",
        other => other,
    };
    Some(canonical.to_owned())
}

fn extract_epg_call_sign(epg_id: &str) -> Option<(String, u8)> {
    let trimmed = epg_id.split('@').next().unwrap_or(epg_id).trim();
    if trimmed.len() < 4 {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let (stem, is_na_epg) = match lower.rsplit_once('.') {
        Some((before, ext)) => (
            before,
            matches!(ext, "us" | "us_locals1" | "us2" | "ca" | "ca2"),
        ),
        None => (lower.as_str(), BARE_EPG_CALL.is_match(&lower)),
    };
    if !is_na_epg {
        return None;
    }
    let captures = EPG_CALL.captures(stem)?;
    let call = captures.name("call")?.as_str().to_ascii_uppercase();
    if !live_regions::is_known_any_broadcast_call_sign(&call) {
        return None;
    }
    let sub = parse_sub(&captures);
    Some((call, sub))
}

fn station_call<'a>(captures: &regex::Captures<'a>) -> Option<&'a str> {
    let call = captures.name("call")?.as_str();
    (call != "WEST").then_some(call)
}

fn parse_sub(captures: &regex::Captures<'_>) -> u8 {
    captures
        .name("sub")
        .and_then(|s| s.as_str().parse().ok())
        .unwrap_or(0)
}

pub(crate) struct GuideCallSign {
    pub call: String,
    pub sub: u8,
    pub network: Option<String>,
}

pub(crate) fn guide_call_signs(id: &str, names: &[String]) -> Vec<GuideCallSign> {
    let mut found = Vec::new();
    let network = names.iter().find_map(|n| extract_network_hint(n));
    let stem = id.split('@').next().unwrap_or(id);
    let stem = stem
        .rsplit_once('.')
        .map_or(stem, |(s, _)| s)
        .to_uppercase();
    if let Some(c) = WHOLE
        .captures(&stem)
        .or_else(|| NETWORK_PREFIX.captures(&stem))
    {
        push(&mut found, &c, network.as_deref());
    } else {
        for part in stem.split('-') {
            if let Some(c) = WHOLE
                .captures(part)
                .or_else(|| NETWORK_PREFIX.captures(part))
            {
                push(&mut found, &c, network.as_deref());
            }
        }
    }
    for name in names {
        let name_net = extract_network_hint(name).or_else(|| network.clone());
        if let Some(c) = IN_BRACKETS
            .captures_iter(&name.to_uppercase())
            .find(|c| station_call(c).is_some())
        {
            push(&mut found, &c, name_net.as_deref());
        }
    }
    found
}

fn push(found: &mut Vec<GuideCallSign>, c: &regex::Captures<'_>, network: Option<&str>) {
    let Some(call) = station_call(c) else { return };
    let sub = parse_sub(c);
    if let Some(existing) = found.iter_mut().find(|f| f.call == call && f.sub == sub) {
        if existing.network.is_none() && network.is_some() {
            existing.network = network.map(str::to_owned);
        }
        return;
    }
    found.push(GuideCallSign {
        call: call.to_owned(),
        sub,
        network: network.map(str::to_owned),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_call_sign_after_the_network_or_in_brackets() {
        assert_eq!(
            call_sign("GA | ATLANTA | FOX - WAGA").as_deref(),
            Some("WAGA")
        );
        assert_eq!(call_sign("ABC Miami 10 (WPLG)").as_deref(), Some("WPLG"));
        assert_eq!(
            call_sign("XX | TOWN | NBC - KXXX-DT HD").as_deref(),
            Some("KXXX")
        );
        assert_eq!(
            call_sign("CA | TORONTO | CBC - CBLT").as_deref(),
            Some("CBLT")
        );
    }

    #[test]
    fn matches_bare_formats_common_word_call_signs_and_epg_fallback() {
        let wood = extract_station("MI | Grand Rapids | NBC 8 WOOD", Some("US Locals"), None);
        assert_eq!(wood.as_ref().map(|s| s.call_sign.as_str()), Some("WOOD"));
        assert_eq!(
            wood.as_ref().and_then(|s| s.network_hint.as_deref()),
            Some("NBC")
        );

        let wise = extract_station("IN | Fort Wayne | CW 33 WISE", Some("US Locals"), None);
        assert_eq!(wise.as_ref().map(|s| s.call_sign.as_str()), Some("WISE"));

        let wotv = extract_station("USA: ABC WOTV BATTLE CREEK", Some("USA Locals"), None);
        assert_eq!(wotv.as_ref().map(|s| s.call_sign.as_str()), Some("WOTV"));

        let epg_only = extract_station("US: FOX 2 DETROIT", Some("US | FOX"), Some("foxwjbk.us"));
        assert_eq!(
            epg_only.as_ref().map(|s| s.call_sign.as_str()),
            Some("WJBK")
        );
        assert_eq!(epg_only.as_ref().map(|s| s.from_epg_id), Some(true));
    }

    #[test]
    fn rejects_non_linear_and_lowercase_common_words() {
        assert_eq!(
            extract_station("24/7 | Wood Working Classics", Some("US 24/7"), None),
            None
        );
        assert_eq!(
            extract_station("US | King of Queens", Some("US Entertainment"), None),
            None
        );
        assert_eq!(
            extract_station("NFL: Detroit Lions (WOOD)", Some("USA | NFL Teams"), None),
            None
        );
    }

    #[test]
    fn detects_conflicting_provider_epg_ids() {
        let wxmi = extract_station("US | FOX 17 WXMI", Some("US Locals"), Some("foxkfxa.us"));
        let Some(station) = wxmi else {
            panic!("expected WXMI");
        };
        assert!(epg_id_conflicts_with_station(&station, "foxkfxa.us"));
        assert!(!epg_id_conflicts_with_station(
            &station,
            "WXMI-DT.us_locals1"
        ));
    }

    #[test]
    fn ordinary_words_are_not_call_signs() {
        for name in [
            "US | WWE Network",
            "UK | Kids Zone",
            "Watch - Kino",
            "News (Weekend)",
        ] {
            assert_eq!(call_sign(name), None, "{name}");
        }
    }

    #[test]
    fn guide_entries_yield_call_signs_and_subchannels() {
        let calls = |id: &str, names: &[&str]| {
            let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
            guide_call_signs(id, &names)
                .into_iter()
                .map(|g| (g.call, g.sub))
                .collect::<Vec<_>>()
        };
        assert_eq!(calls("KXXX-DT.us_locals1", &[]), [("KXXX".to_owned(), 0)]);
        assert_eq!(
            calls("x.us_locals1", &["FOX (WXXX-DT2) Springfield, XX"]),
            [("WXXX".to_owned(), 2)]
        );
        assert_eq!(calls("FOXWAGA.us", &[]), [("WAGA".to_owned(), 0)]);
        assert_eq!(calls("CBCTown-CBXX.ca", &[]), [("CBXX".to_owned(), 0)]);
        assert!(calls("NewsChannel.us", &["News Channel"]).is_empty());
    }
}
