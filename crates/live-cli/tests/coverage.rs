#![allow(clippy::unwrap_used)]

use chrono::{TimeZone, Utc};
use chrono_tz::America;
use live_cli::channel_list;
use live_cli::coverage::{Coverage, EventSlots, report};
use live_events::EventClock;

fn fixture() -> Coverage {
    let channels = channel_list::parse(include_str!("fixtures/channels.m3u"));
    let now = Utc.with_ymd_and_hms(2026, 12, 10, 15, 0, 0).unwrap();
    report(&channels, &EventClock::new(America::New_York, now))
}

#[test]
fn counts_event_slots_by_outcome() {
    assert_eq!(
        fixture(),
        Coverage {
            channels: 9,
            with_tvg_id: 3,
            event_zone: "America/New_York".into(),
            event_slots: EventSlots {
                total: 6,
                programme: 2,
                title_only: 1,
                empty_slot: 2,
                placeholder_date: 1,
            },
            other_channels: 3,
        }
    );
}

#[test]
fn text_report_has_shares_and_the_zone() {
    let text = fixture().to_string();
    assert!(
        text.contains("Event-slot guide                             3   33.3%"),
        "{text}"
    );
    assert!(
        text.ends_with("Event times read as America/New_York\n"),
        "{text}"
    );
}

#[test]
fn json_report_names_every_count() {
    let json = serde_json::to_value(fixture()).unwrap();
    assert_eq!(json["event_slots"]["placeholder_date"], 1);
    assert_eq!(json["other_channels"], 3);
}
