use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Utc};
use live_match::GuideIndex;
use live_xmltv::{Item, Window};

pub fn index(files: &[PathBuf], fast: &[PathBuf], now: DateTime<Utc>) -> Result<GuideIndex> {
    let window = Window {
        from: now,
        to: now + Duration::hours(24),
    };
    let mut index = GuideIndex::default();
    for (path, is_fast) in files
        .iter()
        .map(|p| (p, false))
        .chain(fast.iter().map(|p| (p, true)))
    {
        let feed = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let reader =
            live_xmltv::open(path).with_context(|| format!("opening {}", path.display()))?;
        for item in live_xmltv::Items::new(reader).within(window) {
            match item.with_context(|| format!("reading {}", path.display()))? {
                Item::Channel(channel) if is_fast => index.add_fast(&feed, &channel),
                Item::Channel(channel) => index.add(&feed, &channel),
                Item::Programme(p) => index.mark_scheduled(&p.channel),
            }
        }
    }
    Ok(index)
}
