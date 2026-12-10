use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::Http;

const MAX_JSON: u64 = 64 * 1024 * 1024;
const MAX_XMLTV: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Clone, Deserialize)]
pub struct Connection {
    pub base: String,
    pub username: String,
    pub password: String,
}

impl Connection {
    pub fn redact(&self, text: &str) -> String {
        [
            &self.base,
            &self.username,
            &self.password,
            &encode(&self.username),
            &encode(&self.password),
        ]
        .iter()
        .filter(|s| s.len() >= 3)
        .fold(text.to_owned(), |t, s| t.replace(s.as_str(), "[redacted]"))
    }

    fn url(&self, path: &str, query: &[(&str, &str)]) -> String {
        let mut url = format!(
            "{}/{path}?username={}&password={}",
            self.base.trim_end_matches('/'),
            encode(&self.username),
            encode(&self.password)
        );
        for (k, v) in query {
            url.push('&');
            url.push_str(k);
            url.push('=');
            url.push_str(&encode(v));
        }
        url
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveStream {
    pub stream_id: String,
    pub name: String,
    pub epg_channel_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listing {
    pub start: DateTime<Utc>,
    pub stop: DateTime<Utc>,
}

pub struct Xtream<'a> {
    connection: &'a Connection,
    http: &'a dyn Http,
}

impl<'a> Xtream<'a> {
    pub fn new(connection: &'a Connection, http: &'a dyn Http) -> Self {
        Self { connection, http }
    }

    pub fn live_streams(&self) -> Result<Vec<LiveStream>, String> {
        let value = self.api(&[("action", "get_live_streams")])?;
        Ok(value
            .as_array()
            .map(|rows| rows.iter().filter_map(live_stream).collect())
            .unwrap_or_default())
    }

    pub fn short_epg(&self, stream_id: &str, limit: Option<u32>) -> Result<Vec<Listing>, String> {
        let limit = limit.map(|l| l.to_string());
        let mut query = vec![("action", "get_short_epg"), ("stream_id", stream_id)];
        if let Some(limit) = &limit {
            query.push(("limit", limit));
        }
        Ok(listings(&self.api(&query)?))
    }

    pub fn simple_data_table(&self, stream_id: &str) -> Result<Vec<Listing>, String> {
        let value = self.api(&[
            ("action", "get_simple_data_table"),
            ("stream_id", stream_id),
        ])?;
        Ok(listings(&value))
    }

    pub fn save_xmltv(&self, path: &Path) -> Result<u64, String> {
        let body = self.get("xmltv.php", &[])?;
        let mut out = File::create(path).map_err(|e| e.to_string())?;
        let copied = io::copy(&mut body.take(MAX_XMLTV), &mut out)
            .map_err(|e| self.connection.redact(&e.to_string()))?;
        Ok(copied)
    }

    fn api(&self, query: &[(&str, &str)]) -> Result<Value, String> {
        let mut body = Vec::new();
        self.get("player_api.php", query)?
            .take(MAX_JSON)
            .read_to_end(&mut body)
            .map_err(|e| self.connection.redact(&e.to_string()))?;
        serde_json::from_slice(&body)
            .map_err(|_| "provider answered with something other than JSON".to_owned())
    }

    fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Box<dyn Read + Send>, String> {
        let url = self.connection.url(path, query);
        let response = self
            .http
            .get(&url, None, None)
            .map_err(|e| self.connection.redact(&e.replace(&url, "[request]")))?;
        if response.status != 200 {
            return Err(format!("provider answered HTTP {}", response.status));
        }
        Ok(response.body)
    }
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn live_stream(row: &Value) -> Option<LiveStream> {
    Some(LiveStream {
        stream_id: text(row.get("stream_id")?)?,
        name: row.get("name").and_then(text).unwrap_or_default(),
        epg_channel_id: row.get("epg_channel_id").and_then(text),
    })
}

fn timestamp(value: Option<&Value>) -> Option<DateTime<Utc>> {
    let seconds: i64 = match value? {
        Value::String(s) => s.trim().parse().ok()?,
        Value::Number(n) => n.as_i64()?,
        _ => return None,
    };
    DateTime::from_timestamp(seconds, 0)
}

fn listings(value: &Value) -> Vec<Listing> {
    value
        .get("epg_listings")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let start = timestamp(row.get("start_timestamp"))?;
                    let stop = timestamp(row.get("stop_timestamp"))?;
                    (stop > start).then_some(Listing { start, stop })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
