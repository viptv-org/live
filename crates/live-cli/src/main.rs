use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use clap::{Parser, Subcommand};
use live_cli::{channel_list, coverage};
use live_events::EventClock;

#[derive(Parser)]
#[command(name = "live", about = "Live guide matching and coverage reports")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read a channel list (M3U or one name per line) and report guide coverage.
    Match {
        list: PathBuf,
        /// IANA zone that event-slot names are written in.
        #[arg(long, default_value = "UTC")]
        event_zone: Tz,
        /// Report as of this RFC 3339 time instead of now.
        #[arg(long)]
        now: Option<DateTime<Utc>>,
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Match {
            list,
            event_zone,
            now,
            json,
        } => {
            let text = std::fs::read_to_string(&list)
                .with_context(|| format!("reading {}", list.display()))?;
            let channels = channel_list::parse(&text);
            let clock = EventClock::new(event_zone, now.unwrap_or_else(Utc::now));
            let report = coverage::report(&channels, &clock);
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print!("{report}");
            }
        }
    }
    Ok(())
}
