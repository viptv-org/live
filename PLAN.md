# Plan

## Goal

Raise guide coverage for the owner's IPTV channels from ~29% to ~58% (about
77% of channels that are not empty event slots), then add free FAST channels
as a second live source with full guides. Numbers:
[docs/research/guide-coverage.md](docs/research/guide-coverage.md).

## Build order

| # | Build | New channels with a guide | Cost | Risk |
|---|---|---:|---|---|
| 0 | **Provider's full schedule.** Fetch the connection's `xmltv.php` once a day instead of `get_short_epg` per channel | None new; the same ~2,760 channels get ~24–35 h instead of ~3 h | Small: one request a day, the matcher's own index | Provider-side; keep the last good file |
| 1 | **Event-slot guide from names.** Parse title and start time from event channel names into one programme; mark empty slots "Nothing scheduled" | ~716 (+7.6 pts) | Small: string parsing, no external data | Start-time zone must be confirmed on live events |
| 2 | **Matcher on ready-made XMLTV.** tvg-id, feed variants, call sign and country-scoped name against epgshare01 and i.mjh.nz; per-channel overrides | ~850 (+9 pts) | Medium: streaming XMLTV parser, daily fetch, match store | Two hobby-run mirrors; cache the last good guide |
| 3 | **Grabber output for the rest.** Run iptv-org/epg grabbers for the sites that carry the remaining matches (`tvpassport.com`, `tvtv.us`, `mi.tv`, `gatotv.com`, `meo.pt`, …) | ~1,200 (+12.8 pts) | Large: a Node job or Rust ports per site | Scrapes commercial sites: ToS, rate limits, breakage |
| 4 | **Logos and affiliate data.** Matched guide icons, iptv-org logos, tv-logos; FCC call-sign table for network, number and city | Presentation only (~1,100 US locals) | Small | Logo trademarks: proxy, don't redistribute |
| 5 | **FAST source.** Pluto TV, Samsung TV Plus, Plex, Roku channels and guides via i.mjh.nz, played through each service's streams | ~1,800 new US channels, all guided | Medium | Unofficial endpoints, region by IP, terms |

Measured with programmes in the next 24 h (`live probe`, `live match`):
provider `xmltv.php` alone 29.3% of channels, public guides alone 29.8%,
both with event slots 37.8%. The provider's full schedule adds depth, not
channels: a sampled channel with a short EPG has the full table too, and none
without one gains it. Step 3 is the most coverage per channel but the most
fragile.

## Repository shape

A Rust workspace, like `vsources`: a library plus a CLI, no server.

- `live-xmltv`: streaming XMLTV parser (quick-xml), programme window filter.
- `live-sources`: fetchers for epgshare01, i.mjh.nz and iptv-org API JSON,
  with ETag/Last-Modified caching and a daily schedule; the Xtream API calls
  the probe uses.
- `live-match`: name normaliser, country prefix table, call-sign extractor,
  matcher chain with confidence, override model.
- `live-events`: event-slot name parser.
- `live-cli`: `match` (a provider list in, a coverage report out), `fetch`,
  `probe` (short EPG against the provider's full schedule).

Tests use synthetic channel lists and small XMLTV fixtures; never the owner's
list.

## Plugging into VIPTV

- **Backend.** Vendor the crates into `backend` the way `core` is vendored.
  `engine_v3::live` reads the provider's `xmltv.php` first, then the matched
  public guide, then the event-slot programme; `get_short_epg` stays only as
  a fallback when the provider has no `xmltv.php`. The matcher indexes the
  provider file as one more guide, so a tvg-id guide with no programmes
  falls through to a public one. A daily job fetches the provider file and
  only the public feeds that matched channels need, keeps a 48 h window of
  programmes for matched ids in SQLite, and stores matches and overrides per
  connection keyed by stream id and tvg-id. `parse_xmltv` in
  `engine_v3/live/native.rs` moves to `live-xmltv`.
- **Wire types.** `LiveProgram` (id, title, description, start, end) gains
  optional `image`, `episode`, `genres` and a `source` (provider, public
  guide, event name) so the UI can show where a guide came from.
- **App.** The native TV guide (design#271) gets real cells for most
  channels; channels without one show a single "Live" block with the
  category. A channel's "Choose guide" action writes an override.
- **Stremio.** The same channel-and-programme model can be served as a
  Stremio EPG add-on (catalog `tv` with a `date` extra, `metasDetailed`,
  streams keyed by channel id), and third-party Stremio EPG add-ons can become
  a live connection kind beside M3U and Xtream (the backend#414 research).

## Risks

- **Legal.** Guide listings are factual data, but grabbers scrape commercial
  sites against their terms; FAST endpoints are unofficial. Keep fetching
  server-side, low-rate and cached; never redistribute streams.
- **Rate limits and availability.** epgshare01 and i.mjh.nz are run by
  individuals. Fetch each file at most every 12 h with conditional requests,
  and keep serving the last good guide when a fetch fails.
- **Freshness.** Ready-made files cover 1–7 days. Flag a channel's guide
  stale once its last programme ends, and fall back to "Live".
- **Storage.** Fetch per-country files (0.2–7 MB) and only the US locals file
  when needed (57 MB compressed); keep matched channels only; the 205 MB
  combined file is never needed.
- **Wrong matches.** Name matches collide across countries. Ship tvg-id,
  call-sign and country-scoped name matches automatically; put the rest
  behind review or per-channel overrides.
- **Privacy.** The owner's channel list and provider hosts never leave the
  backend or enter this repository.
