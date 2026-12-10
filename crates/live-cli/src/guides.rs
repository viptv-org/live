use std::path::PathBuf;

use anyhow::{Context, Result};
use live_match::GuideIndex;
use live_xmltv::Item;

pub fn index(files: &[PathBuf]) -> Result<GuideIndex> {
    let mut index = GuideIndex::default();
    for path in files {
        let feed = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let reader =
            live_xmltv::open(path).with_context(|| format!("opening {}", path.display()))?;
        for item in live_xmltv::Items::new(reader).programmes_for(|_| false) {
            if let Item::Channel(channel) =
                item.with_context(|| format!("reading {}", path.display()))?
            {
                index.add(&feed, &channel);
            }
        }
    }
    Ok(index)
}
