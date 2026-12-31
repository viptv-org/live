use std::sync::LazyLock;

use live_model::Channel;
use live_xmltv::GuideChannel;
use regex::Regex;

use crate::{Feed, GuideIndex, GuideRef, country::prefix_country, guide_country, name_key};

static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:\|\s*usa?\s*\||usa?\s*[:|]|usa\s+)\s*(?<station>[^|:]+)$")
        .unwrap_or_else(|e| panic!("{e}"))
});

static GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:\|\s*)?usa?\s*\|\s*|am\s*\|\s*usa\s+)([a-z][a-z &-]*)$")
        .unwrap_or_else(|e| panic!("{e}"))
});

fn linear_group(group: &str) -> bool {
    let Some(category) = GROUP.captures(group.trim()).and_then(|c| c.get(1)) else {
        return false;
    };
    category
        .as_str()
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .all(|word| {
            !matches!(
                word,
                "ppv" | "event" | "events" | "fast" | "loop" | "loops" | "choice" | "vod"
            ) && prefix_country(word).is_none()
        })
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

pub(crate) fn scheduled_station<'a>(
    channel: &Channel,
    index: &'a GuideIndex,
) -> Option<&'a GuideRef> {
    let id = channel.tvg_id.as_deref()?;
    let established_west = crate::us_relay(&channel.name)
        && crate::name::terminal_feed(&channel.name) == (Feed::West, false);
    if !channel
        .group
        .as_deref()
        .map_or(established_west, linear_group)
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
