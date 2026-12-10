# Logos and channel metadata

The goal: show `ABC · KYUR 13 · Anchorage, AK` with the right logo from data,
not from parsing provider names.

## Logos

| Source | Coverage | Notes |
|---|---|---|
| [tv-logo/tv-logos](https://github.com/tv-logo/tv-logos) | Per-country folders (790 files for the US), network and affiliate logos, light and dark variants for some | PNG, consistent naming (`a-and-e-us.png`); no licence file, the logos are trademarks of their owners |
| [iptv-org/database](https://github.com/iptv-org/database) `logos.csv` | One or more logo URLs per iptv-org channel and feed, with size and format | Hotlinks to third-party hosts; proxy and cache through the backend image proxy |
| XMLTV `<icon>` | Per channel in each guide file | Free once a channel is matched |
| Provider logo | Whatever the Xtream list returns | Often missing or low resolution |

Order: matched guide icon, iptv-org logo, tv-logos by network, provider logo.
Logos go through the backend image proxy so the app never hotlinks.

## Network, affiliate and market

| Need | Source |
|---|---|
| Call sign → network, channel number, city, state | [FCC LMS / CDBS](https://www.fcc.gov/media/radio/cdbs-public-access) public facility data (US full-power and Class A TV), [ISED](https://ised-isde.canada.ca/site/spectrum-management-telecommunications/en) for Canada |
| Market (DMA) | Nielsen DMA names are proprietary; the provider's market labels (`TX \| HOUSTON`) plus FCC community of licence give a usable market |
| Subchannels (`.2`, `.3`: Movies!, Buzzr, Decades) | `guides.json` site names (`Buzzr (WAGA-DT3) Atlanta, GA`), RabbitEars-style data |
| Channel names, alt names, network, owner, country | iptv-org `channels.json` |
| East/West feeds and timezones | iptv-org `feeds.json` |

The call sign matcher already finds 1,064 US locals; joining those to FCC
facility data gives network, virtual channel number and city without string
parsing. Build a small call-sign table at build time and ship it in the
crate.
