# live

Rust workspace for VIPTV live TV guides. Read [PLAN.md](PLAN.md) first.

| Crate | Owns |
|---|---|
| `live-model` | `Channel`, `Programme`, `GuideSource` shared by every crate |
| `live-events` | Event-slot channel names parsed into one programme or "Nothing scheduled" |
| `live-cli` | The `live` binary: `live match <list>` reads an M3U or one-name-per-line list and prints a coverage report (`--json`, `--event-zone`, `--now`) |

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
as a test fixture. Fixtures are synthetic and use `example.invalid` URLs;
reports and docs carry aggregate numbers only.
