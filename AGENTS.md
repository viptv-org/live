# live

Rust workspace for VIPTV live TV guides. Read [PLAN.md](PLAN.md) first.

| Crate | Owns |
|---|---|
| `live-model` | `Channel`, `Programme`, `GuideSource` shared by every crate |
| `live-events` | Event-slot channel names parsed into one programme or "Nothing scheduled" |
| `live-xmltv` | Streaming XMLTV reader (plain or gzip) with channel and time-window filters |
| `live-match` | Name keys, country prefixes, call signs, the matcher chain and per-channel overrides |
| `live-sources` | epgshare01 and i.mjh.nz feeds fetched at most every 12 h with conditional requests, keeping the last good file |
| `live-cli` | The `live` binary: `match` and `fetch` |

`live match <list> [--guide <xmltv>]... [--overrides <json>]` reads an M3U or
one-name-per-line list and prints coverage (`--json`, or `--rows` for one TSV
row per linear channel; `--event-zone`, `--now`). `live fetch --cache <dir>
epgshare01/<file> imjh/<path>` fills the guide cache.

## Matching

First hit wins: tvg-id (exact, then letters and digits plus country), West
feed of a tvg-id (+3 h), call sign, name within the name-prefix country, then
name anywhere. The last is medium confidence: a suggestion, never applied,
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
connection; the CLI reads it from `--event-zone` (default UTC). The
provider's real zone is unconfirmed: check it against live events before a
default ships. A clock time with its own zone (`7PM ET`) uses that zone.

## Never commit

Provider hosts, credentials, stream URLs or a user's channel list, not even
as a test fixture; `--rows` output on a real list stays local. Fixtures are synthetic and use `example.invalid` URLs;
reports and docs carry aggregate numbers only.
