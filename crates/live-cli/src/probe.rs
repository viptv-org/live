use std::collections::HashSet;
use std::fmt;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration as Pause;

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use live_sources::{Listing, LiveStream, Xtream};
use live_xmltv::Item;
use serde::Serialize;

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Schedule {
    pub sampled: usize,
    pub failed: usize,
    pub with_programmes: usize,
    pub with_next_24h: usize,
    pub programmes_next_24h: usize,
    pub median_hours_ahead: f64,
    pub p90_hours_ahead: f64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct XmltvSummary {
    pub bytes: u64,
    pub channels: usize,
    pub programmes: usize,
    pub channels_next_24h: usize,
    pub max_hours_ahead: f64,
    pub streams_next_24h: usize,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Probe {
    pub streams: usize,
    pub streams_with_epg_id: usize,
    pub sample_with_epg_id: Comparison,
    pub sample_without_epg_id: Comparison,
    pub xmltv: Option<XmltvSummary>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Comparison {
    pub short_epg: Schedule,
    pub simple_data_table: Schedule,
    pub gained_next_24h: usize,
}

pub struct Options<'a> {
    pub sample: usize,
    pub pause: Pause,
    pub xmltv_out: Option<&'a Path>,
    pub now: DateTime<Utc>,
}

pub fn run(xtream: &Xtream<'_>, options: &Options<'_>) -> Result<Probe> {
    let streams = xtream.live_streams().map_err(anyhow::Error::msg)?;
    let (with_id, without_id): (Vec<&LiveStream>, Vec<&LiveStream>) =
        streams.iter().partition(|s| s.epg_channel_id.is_some());
    let mut probe = Probe {
        streams: streams.len(),
        streams_with_epg_id: with_id.len(),
        ..Probe::default()
    };
    probe.sample_with_epg_id = compare(xtream, &spread(&with_id, options.sample), options);
    probe.sample_without_epg_id =
        compare(xtream, &spread(&without_id, options.sample / 4), options);
    if let Some(path) = options.xmltv_out {
        let bytes = xtream.save_xmltv(path).map_err(anyhow::Error::msg)?;
        probe.xmltv = Some(summarise_xmltv(path, bytes, &streams, options.now)?);
    }
    Ok(probe)
}

pub fn spread<'a>(items: &[&'a LiveStream], n: usize) -> Vec<&'a LiveStream> {
    if n == 0 || items.is_empty() {
        return Vec::new();
    }
    let n = n.min(items.len());
    (0..n).map(|i| items[i * items.len() / n]).collect()
}

fn compare(xtream: &Xtream<'_>, sample: &[&LiveStream], options: &Options<'_>) -> Comparison {
    let mut short = Vec::new();
    let mut table = Vec::new();
    for stream in sample {
        short.push(xtream.short_epg(&stream.stream_id, None).ok());
        sleep(options.pause);
        table.push(xtream.simple_data_table(&stream.stream_id).ok());
        sleep(options.pause);
    }
    let in_24h = |l: &Option<Vec<Listing>>| next_24h(l.as_deref().unwrap_or(&[]), options.now) > 0;
    let gained_next_24h = short
        .iter()
        .zip(&table)
        .filter(|(s, t)| !in_24h(s) && in_24h(t))
        .count();
    Comparison {
        short_epg: schedule(&short, options.now),
        simple_data_table: schedule(&table, options.now),
        gained_next_24h,
    }
}

pub fn next_24h(listings: &[Listing], now: DateTime<Utc>) -> usize {
    let end = now + Duration::hours(24);
    listings
        .iter()
        .filter(|l| l.stop > now && l.start < end)
        .count()
}

#[allow(clippy::cast_precision_loss)]
fn hours(d: Duration) -> f64 {
    d.num_minutes() as f64 / 60.0
}

pub fn schedule(results: &[Option<Vec<Listing>>], now: DateTime<Utc>) -> Schedule {
    let mut s = Schedule {
        sampled: results.len(),
        ..Schedule::default()
    };
    let mut ahead = Vec::new();
    for result in results {
        let Some(listings) = result else {
            s.failed += 1;
            continue;
        };
        if listings.is_empty() {
            continue;
        }
        s.with_programmes += 1;
        let upcoming = next_24h(listings, now);
        if upcoming > 0 {
            s.with_next_24h += 1;
        }
        s.programmes_next_24h += upcoming;
        if let Some(last) = listings.iter().map(|l| l.stop).max().filter(|t| *t > now) {
            ahead.push(hours(last - now));
        }
    }
    ahead.sort_by(f64::total_cmp);
    s.median_hours_ahead = percentile(&ahead, 50);
    s.p90_hours_ahead = percentile(&ahead, 90);
    s
}

fn percentile(sorted: &[f64], p: usize) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = (sorted.len() * p).div_ceil(100).max(1) - 1;
    (sorted[i] * 10.0).round() / 10.0
}

fn summarise_xmltv(
    path: &Path,
    bytes: u64,
    streams: &[LiveStream],
    now: DateTime<Utc>,
) -> Result<XmltvSummary> {
    let mut summary = XmltvSummary {
        bytes,
        ..XmltvSummary::default()
    };
    let end = now + Duration::hours(24);
    let mut scheduled = HashSet::new();
    let mut last = now;
    let reader = live_xmltv::open(path).context("opening the saved xmltv.php")?;
    for item in live_xmltv::Items::new(reader) {
        match item.context("reading the saved xmltv.php")? {
            Item::Channel(_) => summary.channels += 1,
            Item::Programme(p) => {
                summary.programmes += 1;
                let stop = p.stop.unwrap_or(p.start);
                last = last.max(stop);
                if stop > now && p.start < end {
                    scheduled.insert(p.channel.to_lowercase());
                }
            }
        }
    }
    summary.channels_next_24h = scheduled.len();
    summary.max_hours_ahead = (hours(last - now) * 10.0).round() / 10.0;
    summary.streams_next_24h = streams
        .iter()
        .filter(|s| {
            s.epg_channel_id
                .as_deref()
                .is_some_and(|id| scheduled.contains(&id.to_lowercase()))
        })
        .count();
    Ok(summary)
}

impl fmt::Display for Schedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:>6}{:>8}{:>8}{:>8}{:>10}{:>9.1}{:>9.1}",
            self.sampled,
            self.failed,
            self.with_programmes,
            self.with_next_24h,
            self.programmes_next_24h,
            self.median_hours_ahead,
            self.p90_hours_ahead
        )
    }
}

impl fmt::Display for Probe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Live streams {}, with an EPG id {}",
            self.streams, self.streams_with_epg_id
        )?;
        writeln!(
            f,
            "{:<40}{:>6}{:>8}{:>8}{:>8}{:>10}{:>9}{:>9}",
            "Sample", "n", "failed", "any", "24 h", "progs 24h", "med h", "p90 h"
        )?;
        for (label, c) in [
            ("with EPG id", &self.sample_with_epg_id),
            ("without EPG id", &self.sample_without_epg_id),
        ] {
            writeln!(
                f,
                "{:<40}{}",
                format!("{label}: get_short_epg"),
                c.short_epg
            )?;
            writeln!(
                f,
                "{:<40}{}",
                format!("{label}: get_simple_data_table"),
                c.simple_data_table
            )?;
            writeln!(
                f,
                "{:<40}{:>6}",
                format!("{label}: gained a 24 h guide"),
                c.gained_next_24h
            )?;
        }
        if let Some(x) = &self.xmltv {
            writeln!(
                f,
                "xmltv.php: {} bytes, {} channels, {} programmes, {} channels with programmes in the next 24 h, reaches {:.1} h ahead",
                x.bytes, x.channels, x.programmes, x.channels_next_24h, x.max_hours_ahead
            )?;
            writeln!(
                f,
                "Live streams whose EPG id has programmes in the next 24 h: {}",
                x.streams_next_24h
            )?;
        }
        Ok(())
    }
}
