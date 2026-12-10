use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use clap::{Parser, Subcommand};
use live_cli::coverage::Guides;
use live_cli::{channel_list, coverage, guides};
use live_events::EventClock;
use live_match::{Override, Overrides};
use live_sources::{Cache, Fetched, UreqHttp};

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
        #[arg(long, default_value = "America/New_York")]
        event_zone: Tz,
        /// Report as of this RFC 3339 time instead of now.
        #[arg(long)]
        now: Option<DateTime<Utc>>,
        /// XMLTV guide file (plain or gzip) to match linear channels against; repeatable.
        #[arg(long = "guide")]
        guides: Vec<PathBuf>,
        /// FAST service XMLTV file (i.mjh.nz); also matched by exact channel name; repeatable.
        #[arg(long = "fast-guide")]
        fast_guides: Vec<PathBuf>,
        /// JSON list of per-channel overrides.
        #[arg(long)]
        overrides: Option<PathBuf>,
        #[arg(long)]
        json: bool,
        /// Print each linear channel's resolution as TSV instead of the report.
        #[arg(long, conflicts_with = "json")]
        rows: bool,
    },
    /// Compare a provider connection's short EPG with its full schedule. API calls only.
    Probe {
        /// JSON file with base, username and password; never printed.
        #[arg(long)]
        connection: PathBuf,
        /// Channels with an EPG id to sample; a quarter as many without one.
        #[arg(long, default_value_t = 200)]
        sample: usize,
        /// Pause between API calls, in milliseconds.
        #[arg(long, default_value_t = 250)]
        pause_ms: u64,
        /// Save the provider's xmltv.php here and summarise it.
        #[arg(long)]
        xmltv_out: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Fetch public guide feeds into a cache, at most every 12 h, keeping the last good file.
    Fetch {
        #[arg(long)]
        cache: PathBuf,
        /// Feed as epgshare01/<file> or imjh/<path>.
        #[arg(required = true)]
        feeds: Vec<String>,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Match {
            list,
            event_zone,
            now,
            guides: guide_files,
            fast_guides,
            overrides,
            json,
            rows,
        } => {
            let text = std::fs::read_to_string(&list)
                .with_context(|| format!("reading {}", list.display()))?;
            let channels = channel_list::parse(&text);
            let clock = EventClock::new(event_zone, now.unwrap_or_else(Utc::now));
            let index = guides::index(&guide_files, &fast_guides, clock.now)?;
            let overrides = match overrides {
                Some(path) => {
                    let text = std::fs::read_to_string(&path)
                        .with_context(|| format!("reading {}", path.display()))?;
                    Overrides::new(serde_json::from_str::<Vec<Override>>(&text)?)
                }
                None => Overrides::default(),
            };
            let guides = Guides {
                index: &index,
                overrides: &overrides,
            };
            if rows {
                print!("{}", coverage::rows(&channels, &clock, &guides));
                return Ok(());
            }
            let with_guides = !guide_files.is_empty();
            let report = coverage::report(&channels, &clock, with_guides.then_some(&guides));
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print!("{report}");
            }
        }
        Command::Probe {
            connection,
            sample,
            pause_ms,
            xmltv_out,
            json,
        } => {
            let text =
                std::fs::read_to_string(&connection).context("reading the connection file")?;
            let connection: live_sources::Connection =
                serde_json::from_str(&text).map_err(|_| {
                    anyhow::anyhow!("connection file needs base, username and password")
                })?;
            let http = UreqHttp::default();
            let xtream = live_sources::Xtream::new(&connection, &http);
            let probe = live_cli::probe::run(
                &xtream,
                &live_cli::probe::Options {
                    sample,
                    pause: std::time::Duration::from_millis(pause_ms),
                    xmltv_out: xmltv_out.as_deref(),
                    now: Utc::now(),
                },
            )
            .map_err(|e| anyhow::anyhow!(connection.redact(&format!("{e:#}"))))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&probe)?);
            } else {
                print!("{probe}");
            }
        }
        Command::Fetch { cache, feeds } => {
            let cache = Cache::new(cache);
            let http = UreqHttp::default();
            let mut failed = 0;
            for spec in feeds {
                let fetched = live_sources::Feed::parse(&spec)
                    .and_then(|feed| cache.fetch(&feed, &http, Utc::now()));
                match fetched {
                    Ok(Fetched::Fresh(p)) => println!("fresh       {}", p.display()),
                    Ok(Fetched::NotModified(p)) => println!("unchanged   {}", p.display()),
                    Ok(Fetched::Updated(p)) => println!("updated     {}", p.display()),
                    Ok(Fetched::Stale { path, error }) => {
                        println!("stale       {} ({error})", path.display());
                    }
                    Err(error) => {
                        failed += 1;
                        println!("failed      {spec} ({error})");
                    }
                }
            }
            if failed > 0 {
                anyhow::bail!("{failed} feed(s) failed with no cached copy");
            }
        }
    }
    Ok(())
}
