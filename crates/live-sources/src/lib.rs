mod http;
mod xtream;

use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

pub use http::{Http, Response, UreqHttp};
pub use xtream::{Connection, Listing, LiveStream, Xtream};

pub const EPGSHARE01: &str = "https://epgshare01.online/epgshare01/";
pub const IMJH: &str = "https://i.mjh.nz/";
const MAX_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feed {
    pub name: String,
    pub url: String,
}

impl Feed {
    pub fn parse(spec: &str) -> Result<Self, Error> {
        let (source, path) = spec
            .split_once('/')
            .ok_or_else(|| Error::BadFeed(spec.to_owned()))?;
        let base = match source {
            "epgshare01" => EPGSHARE01,
            "imjh" => IMJH,
            _ => return Err(Error::BadFeed(spec.to_owned())),
        };
        let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/');
        if path.is_empty() || path.contains("..") || !path.chars().all(safe) {
            return Err(Error::BadFeed(spec.to_owned()));
        }
        Ok(Self {
            name: format!("{source}-{}", path.replace('/', "-")),
            url: format!("{base}{path}"),
        })
    }
}

#[derive(Debug)]
pub enum Error {
    BadFeed(String),
    Io(io::Error),
    Http(String),
    Status(u16),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadFeed(spec) => write!(
                f,
                "unknown feed {spec}: use epgshare01/<file> or imjh/<path>"
            ),
            Self::Io(e) => write!(f, "cache: {e}"),
            Self::Http(e) => write!(f, "fetch: {e}"),
            Self::Status(code) => write!(f, "fetch: HTTP {code}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Debug)]
pub enum Fetched {
    Fresh(PathBuf),
    NotModified(PathBuf),
    Updated(PathBuf),
    Stale { path: PathBuf, error: Error },
}

impl Fetched {
    pub fn path(&self) -> &Path {
        match self {
            Self::Fresh(p)
            | Self::NotModified(p)
            | Self::Updated(p)
            | Self::Stale { path: p, .. } => p,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Meta {
    url: String,
    etag: Option<String>,
    last_modified: Option<String>,
    checked: Option<DateTime<Utc>>,
}

pub struct Cache {
    pub dir: PathBuf,
    pub min_age: Duration,
}

impl Cache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            min_age: Duration::hours(12),
        }
    }

    pub fn path(&self, feed: &Feed) -> PathBuf {
        self.dir.join(&feed.name)
    }

    pub fn fetch(
        &self,
        feed: &Feed,
        http: &dyn Http,
        now: DateTime<Utc>,
    ) -> Result<Fetched, Error> {
        fs::create_dir_all(&self.dir)?;
        let path = self.path(feed);
        let meta_path = self.dir.join(format!("{}.meta.json", feed.name));
        let mut meta: Meta = fs::read(&meta_path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .filter(|m: &Meta| m.url == feed.url && path.exists())
            .unwrap_or_default();
        if meta.checked.is_some_and(|t| now - t < self.min_age) {
            return Ok(Fetched::Fresh(path));
        }
        let cached = !meta.url.is_empty();
        let (etag, modified) = if cached {
            (meta.etag.as_deref(), meta.last_modified.as_deref())
        } else {
            (None, None)
        };
        let outcome = http
            .get(&feed.url, etag, modified)
            .map_err(Error::Http)
            .and_then(|response| match response.status {
                304 if cached => Ok(None),
                200 => {
                    write_atomically(&path, response.body)?;
                    Ok(Some((response.etag, response.last_modified)))
                }
                code => Err(Error::Status(code)),
            });
        let fetched = match outcome {
            Ok(None) => Fetched::NotModified(path),
            Ok(Some((etag, last_modified))) => {
                meta = Meta {
                    url: feed.url.clone(),
                    etag,
                    last_modified,
                    checked: None,
                };
                Fetched::Updated(path)
            }
            Err(error) if cached => {
                return Ok(Fetched::Stale { path, error });
            }
            Err(error) => return Err(error),
        };
        meta.checked = Some(now);
        fs::write(
            &meta_path,
            serde_json::to_vec_pretty(&meta).map_err(io::Error::other)?,
        )?;
        Ok(fetched)
    }
}

fn write_atomically(path: &Path, body: Box<dyn Read + Send>) -> Result<(), Error> {
    let part = path.with_extension("part");
    let result = (|| {
        let mut out = fs::File::create(&part)?;
        let copied = io::copy(&mut body.take(MAX_BYTES + 1), &mut out)?;
        if copied > MAX_BYTES {
            return Err(io::Error::other("feed larger than 512 MB"));
        }
        out.flush()?;
        fs::rename(&part, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result.map_err(Error::Io)
}
