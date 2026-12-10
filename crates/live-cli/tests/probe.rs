#![allow(clippy::unwrap_used)]

use chrono::{DateTime, Duration, TimeZone, Utc};
use live_cli::probe::{next_24h, schedule, spread};
use live_sources::{Listing, LiveStream};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 10, 12, 0, 0).unwrap()
}

fn at(h: i64, len: i64) -> Listing {
    Listing {
        start: now() + Duration::hours(h),
        stop: now() + Duration::hours(h + len),
    }
}

#[test]
fn next_24h_counts_programmes_overlapping_the_day() {
    let l = [at(-3, 1), at(-1, 2), at(5, 1), at(23, 2), at(24, 1)];
    assert_eq!(next_24h(&l, now()), 3);
}

#[test]
fn schedule_summarises_failures_reach_and_upcoming_programmes() {
    let results = vec![
        None,
        Some(vec![]),
        Some(vec![at(-1, 2), at(1, 1)]),
        Some(vec![at(0, 2), at(2, 46)]),
        Some(vec![at(-5, 1)]),
    ];
    let s = schedule(&results, now());
    assert_eq!(
        (s.sampled, s.failed, s.with_programmes, s.with_next_24h),
        (5, 1, 3, 2)
    );
    assert_eq!(s.programmes_next_24h, 4);
    assert!((s.median_hours_ahead - 2.0).abs() < 1e-9, "{s:?}");
    assert!((s.p90_hours_ahead - 48.0).abs() < 1e-9, "{s:?}");
}

#[test]
fn spread_samples_evenly_and_never_repeats() {
    let streams: Vec<LiveStream> = (0..10)
        .map(|i| LiveStream {
            stream_id: i.to_string(),
            name: String::new(),
            epg_channel_id: None,
        })
        .collect();
    let refs: Vec<&LiveStream> = streams.iter().collect();
    let ids = |n| {
        spread(&refs, n)
            .iter()
            .map(|s| s.stream_id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(5), ["0", "2", "4", "6", "8"]);
    assert_eq!(ids(50).len(), 10);
    assert!(ids(0).is_empty());
}
