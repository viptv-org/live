use std::fmt::{self, Write as _};

use live_events::{Emptiness, EventClock, EventGuide, guide};
use live_match::{GuideIndex, Matcher, Overrides, Resolution, resolve};
use live_model::Channel;
use serde::Serialize;

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Coverage {
    pub channels: usize,
    pub with_tvg_id: usize,
    pub event_zone: String,
    pub event_slots: EventSlots,
    pub other_channels: usize,
    pub guides: Option<GuideMatches>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct GuideMatches {
    pub guide_channels: usize,
    pub tvg_id: usize,
    pub feed_variant: usize,
    pub call_sign: usize,
    pub country_name: usize,
    pub fast_name: usize,
    pub suggested: usize,
    pub pinned: usize,
    pub no_guide: usize,
    pub unmatched: usize,
    pub scheduled_24h: usize,
}

impl GuideMatches {
    pub fn applied(&self) -> usize {
        self.tvg_id + self.feed_variant + self.call_sign + self.country_name + self.fast_name
    }

    fn count(&mut self, resolution: &Resolution, index: &GuideIndex) {
        let guide = match resolution {
            Resolution::Applied(m) if m.confidence() == live_match::Confidence::High => {
                Some(m.guide.id.as_str())
            }
            Resolution::Pinned(id) => Some(id.as_str()),
            _ => None,
        };
        if guide.is_some_and(|id| index.is_scheduled(id)) {
            self.scheduled_24h += 1;
        }
        match resolution {
            Resolution::Applied(m) => match m.matcher {
                Matcher::TvgId => self.tvg_id += 1,
                Matcher::FeedVariant => self.feed_variant += 1,
                Matcher::CallSign => self.call_sign += 1,
                Matcher::CountryName => self.country_name += 1,
                Matcher::FastName => self.fast_name += 1,
                Matcher::AnyName => self.suggested += 1,
            },
            Resolution::Suggested(_) => self.suggested += 1,
            Resolution::Pinned(_) => self.pinned += 1,
            Resolution::NoGuide => self.no_guide += 1,
            Resolution::Unmatched => self.unmatched += 1,
        }
    }
}

pub struct Guides<'a> {
    pub index: &'a GuideIndex,
    pub overrides: &'a Overrides,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct EventSlots {
    pub total: usize,
    pub programme: usize,
    pub title_only: usize,
    pub empty_slot: usize,
    pub placeholder_date: usize,
}

impl Coverage {
    pub fn event_guided(&self) -> usize {
        self.event_slots.programme + self.event_slots.title_only
    }

    pub fn guided(&self) -> usize {
        self.event_guided() + self.guides.as_ref().map_or(0, |g| g.applied() + g.pinned)
    }

    pub fn guided_24h(&self) -> usize {
        self.event_guided() + self.guides.as_ref().map_or(0, |g| g.scheduled_24h)
    }

    pub fn nothing_scheduled(&self) -> usize {
        self.event_slots.empty_slot + self.event_slots.placeholder_date
    }
}

pub fn report(channels: &[Channel], clock: &EventClock, guides: Option<&Guides<'_>>) -> Coverage {
    let mut coverage = Coverage {
        channels: channels.len(),
        event_zone: clock.zone.name().to_owned(),
        guides: guides.map(|g| GuideMatches {
            guide_channels: g.index.len(),
            ..GuideMatches::default()
        }),
        ..Coverage::default()
    };
    for channel in channels {
        if channel.tvg_id.is_some() {
            coverage.with_tvg_id += 1;
        }
        let slots = &mut coverage.event_slots;
        match guide(channel, clock) {
            None => {
                coverage.other_channels += 1;
                if let (Some(g), Some(matches)) = (guides, coverage.guides.as_mut()) {
                    matches.count(&resolve(channel, g.index, g.overrides), g.index);
                }
                continue;
            }
            Some(EventGuide::Programme(_)) => slots.programme += 1,
            Some(EventGuide::Untimed { .. }) => slots.title_only += 1,
            Some(EventGuide::NothingScheduled(Emptiness::EmptySlot)) => slots.empty_slot += 1,
            Some(EventGuide::NothingScheduled(Emptiness::PlaceholderDate)) => {
                slots.placeholder_date += 1;
            }
        }
        slots.total += 1;
    }
    coverage
}

pub fn rows(channels: &[Channel], clock: &EventClock, guides: &Guides<'_>) -> String {
    let mut out = String::from("stream_id\tname\tresolution\tmatcher\tguide\tshift_hours\n");
    for channel in channels.iter().filter(|c| guide(c, clock).is_none()) {
        let (resolution, matcher, guide_id, shift) =
            match resolve(channel, guides.index, guides.overrides) {
                Resolution::Applied(m) => (
                    "applied",
                    format!("{:?}", m.matcher),
                    m.guide.id,
                    m.shift_hours,
                ),
                Resolution::Suggested(m) => (
                    "suggested",
                    format!("{:?}", m.matcher),
                    m.guide.id,
                    m.shift_hours,
                ),
                Resolution::Pinned(id) => ("pinned", String::new(), id, 0),
                Resolution::NoGuide => ("no_guide", String::new(), String::new(), 0),
                Resolution::Unmatched => ("unmatched", String::new(), String::new(), 0),
            };
        let _ = writeln!(
            out,
            "{}\t{}\t{resolution}\t{matcher}\t{guide_id}\t{shift}",
            channel.id,
            channel.name.replace('\t', " ")
        );
    }
    out
}

fn share(part: usize, whole: usize) -> String {
    if whole == 0 {
        return "-".to_owned();
    }
    #[allow(clippy::cast_precision_loss)]
    let percent = part as f64 * 100.0 / whole as f64;
    format!("{percent:.1}%")
}

impl fmt::Display for Coverage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.channels;
        let e = &self.event_slots;
        let rows = [
            ("Channels", n),
            ("With a tvg-id", self.with_tvg_id),
            ("Event slots", e.total),
            ("  Programme from name", e.programme),
            ("  Title only", e.title_only),
            ("  Nothing scheduled: empty slot", e.empty_slot),
            ("  Nothing scheduled: placeholder date", e.placeholder_date),
            ("Other channels", self.other_channels),
        ];
        for (label, count) in rows {
            writeln!(f, "{label:<38}{count:>8}{:>8}", share(count, n))?;
        }
        let row = |f: &mut fmt::Formatter<'_>, label: &str, count: usize| {
            writeln!(f, "{label:<38}{count:>8}{:>8}", share(count, n))
        };
        row(f, "Event-slot guide", self.event_guided())?;
        if let Some(g) = &self.guides {
            writeln!(f, "{:<38}{:>8}", "Guide channels indexed", g.guide_channels)?;
            row(f, "Matched, high confidence", g.applied())?;
            row(f, "  tvg-id", g.tvg_id)?;
            row(f, "  West feed of a tvg-id (+3 h)", g.feed_variant)?;
            row(f, "  Call sign", g.call_sign)?;
            row(f, "  Name in the prefix country", g.country_name)?;
            row(f, "  Name of one FAST channel", g.fast_name)?;
            row(f, "Suggested, medium confidence", g.suggested)?;
            row(f, "Pinned by override", g.pinned)?;
            row(f, "No guide by override", g.no_guide)?;
            row(f, "Unmatched", g.unmatched)?;
            row(f, "Guide from events and matches", self.guided())?;
            row(f, "Matches with programmes in next 24 h", g.scheduled_24h)?;
            row(f, "Guide in the next 24 h", self.guided_24h())?;
        }
        writeln!(f, "Event times read as {}", self.event_zone)
    }
}
