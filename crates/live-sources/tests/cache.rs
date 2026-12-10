#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::io::Cursor;

use chrono::{DateTime, Duration, TimeZone, Utc};
use live_sources::{Cache, Feed, Fetched, Http, Response};

type Seen = (Option<String>, Option<String>);

struct Fake {
    replies: RefCell<Vec<Result<(u16, &'static str), String>>>,
    seen: RefCell<Vec<Seen>>,
}

impl Fake {
    fn new(replies: Vec<Result<(u16, &'static str), String>>) -> Self {
        Self {
            replies: RefCell::new(replies.into_iter().rev().collect()),
            seen: RefCell::default(),
        }
    }
}

impl Http for Fake {
    fn get(&self, _: &str, etag: Option<&str>, modified: Option<&str>) -> Result<Response, String> {
        self.seen
            .borrow_mut()
            .push((etag.map(str::to_owned), modified.map(str::to_owned)));
        let (status, body) = self.replies.borrow_mut().pop().unwrap()?;
        Ok(Response {
            status,
            etag: Some("\"v1\"".into()),
            last_modified: Some("Thu, 10 Dec 2026 06:00:00 GMT".into()),
            body: Box::new(Cursor::new(body.as_bytes().to_vec())),
        })
    }
}

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 10, 6, 0, 0).unwrap()
}

fn feed() -> Feed {
    Feed::parse("epgshare01/epg_ripper_XX1.xml.gz").unwrap()
}

#[test]
fn feed_specs_resolve_to_public_guide_hosts_only() {
    let f = feed();
    assert_eq!(f.name, "epgshare01-epg_ripper_XX1.xml.gz");
    assert_eq!(
        f.url,
        "https://epgshare01.online/epgshare01/epg_ripper_XX1.xml.gz"
    );
    assert_eq!(
        Feed::parse("imjh/PlutoTV/us.xml.gz").unwrap().url,
        "https://i.mjh.nz/PlutoTV/us.xml.gz"
    );
    for bad in [
        "other/x.xml",
        "imjh/../x",
        "epgshare01/",
        "epgshare01/a?b=c",
        "nofeed",
    ] {
        assert!(Feed::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn fetches_then_revalidates_then_keeps_the_last_good_guide() {
    let dir = tempfile::tempdir().unwrap();
    let cache = Cache::new(dir.path());
    let http = Fake::new(vec![
        Ok((200, "<tv>one</tv>")),
        Ok((304, "")),
        Err("connection reset".into()),
        Ok((500, "oops")),
        Ok((200, "<tv>two</tv>")),
    ]);

    let first = cache.fetch(&feed(), &http, t0()).unwrap();
    assert!(matches!(first, Fetched::Updated(_)));
    assert_eq!(
        std::fs::read_to_string(first.path()).unwrap(),
        "<tv>one</tv>"
    );

    let soon = cache
        .fetch(&feed(), &http, t0() + Duration::hours(2))
        .unwrap();
    assert!(matches!(soon, Fetched::Fresh(_)));
    assert_eq!(http.seen.borrow().len(), 1);

    let later = t0() + Duration::hours(13);
    assert!(matches!(
        cache.fetch(&feed(), &http, later).unwrap(),
        Fetched::NotModified(_)
    ));
    assert_eq!(
        http.seen.borrow()[1],
        (
            Some("\"v1\"".to_owned()),
            Some("Thu, 10 Dec 2026 06:00:00 GMT".to_owned())
        )
    );

    for hours in [26, 27] {
        let stale = cache
            .fetch(&feed(), &http, t0() + Duration::hours(hours))
            .unwrap();
        assert!(matches!(stale, Fetched::Stale { .. }));
        assert_eq!(
            std::fs::read_to_string(stale.path()).unwrap(),
            "<tv>one</tv>"
        );
    }

    let updated = cache
        .fetch(&feed(), &http, t0() + Duration::hours(28))
        .unwrap();
    assert!(matches!(updated, Fetched::Updated(_)));
    assert_eq!(
        std::fs::read_to_string(updated.path()).unwrap(),
        "<tv>two</tv>"
    );
    assert!(
        !dir.path()
            .join("epgshare01-epg_ripper_XX1.xml.part")
            .exists()
    );
}

#[test]
fn first_fetch_failure_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let http = Fake::new(vec![Ok((404, "")), Ok((304, ""))]);
    assert!(Cache::new(dir.path()).fetch(&feed(), &http, t0()).is_err());
    assert!(Cache::new(dir.path()).fetch(&feed(), &http, t0()).is_err());
    assert_eq!(http.seen.borrow()[1], (None, None));
}
