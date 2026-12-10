#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::io::Cursor;

use chrono::DateTime;
use live_sources::{Connection, Http, Listing, LiveStream, Response, Xtream};

struct Fake {
    body: &'static str,
    status: u16,
    urls: RefCell<Vec<String>>,
}

impl Http for Fake {
    fn get(&self, url: &str, _: Option<&str>, _: Option<&str>) -> Result<Response, String> {
        self.urls.borrow_mut().push(url.to_owned());
        if self.status == 0 {
            return Err(format!("connect failed for {url}"));
        }
        Ok(Response {
            status: self.status,
            etag: None,
            last_modified: None,
            body: Box::new(Cursor::new(self.body.as_bytes().to_vec())),
        })
    }
}

fn fake(status: u16, body: &'static str) -> Fake {
    Fake {
        body,
        status,
        urls: RefCell::default(),
    }
}

fn connection() -> Connection {
    Connection {
        base: "https://provider.invalid:8080/".into(),
        username: "user name".into(),
        password: "p&ss".into(),
    }
}

#[test]
fn reads_live_streams_with_numeric_or_string_ids() {
    let http = fake(
        200,
        r#"[{"stream_id": 12, "name": "A", "epg_channel_id": "A.us"},
            {"stream_id": "13", "name": "B", "epg_channel_id": ""},
            {"name": "no id"}]"#,
    );
    let c = connection();
    let streams = Xtream::new(&c, &http).live_streams().unwrap();
    assert_eq!(
        streams,
        [
            LiveStream {
                stream_id: "12".into(),
                name: "A".into(),
                epg_channel_id: Some("A.us".into())
            },
            LiveStream {
                stream_id: "13".into(),
                name: "B".into(),
                epg_channel_id: None
            },
        ]
    );
    assert_eq!(
        http.urls.borrow()[0],
        "https://provider.invalid:8080/player_api.php?username=user%20name&password=p%26ss&action=get_live_streams"
    );
}

#[test]
fn reads_epg_listings_from_either_action() {
    let http = fake(
        200,
        r#"{"epg_listings": [
            {"start_timestamp": "1765368000", "stop_timestamp": "1765371600", "title": "QQ=="},
            {"start_timestamp": 1765371600, "stop_timestamp": 1765375200},
            {"start_timestamp": "5", "stop_timestamp": "5"},
            {"title": "no times"}]}"#,
    );
    let c = connection();
    let x = Xtream::new(&c, &http);
    let at = |s| DateTime::from_timestamp(s, 0).unwrap();
    let expected = [
        Listing {
            start: at(1_765_368_000),
            stop: at(1_765_371_600),
        },
        Listing {
            start: at(1_765_371_600),
            stop: at(1_765_375_200),
        },
    ];
    assert_eq!(x.simple_data_table("7").unwrap(), expected);
    assert_eq!(x.short_epg("7", Some(4)).unwrap(), expected);
    assert!(http.urls.borrow()[0].ends_with("&action=get_simple_data_table&stream_id=7"));
    assert!(http.urls.borrow()[1].ends_with("&action=get_short_epg&stream_id=7&limit=4"));
}

#[test]
fn errors_never_carry_the_host_or_credentials() {
    let c = connection();
    for http in [fake(0, ""), fake(403, ""), fake(200, "<html>")] {
        let error = Xtream::new(&c, &http).live_streams().unwrap_err();
        for secret in ["provider.invalid", "user", "p&ss", "p%26ss"] {
            assert!(!error.contains(secret), "{error}");
        }
    }
}
