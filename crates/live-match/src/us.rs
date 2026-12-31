use std::sync::LazyLock;

use live_model::Channel;
use live_xmltv::GuideChannel;
use regex::Regex;

use crate::{
    Feed, GuideIndex, GuideRef, Matcher, country::prefix_country, guide_country, name, name_key,
};

static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:\|\s*usa?\s*\||usa?\s*[:|]|usa\s+)\s*(?<station>[^|:]+)$")
        .unwrap_or_else(|e| panic!("{e}"))
});

static GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:\|\s*)?usa?\s*\|\s*|am\s*\|\s*usa\s+)(.+)$")
        .unwrap_or_else(|e| panic!("{e}"))
});

static DELAY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\+\s*\d|\b(?:time ?shift|delay(?:ed)?)\b").unwrap_or_else(|e| panic!("{e}"))
});

fn group_conflict(group: &str) -> bool {
    let category = GROUP
        .captures(group.trim())
        .and_then(|c| c.get(1))
        .map_or(group, |m| m.as_str());
    let lower = category.to_ascii_lowercase();
    lower.contains("24/7")
        || lower.contains("24x7")
        || lower.split(|c: char| !c.is_ascii_alphabetic()).any(|word| {
            matches!(
                word,
                "ppv" | "event" | "events" | "fast" | "loop" | "loops" | "choice" | "vod"
            ) || prefix_country(word).is_some_and(|c| c != "us")
        })
}

pub(crate) struct Evidence<'a> {
    pub(crate) native: Option<&'a GuideRef>,
    edition: Feed,
    short: bool,
    conflict: bool,
    variant: bool,
}

impl<'a> Evidence<'a> {
    pub(crate) fn new(channel: &Channel, index: &'a GuideIndex) -> Self {
        let (edition, short) = name::terminal_feed(&channel.name);
        let us = LABEL.is_match(channel.name.trim());
        let id = channel.tvg_id.as_deref().unwrap_or_default();
        let conflict = us
            && (guide_country(id).is_some_and(|country| country != "us")
                || channel.group.as_deref().is_some_and(group_conflict)
                || DELAY.is_match(&channel.name)
                || matches!(
                    (edition, id_edition(id)),
                    (Feed::West, Feed::East) | (Feed::East, Feed::West)
                ));
        let variant = us && name::has_variant(&channel.name);
        let native = if conflict || variant {
            None
        } else {
            scheduled_station(channel, index)
        };
        Self {
            native,
            edition,
            short,
            conflict,
            variant,
        }
    }

    pub(crate) fn allows_name_shift(&self) -> bool {
        self.edition == Feed::West && !self.short
    }

    pub(crate) fn allows(
        &self,
        index: &GuideIndex,
        guide: &GuideRef,
        matcher: Matcher,
        shift: i8,
    ) -> bool {
        if self.conflict && matcher != Matcher::AnyName {
            return false;
        }
        let by_name = matches!(
            matcher,
            Matcher::CountryName | Matcher::FastName | Matcher::FeedVariant
        );
        if by_name
            && (self.variant
                || (self.short && self.edition == Feed::West && self.native != Some(guide)))
        {
            return false;
        }
        let Some(station) = index.us_station(guide) else {
            return true;
        };
        let Some(edition) = station.edition else {
            return false;
        };
        if self.edition == Feed::West && shift == 0 && edition != Feed::West {
            return false;
        }
        edition != Feed::West || (self.edition != Feed::East && shift == 0)
    }
}

fn id_edition(id: &str) -> Feed {
    let Some((stem, _)) = id.rsplit_once('.') else {
        return Feed::Main;
    };
    let stem = stem.trim_end_matches(')').to_ascii_lowercase();
    if stem.ends_with("west") || stem.ends_with("pacific") {
        Feed::West
    } else if stem.ends_with("east") {
        Feed::East
    } else {
        Feed::Main
    }
}

static STATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)^
        (?<base>[a-z0-9]+(?:\s+[a-z0-9]+)*?)
        (?:\s+(?:[uf]?hd|sd|4k))?
        (?:\s+(?:east|west|pacific|\((?:east|west|pacific|[ew])\)))?
        (?:\s+(?:[uf]?hd|sd|4k))?$",
    )
    .unwrap_or_else(|e| panic!("{e}"))
});

pub(crate) struct Station {
    pub(crate) edition: Option<Feed>,
    name: Option<String>,
}

impl Station {
    pub(crate) fn from_guide(guide: &GuideChannel) -> Self {
        let mut edition = Some(Feed::Main);
        for name in &guide.names {
            let feed = crate::name::terminal_feed(name).0;
            if feed != Feed::Main {
                edition = edition
                    .filter(|f| *f == Feed::Main || *f == feed)
                    .map(|_| feed);
            }
        }
        let mut names = guide.names.iter().map(|name| station_name(name));
        let name = names
            .next()
            .flatten()
            .filter(|first| names.all(|n| n.as_ref() == Some(first)));
        Self { edition, name }
    }
}

fn station_name(label: &str) -> Option<String> {
    let captures = STATION.captures(label.trim())?;
    let base = captures.name("base")?.as_str().to_ascii_lowercase();
    let generic = [
        "news",
        "sports",
        "tv",
        "network",
        "music",
        "kids",
        "movies",
        "channel",
        "family",
        "action",
        "comedy",
        "entertainment",
    ];
    if base.len() < 5
        || !base
            .split_whitespace()
            .any(|word| word.bytes().any(|b| b.is_ascii_alphabetic()) && !generic.contains(&word))
    {
        return None;
    }
    Some(base)
}

fn scheduled_station<'a>(channel: &Channel, index: &'a GuideIndex) -> Option<&'a GuideRef> {
    let id = channel.tvg_id.as_deref()?;
    let established_west = crate::us_relay(&channel.name)
        && crate::name::terminal_feed(&channel.name) == (Feed::West, false);
    if !channel
        .group
        .as_deref()
        .map_or(established_west, |group| GROUP.is_match(group.trim()))
        || guide_country(id).as_deref() != Some("us")
    {
        return None;
    }
    let name = LABEL
        .captures(channel.name.trim())?
        .name("station")?
        .as_str();
    let station = station_name(name)?;
    let key = name_key(name);
    let (stem, _) = id.rsplit_once('.')?;
    let stem = stem.to_ascii_lowercase();
    let base = station.replace(' ', "");
    let suffix = stem.strip_prefix(&base)?;
    if !matches!(
        (key.feed, suffix),
        (_, "") | (Feed::East, "east") | (Feed::West, "west" | "pacific")
    ) {
        return None;
    }
    let mut found = index
        .by_name(&key.key)
        .filter(|g| !g.fast && index.is_scheduled(&g.id))
        .filter(|g| {
            index
                .us_station(g)
                .is_some_and(|s| s.name.as_ref() == Some(&station))
        });
    let only = found.next()?;
    found.next().is_none().then_some(only)
}
