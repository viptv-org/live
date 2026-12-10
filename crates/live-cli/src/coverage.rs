use std::fmt;

use live_events::{Emptiness, EventClock, EventGuide, guide};
use live_model::Channel;
use serde::Serialize;

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Coverage {
    pub channels: usize,
    pub with_tvg_id: usize,
    pub event_zone: String,
    pub event_slots: EventSlots,
    pub other_channels: usize,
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
    pub fn guided(&self) -> usize {
        self.event_slots.programme + self.event_slots.title_only
    }

    pub fn nothing_scheduled(&self) -> usize {
        self.event_slots.empty_slot + self.event_slots.placeholder_date
    }
}

pub fn report(channels: &[Channel], clock: &EventClock) -> Coverage {
    let mut coverage = Coverage {
        channels: channels.len(),
        event_zone: clock.zone.name().to_owned(),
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
        writeln!(
            f,
            "{:<38}{:>8}{:>8}",
            "Event-slot guide",
            self.guided(),
            share(self.guided(), n)
        )?;
        writeln!(f, "Event times read as {}", self.event_zone)
    }
}
