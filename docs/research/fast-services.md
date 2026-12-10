# Free, legal live channels (FAST)

FAST services stream free, ad-supported linear channels. None has a public
developer API; every route below uses an unofficial app endpoint or a
community mirror. Their terms forbid automated access and redistribution, so
treat them as playback through the service's own streams, ads intact, for
personal use, and expect endpoints to change.

| Service | Channels | Regions | Guide data | Access route | Stability |
|---|---|---|---|---|---|
| Pluto TV (Paramount) | ~400 US, more abroad | US, CA, UK, DE, FR, IT, ES, BR, MX, AR, CL, Nordics | Full schedule; XMLTV per region at [i.mjh.nz/PlutoTV](https://i.mjh.nz/PlutoTV/) | App boot API issues a session and stitched HLS URLs per region (by IP) | Good; the stitched URL format changes every year or two |
| Samsung TV Plus | ~300 US | US, CA, UK, DE, FR, IT, ES, AT, CH, IN, KR | XMLTV per region at [i.mjh.nz/SamsungTVPlus](https://i.mjh.nz/SamsungTVPlus/) | Mirror's channel JSON lists HLS streams | Good |
| Plex Live TV | ~600 | US, CA, UK, AU, NZ, MX, ES, FR | XMLTV at [i.mjh.nz/Plex](https://i.mjh.nz/Plex/) | Plex's EPG API with an anonymous Plex token | Good; needs a token refresh |
| The Roku Channel | ~500 | US mostly | XMLTV at [i.mjh.nz/Roku](https://i.mjh.nz/Roku/) | Web app API; some channels DRM | Medium; DRM channels unplayable |
| Tubi (Fox) | ~250 live | US | No public XMLTV; community Docker bridges build one ([Channels forum](https://community.getchannels.com/t/tubi-for-channels-docker/39276)) | Web API, account token | Low; tokens and certificates change |
| LG Channels | ~350 | US, UK, EU | None found | Only on LG TVs; no web player | Not usable |
| Xumo Play (Comcast/Charter) | ~350 | US | Community bridge ([Channels forum](https://community.getchannels.com/t/xumo-m3u/25909)) | Unofficial channel-list API | Low |
| STIRR | ~100 | US | Sold to Thinking Media in 2024 and relaunched ([Cord Cutters News](https://cordcuttersnews.com/the-free-streaming-service-stirr-relaunches-live-channels-after-being-sold-to-new-owners/)) | Unofficial | Unknown; verify before work |
| Local news | Station streams | US | Station sites; [iptv-org/iptv](https://github.com/iptv-org/iptv) lists public ones | Public HLS on station sites | Varies per station |

## What matters for VIPTV

- **Guide quality is the draw.** Pluto, Samsung, Plex and Roku together carry
  ~1,800 US channels with complete schedules from one mirror. That is a
  second live source with 100% guide coverage, separate from the IPTV
  connection.
- **Overlap with the IPTV list.** Some provider channels already carry
  `.pluto` tvg-ids: they are FAST channels rebroadcast. Matching them to the
  FAST guide is part of the matcher, not a FAST integration.
- **Region.** Streams are issued for the requesting IP's region. A backend
  fetching on the viewer's behalf gets the server's region.
- **Single points of failure.** i.mjh.nz is one person's project. Plan to
  read the services' own endpoints if it disappears, and cache the last good
  guide.
- **Stremio.** Stremio's native EPG protocol (catalog `tv` with a `date`
  extra, `metasDetailed` with programme `startTime`/`endTime`, streams keyed by
  channel id; see `stremio-addon-sdk` `docs/epg.md`) is a ready output shape:
  a FAST source modelled as channels plus programmes can also be served as a
  Stremio add-on.
