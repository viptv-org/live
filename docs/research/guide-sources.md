# Public guide (XMLTV) sources and channel matching

## Sources

| Source | What it is | Use it for | Notes |
|---|---|---|---|
| [iptv-org/epg](https://github.com/iptv-org/epg) | Node grabbers for ~400 listings sites; each site has `*.channels.xml` mapping `site_id` to an `xmltv_id` | Channels with no ready-made file (`tvpassport.com`, `tvtv.us`, `mi.tv`, `gatotv.com`, `meo.pt`, `sky.com`) | No hosted guides: you run the grabbers yourself. Scrapes commercial sites, so expect breakage and ToS exposure |
| [iptv-org API](https://github.com/iptv-org/api) | `channels.json` (32k channels, names, alt names, country, network), `feeds.json` (East/West and regional feeds, timezones), `guides.json` (180k `channel`+`site`+`site_id` rows, 149k with no `channel`) | The matching index: names, alt names, which site carries a channel | Daily JSON on GitHub Pages; CC0 data ([iptv-org/database](https://github.com/iptv-org/database)) |
| [epgshare01](https://epgshare01.online/epgshare01/) | 98 ready-made XMLTV files by country and service, with `.txt` id lists | US locals by call sign (`KRIV-DT.us_locals1`), country files, sports services | Donation-funded; refreshed about twice a day. `ALL_SOURCES1.xml.gz` is 205 MB, `US_LOCALS1` 57 MB, most country files 0.2–7 MB. Fetch per country, not the combined file |
| [i.mjh.nz](https://i.mjh.nz/) | Ready-made XMLTV and playlists for Pluto TV, Samsung TV Plus, Plex, Roku, PBS and others, per region | FAST channels, and provider channels whose tvg-id ends in `.pluto` | Run by one maintainer ([matthuisman](https://github.com/matthuisman)); about 0.5–1 MB per region file |
| [epg.pw](https://epg.pw/) | Hosted XMLTV by country with a channel search | Fallback for countries epgshare01 lacks | Smaller coverage; check terms before automated use |
| [XMLTV format](https://github.com/XMLTV/xmltv/blob/master/xmltv.dtd) | The DTD | Parser target | Times are `YYYYMMDDhhmmss ±zzzz` |

The backend already parses XMLTV for M3U connections
(`backend/server/src/engine_v3/live/native.rs`, `parse_xmltv`). The live crate
should own that parser and stream it: the US locals file is 57 MB
compressed.

## How channels are matched

In order, first hit wins (results in [guide-coverage.md](guide-coverage.md)):

1. **tvg-id.** Provider tvg-ids are mostly iptv-org style (`NationalGeographic.us`,
   `CBCHalifax-CBHT.ca`) or affiliate style (`FOXWAGA.us`). Compare
   case-insensitively and with the `@feed` suffix stripped.
2. **Feed variants.** `…Pacific.us` and `(West)` map to the base channel's
   West feed in `feeds.json`; without a West guide, shift the East guide by
   +3 h.
3. **Call sign.** US and Canadian locals carry it in the name
   (`GA | ATLANTA | FOX - WAGA`, `ABC Miami 10 (WPLG)`). Look it up in
   epgshare01's `US_LOCALS` ids and in guide site names
   (`FOX (WAGA-DT1) Atlanta, GA`). Take the `.1` subchannel unless the name
   says otherwise.
4. **Name within the country.** Map the name prefix (`UK`, `BR`, `ARG`, `MX`,
   `PT`, …) to a country, normalise the name (fold accents, drop `HD`,
   `FHD`, `[UHD]`, `4K`, bracketed notes, punctuation) and look it up in
   iptv-org names and alt names for that country.
5. **Name anywhere / site name.** Only with review: generic names collide
   across countries.
6. **Logo.** Not tested yet. A perceptual hash of the provider logo against
   [tv-logos](https://github.com/tv-logo/tv-logos) can break ties in 4 and 5.

Every automatic match needs a per-channel override (pick a guide, or "no
guide") that survives provider refreshes, keyed by the provider's stream id
and tvg-id.

## Event slots

A third of the channels are event slots whose name is the guide:
`US (ESPN+ 214) | NHL: CHI vs. WPG (2026-12-10 18:31:00)`,
`Paramount+ 02: 1PM A vs. B`. Parse the title and start time into a single
programme (default length by sport, ending at the next slot's start when the
package publishes one), and show empty slots (`NBA 08:`, far-future
placeholder dates) as "Nothing scheduled" instead of a guide gap. The start
time's zone must be confirmed against a few live events before shipping.
