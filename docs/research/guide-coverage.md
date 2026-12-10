# Guide coverage for the owner's IPTV channels

Measured 2026-12-10 against the owner's Xtream connection (9,410 channels) on
the dev server, read-only. Public lists were downloaded once; the provider was
not contacted. Only aggregate numbers are recorded here.

## Today

| | Channels | Share |
|---|---:|---:|
| Channels | 9,410 | 100% |
| With a provider `epg_channel_id` (tvg-id) | 3,765 | 40.0% |
| With now/next from the provider's `get_short_epg` | ~2,730 | ~29% |

## What the channels are

Names follow `PREFIX | MARKET | NETWORK - CALLSIGN` or `PREFIX | Name`.

| Kind | Channels | Share | Guide route |
|---|---:|---:|---|
| Linear channels | 4,981 | 52.9% | Match to a public XMLTV guide |
| Event slots (sports packages, PPV, per-game feeds) | 3,025 | 32.1% | Parse the channel name |
| 24/7 loop channels with an ErsatzTV tvg-id | 1,404 | 14.9% | Already covered by the provider |

Event slots split three ways:

| Event slot | Channels |
|---|---:|
| Name carries a start time, e.g. `… (2026-12-10 18:31:00)` | 575 |
| Name carries a title only, e.g. `… 02: 1PM A vs. B` | 166 |
| Empty slot: `NBA 08:`, `Event 24:`, or a far-future placeholder date | 2,284 |

No XMLTV source covers event slots: their content changes per event and the
provider writes it into the name. Empty slots have nothing scheduled.

## Matching linear channels

Sources: the [iptv-org API](https://github.com/iptv-org/api) `channels.json`
(32,070 channels), `guides.json` (180,683 site entries, 11,771 distinct
channels with a guide) and the
[epgshare01](https://epgshare01.online/epgshare01/) id list (about 28,500 ids
across 98 feeds). Matchers ran in order; the first hit wins.

| Matcher | Linear channels | Confidence |
|---|---:|---|
| tvg-id equals an iptv-org id | 620 | high |
| tvg-id is a Pacific/West feed of an iptv-org id (+3 h) | 65 | high |
| tvg-id equals an epgshare01 id | 10 | high |
| Call sign from the name (`FOX - WAGA`, `(WPLG)`) | 1,064 | high |
| Normalised name, same country as the name prefix | 762 | high |
| Normalised name, any country | 669 | medium (~60% right in a sample) |
| Normalised name equals a guide site's channel name | 575 | medium (~80% right in a sample) |
| Has a tvg-id, no match | 221 | — |
| No match | 995 | — |

Matched: 3,765 of 4,981 linear channels (75.6%); 2,521 high confidence and
1,244 medium. Normalising strips quality tags (`HD`, `FHD`, `[UHD]`, `4K`),
bracketed notes, accents and punctuation, and keeps the East/West feed.

Of the 3,765 matches, 1,764 are in a ready-made XMLTV file (epgshare01 or
[i.mjh.nz](https://i.mjh.nz/)); 2,001 need an iptv-org grabber run against a
listings site (`tvpassport.com`, `tvtv.us`, `ontvtonight.com`, `mi.tv`,
`gatotv.com`, `meo.pt`, …). The unmatched 995 are mostly Latin American 24/7
loops, adult channels, small Caribbean and Spanish regionals, and US regional
news.

## Achievable coverage

Channels without a provider tvg-id cannot have a provider guide today, so
those matches are all new. For matches that do carry a tvg-id, the estimate
assumes the provider's ~1,325 guided linear channels sit inside them. Medium
matches are weighted by their sampled precision.

| Step | New channels with a guide | Share points |
|---|---:|---:|
| Event slots from names | ~716 | +7.6 |
| Matcher on ready-made XMLTV (epgshare01, i.mjh.nz) | ~850 | +9.0 |
| Matcher on iptv-org grabber output | ~1,200 | +12.8 |
| **Total** | **~2,770** | **+29** |

That takes coverage from about 29% to about 58% of all channels, or about 77%
of the 7,126 channels that are not empty event slots. The rest needs manual
mapping or has no public guide.

## Measured after steps 0–2

`live match` on 2026-12-10 with the provider's stored schedule, the 25
epgshare01 feeds the backend fetches, and event names (US Eastern), counting
channels with a programme in the next 24 h. Each row adds to the one above.

| Guides | Channels guided | Share | Gain |
|---|---:|---:|---:|
| Provider schedule + epgshare01 + event names | 3,550 | 37.7% | |
| + Pluto, Samsung TV Plus, Plex (US) and Roku from i.mjh.nz | 3,550 | 37.7% | 0 |
| + those FAST feeds matched by exact name | 3,765 | 40.0% | +215 |
| + every iptv-org grabber site, assumed working | ≤4,108 | ≤43.7% | ≤+335 |

- **FAST feeds** match nothing at high confidence: the provider's
  rebroadcast FAST channels (`US | XITE Hits`, `24/7 | Peppa Pig`, bare show
  names) carry no tvg-id and no country prefix the feeds use. 223 of them
  match one FAST channel by exact name (215 with programmes in the next
  24 h); a sample of 30 were all the same
  channel or show.
- **Grabbers** add far less than the 1,200 estimated above, because the
  provider schedule and epgshare01 already cover most of those matches. 280
  channels gain a high-confidence grabber match; four sites carry 156 of them
  (`gatotv.com` 57, `tv.blue.ch` 36, `tvtv.us` 33, `mi.tv` 30) and 18 sites
  carry 95%.
- **Other medium matches** (510) are mostly the same channel name in another
  country: Brazilian names on Portuguese guides, Caribbean names on Brazilian
  or Jamaican ones. Without a reference schedule nothing can confirm them.
- **Event slots**: `TSN+ | Event N` names are not parsed yet: about 9 carry a
  title and time and 63 are empty slots.

## Method notes

- The experiment script stays outside this repository because its event
  rules quote the provider's category names. The `live-match` crate in
  [PLAN.md](../../PLAN.md) will carry the real matcher with synthetic
  fixtures.
- Precision was checked by hand on random samples of 18 per matcher; the
  medium rates above are from those samples and need a larger labelled set
  before the matcher ships.
- Name matching must be scoped by the country prefix: unscoped, generic names
  (`Canal 10`, `ESPN 3`, `DAZN 1`) land on the wrong country.
