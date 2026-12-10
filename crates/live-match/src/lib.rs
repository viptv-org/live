mod callsign;
mod country;
mod index;
mod name;
mod overrides;

use live_model::Channel;
use serde::Serialize;

pub use callsign::call_sign;
pub use country::{channel_country, guide_country};
pub use index::{GuideIndex, GuideRef};
pub use name::{Feed, NameKey, name_key};
pub use overrides::{Choice, Override, Overrides};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    High,
    Medium,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Matcher {
    TvgId,
    FeedVariant,
    CallSign,
    CountryName,
    AnyName,
}

impl Matcher {
    pub const ALL: [Self; 5] = [
        Self::TvgId,
        Self::FeedVariant,
        Self::CallSign,
        Self::CountryName,
        Self::AnyName,
    ];

    pub fn confidence(self) -> Confidence {
        match self {
            Self::AnyName => Confidence::Medium,
            _ => Confidence::High,
        }
    }
}

pub const WEST_SHIFT_HOURS: i8 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Match {
    pub guide: GuideRef,
    pub matcher: Matcher,
    pub shift_hours: i8,
}

impl Match {
    pub fn confidence(&self) -> Confidence {
        self.matcher.confidence()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    Applied(Match),
    Suggested(Match),
    Pinned(String),
    NoGuide,
    Unmatched,
}

pub fn resolve(channel: &Channel, index: &GuideIndex, overrides: &Overrides) -> Resolution {
    match overrides.choice(channel) {
        Some(Choice::Guide(id)) => return Resolution::Pinned(id.clone()),
        Some(Choice::NoGuide) => return Resolution::NoGuide,
        None => {}
    }
    match best(channel, index) {
        Some(m) if m.confidence() == Confidence::High => Resolution::Applied(m),
        Some(m) => Resolution::Suggested(m),
        None => Resolution::Unmatched,
    }
}

pub fn best(channel: &Channel, index: &GuideIndex) -> Option<Match> {
    let found = |guide: &GuideRef, matcher, shift_hours| Match {
        guide: guide.clone(),
        matcher,
        shift_hours,
    };
    if let Some(tvg_id) = channel.tvg_id.as_deref() {
        if let Some(g) = index.by_id(tvg_id) {
            return Some(found(g, Matcher::TvgId, 0));
        }
        if let Some(g) = index.by_loose_id(tvg_id) {
            return Some(found(g, Matcher::TvgId, 0));
        }
        if let Some(g) = west_base(tvg_id)
            .and_then(|base| index.by_id(&base).or_else(|| index.by_loose_id(&base)))
        {
            return Some(found(g, Matcher::FeedVariant, WEST_SHIFT_HOURS));
        }
    }
    if let Some(g) = call_sign(&channel.name).and_then(|c| index.by_call_sign(&c)) {
        return Some(found(g, Matcher::CallSign, 0));
    }
    let key = name_key(&channel.name);
    if key.key.is_empty() {
        return None;
    }
    let mut keys = vec![(key.key.clone(), 0)];
    if key.feed == Feed::West {
        keys.push((key.base.clone(), WEST_SHIFT_HOURS));
    }
    if let Some(country) = channel_country(&channel.name) {
        for (k, shift) in &keys {
            if let Some(g) = index
                .by_name(k)
                .find(|g| g.country.as_deref() == Some(country))
            {
                return Some(found(g, Matcher::CountryName, *shift));
            }
        }
    }
    keys.iter().find_map(|(k, shift)| {
        index
            .by_name(k)
            .next()
            .map(|g| found(g, Matcher::AnyName, *shift))
    })
}

fn west_base(tvg_id: &str) -> Option<String> {
    let id = tvg_id.split('@').next().unwrap_or(tvg_id);
    let (stem, suffix) = id.rsplit_once('.')?;
    let lower = stem.to_ascii_lowercase();
    ["pacific", "west"].iter().find_map(|feed| {
        let base = lower.strip_suffix(feed)?;
        let base = base.trim_end_matches(['-', '_', ' ']);
        (!base.is_empty()).then(|| format!("{}.{suffix}", &stem[..base.len()]))
    })
}

#[cfg(test)]
mod tests {
    use super::west_base;

    #[test]
    fn west_feed_ids_map_to_their_base() {
        assert_eq!(
            west_base("MovieChannelPacific.us").as_deref(),
            Some("MovieChannel.us")
        );
        assert_eq!(
            west_base("MovieChannel-West.us@HD").as_deref(),
            Some("MovieChannel.us")
        );
        assert_eq!(west_base("MovieChannel.us"), None);
        assert_eq!(west_base("West.us"), None);
    }
}
