# live

Rust workspace for VIPTV live TV guides. Read [PLAN.md](PLAN.md) first.

| Crate | Owns |
|---|---|
| `live-model` | `Channel`, `Programme`, `GuideSource` shared by every crate |
| `live-events` | Event-slot channel names parsed into one programme or "Nothing scheduled", and a display name (`ESPN+ 67 · A vs. B`) |
| `live-xmltv` | Streaming XMLTV reader (plain or gzip) with channel and time-window filters |
| `live-match` | Name keys, country prefixes, call signs, the matcher chain and per-channel overrides |
| `live-sources` | epgshare01 and i.mjh.nz feeds fetched at most every 12 h with conditional requests, keeping the last good file; Xtream API calls for the probe |
| `live-cli` | The `live` binary: `match`, `fetch` and `probe` |

`live match <list> [--guide <xmltv>]... [--fast-guide <xmltv>]...
[--overrides <json>]` reads an M3U or
one-name-per-line list and prints coverage (`--json`, or `--rows` for one TSV
row per linear channel; `--event-zone`, `--now`). `live fetch --cache <dir>
epgshare01/<file> imjh/<path>` fills the guide cache. `live probe --connection
<json> [--sample n] [--xmltv-out <file>]` samples `get_short_epg` against
`get_simple_data_table` and summarises `xmltv.php`. It makes API calls only;
never open a stream (the provider allows few connections). Its connection
file, the saved `xmltv.php` and every probe output stay outside the
repository; errors redact the host and credentials.

## Matching

Candidates in order: tvg-id (exact, then letters and digits plus country),
West feed of a tvg-id (+3 h), call sign, name within the name-prefix country,
FAST name, then name anywhere. A confirmed scheduled US Pacific edition takes
precedence over a shifted base and uses the guide's own times. Bare `USA`,
colon and pipe-wrapped US labels need a matching US linear group, same-station
US id and one scheduled non-FAST US guide with the exact station and edition.
A US colon prefix may include one star. A Pacific listing may add a leading
`The` to a multiword name when the channel has the station's base id and
the same feed has a unique scheduled main listing without the article.
An exact edition name wins first. A separate main listing with the article
rules out this fallback.
An explicit West label excludes an unshifted Eastern guide even on a shared id.

FAST name: a `US |` or `USA |` channel whose name equals
a channel in the FAST feeds (`--fast-guide`, `add_fast`), at most one per
feed; the first feed wins. Unprefixed and `24/7 |` channels are the
provider's own loops and `US-Music Choice |` its own music channels: a FAST
schedule would name the wrong episode or song. The first high-confidence candidate whose guide has
programmes in the next 24 h wins, else the first high-confidence one. Name
anywhere is medium confidence: a suggestion, never applied,
until a labelled set shows its precision. Overrides (`{"stream_id" | "tvg_id",
"choice": {"guide": id} | "no_guide"}`) beat every matcher.

## Toolchain and checks

Rust 1.98.0 (`rust-toolchain.toml`). On shared machines run builds through
the workspace's `scripts/agents/heavy.sh` with
`CARGO_TARGET_DIR=/srv/fast/rust-target-live-<issue>`.

```sh
cargo +1.98.0 fmt --all --check
cargo +1.98.0 clippy --locked --workspace --all-targets -- -D warnings
cargo +1.98.0 test --locked --workspace
```

CI runs the same three on every pull request.

## Event-slot times

Names carry a start time with no zone. `EventClock` takes the zone per
connection; the CLI reads it from `--event-zone` (default
`America/New_York`, the provider's zone per `docs/research/event-zone.md`).
A clock time with its own zone (`7PM ET`) uses that zone.

## Never commit

Provider hosts, credentials, stream URLs or a user's channel list, not even
as a test fixture; `--rows` and `probe` output on a real list stay local.
Fixtures are synthetic and use `example.invalid` URLs; reports and docs carry
aggregate numbers only.
