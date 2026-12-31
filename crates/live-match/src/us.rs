use std::sync::LazyLock;

use live_model::Channel;
use regex::Regex;

use crate::{GuideIndex, GuideRef, guide_country, name_key};

static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:\|\s*usa?\s*\||usa?\s*[:|]|usa\s+)\s*(?<station>[^|:]+)$")
        .unwrap_or_else(|e| panic!("{e}"))
});

static GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(?:\|\s*)?usa?\s*\||am\s*\|\s*usa\s+)").unwrap_or_else(|e| panic!("{e}"))
});

pub(crate) fn scheduled_station<'a>(
    channel: &Channel,
    index: &'a GuideIndex,
) -> Option<&'a GuideRef> {
    let group = channel.group.as_deref()?;
    let id = channel.tvg_id.as_deref()?;
    if !GROUP.is_match(group.trim()) || guide_country(id).as_deref() != Some("us") {
        return None;
    }
    let name = LABEL
        .captures(channel.name.trim())?
        .name("station")?
        .as_str();
    let key = name_key(name);
    let (stem, _) = id.rsplit_once('.')?;
    let stem = stem.to_ascii_lowercase();
    if stem != key.base && stem != key.key {
        return None;
    }
    let mut found = index
        .by_name(&key.key)
        .filter(|g| !g.fast && g.country.as_deref() == Some("us") && index.is_scheduled(&g.id));
    let only = found.next()?;
    found.next().is_none().then_some(only)
}
