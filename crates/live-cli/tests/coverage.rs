#![allow(clippy::unwrap_used)]

use chrono::{TimeZone, Utc};
use chrono_tz::America;
use live_cli::coverage::{Coverage, EventSlots, GuideMatches, Guides, report};
use live_cli::{channel_list, guides};
use live_events::EventClock;
use live_match::{Override, Overrides};

fn clock() -> EventClock {
    let now = Utc.with_ymd_and_hms(2026, 12, 10, 15, 0, 0).unwrap();
    EventClock::new(America::New_York, now)
}

fn fixture() -> Coverage {
    let channels = channel_list::parse(include_str!("fixtures/channels.m3u"));
    report(&channels, &clock(), None)
}

fn with_guide(overrides: &str) -> Coverage {
    let channels = channel_list::parse(include_str!("fixtures/channels.m3u"));
    let guide = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/guide.xml");
    let index = guides::index(&[guide], &[], clock().now).unwrap();
    let overrides = Overrides::new(serde_json::from_str::<Vec<Override>>(overrides).unwrap());
    let guides = Guides {
        index: &index,
        overrides: &overrides,
    };
    report(&channels, &clock(), Some(&guides))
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
            guides: None,
        }
    );
}

#[test]
fn guide_matches_are_counted_by_confidence() {
    let coverage = with_guide("[]");
    assert_eq!(
        coverage.guides,
        Some(GuideMatches {
            guide_channels: 3,
            tvg_id: 1,
            call_sign: 1,
            suggested: 1,
            scheduled_24h: 1,
            ..GuideMatches::default()
        })
    );
    assert_eq!(coverage.guided(), 5);
    assert_eq!(coverage.guided_24h(), 4);
    let text = coverage.to_string();
    assert!(text.contains("Suggested, medium confidence"), "{text}");
    assert!(text.contains("Guide from events and matches"), "{text}");
}

#[test]
fn overrides_replace_suggestions() {
    let coverage = with_guide(r#"[{"stream_id": "8", "choice": "no_guide"}]"#);
    let guides = coverage.guides.unwrap();
    assert_eq!((guides.suggested, guides.no_guide), (0, 1));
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

#[test]
fn rows_print_one_row_per_linear_channel() {
    let channels = channel_list::parse(include_str!("fixtures/channels.m3u"));
    let guide = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/guide.xml");
    let index = guides::index(&[guide], &[], clock().now).unwrap();
    let overrides = Overrides::default();
    let tsv = live_cli::coverage::rows(
        &channels,
        &clock(),
        &Guides {
            index: &index,
            overrides: &overrides,
        },
    );
    let rows: Vec<&str> = tsv.lines().collect();
    assert_eq!(rows.len(), 4, "{tsv}");
    assert_eq!(
        rows[2],
        "1\tXX | SPRINGFIELD | FOX - WXXX\tapplied\tCallSign\tWXXX-DT.us_locals1\t0"
    );
    assert!(
        rows[3].contains("\tsuggested\tAnyName\tClassicSitcom.uk\t"),
        "{tsv}"
    );
}
