# What `vynxc/iptv-unified` could add

Research only. No stream was opened, nothing was bundled or wired. Measured
2026-12-10 from the private `vynxc/iptv-unified` snapshot
(`data/iptv-unified-compact.json`, cross-checked against the full file), pulled
into a scratch directory with `gh api` and deleted after. Every number below is
an aggregate; no host, credential, username, password or playlist URL is
recorded, and accounts are de-duplicated by a one-way hash of the host.

The snapshot rebuilds daily from a scrape of **3,429** authenticated Xtream
accounts (plus 114 Stalker portals, out of scope here). Content counts are
"measured" for the **1,066** accounts whose playlist answered a deep probe and
"estimated" (derived from category counts) for the other **2,363**; each account
is tagged. Where it matters below, measured and estimated are reported apart.

## Addressable content

"Active" here means status `Active` with time left (**3,377** of 3,429; 1,071
distinct hosts). Accounts are not independent catalogs: many are separate logins
onto the same provider, so raw sums overcount. De-duplicating by distinct
live/VOD/series/US signature gives the catalog counts.

| Across active accounts | Raw sum | De-duplicated catalogs |
|---|---:|---:|
| Live channels | 13.0 M | 6.3 M |
| VOD | 22.0 M | 12.6 M |
| Series | 5.3 M | 2.9 M |
| US live | 1.61 M | 0.84 M |

Distinct active hosts: 1,071. Distinct catalogs: 1,550 (721 of them measured).
So the dataset is on the order of **a thousand distinct providers**, not 3,429.

Against the owner's single provider (9,410 live channels, ~1,700 US):

| Active accounts reaching the owner's scale | Count | Distinct catalogs | Distinct hosts |
|---|---:|---:|---:|
| ≥ 9,410 live channels | 235 | 147 | — |
| ≥ 1,700 US live | 109 | 75 | 43 |
| any US live (≥ 1) | 1,828 | — | — |

Among **measured** accounts, 106 carry ≥ 1,700 US live across 40 hosts; the best
single account reports 6,250 US live. Estimated accounts rarely cross 1,700 US
(3 accounts), so the US-heavy tail is almost entirely measured and real. The
picture: the owner's provider is roughly median-plus for a top-tier account here,
and a few dozen distinct providers in this set match or beat it on US live.

## Account survival

Expiry curve across the 3,377 active accounts:

| Days remaining | Accounts |
|---|---:|
| 0–7 | 298 |
| 7–30 | 697 |
| 30–90 | 792 |
| 90–180 | 533 |
| 180–365 | 732 |
| 365–730 | 100 |
| ≥ 730 | 35 |
| no expiry set | 190 |

Renewal confidence (the scrape's own estimate that the account outlives its end
date): **high** 2,402, **medium** 973, **low** 2. High maps to confidence
0.70–1.00 (mean 0.85), medium 0.45–0.68, low ≤ 0.38.

Active **and** long-dated (≥ 180 days, or no expiry) **and** high renewal
confidence: **867 accounts across 377 hosts**. Note the 190 no-expiry accounts
are all medium/low renewal, so none of them land in that 867 — "no expiry" in
this data is a reseller-panel trait, not a durability signal.

## Connection-limit reality

The connection limit is the ceiling on simultaneous streams per account. It is
the gate on any shared built-in source: a 1-connection account can serve one
viewer at a time, so only high-limit accounts could back a shared option.

| Max connections | Accounts (all) |
|---|---:|
| 1 | 2,764 |
| 2 | 200 |
| 3 | 250 |
| 4–5 | 107 |
| 6–10 | 8 |
| 11–49 | 9 |
| 50–99 | 16 |
| 100–999 | 55 |
| ≥ 1,000 | 20 |

**81%** of accounts are single-connection. Only **91** accounts are ≥ 50
(**75** are ≥ 100), and essentially all of them are active. Those 91 collapse to
**55 distinct hosts / 52 distinct catalogs**. The ≥ 1,000 figures include a few
implausible sentinels (99,999 and 1,000,000), i.e. panels advertising
"unlimited" rather than a real cap.

### The ≥ 50-connection subset (91 accounts)

This is the only pool that could support more than one concurrent viewer.

- **Tier:** S 5, A 14, B 16, C 26, D 30 — skewed low, not high.
- **Content source:** 56 estimated, 26 full playlist, 9 partial. Over half were
  never deep-probed, so their counts are category estimates.
- **Renewal:** medium **79**, high **10**, low 2. The high-limit pool is
  overwhelmingly *medium*-confidence — the opposite of the general population.
- **Expiry:** 79 of 91 have **no expiry set** (panel/reseller accounts); only a
  handful carry a dated, long runway.
- **US live:** 38 carry any US live, 18 carry ≥ 500, and just **1** carries
  ≥ 1,700. Most high-connection accounts are not US-focused.
- **Utilisation (concurrent connections in use at scrape time):** median 19% of
  the limit, 90th percentile 94%; **29 of 91** were already ≥ 50% used and
  several were at or above 100%. Headroom is not guaranteed even where the cap is
  high.

### Country and language mix of the top-tier subset

Share of live channels by country/language (script-classified):

| Subset | Top countries | Top languages |
|---|---|---|
| ≥ 50 connections (91) | US 20%, IN 9%, GB 7%, DE 6%, FR 4% | en 38%, es 10%, hi 9%, de 8% |
| Tier S (175) | US 35%, FR 7%, GB 6%, DE 6%, ES 5% | en 47%, es 13%, fr 7%, pt 6% |

The high-connection pool is more internationally spread and less US-weighted than
the tier-S pool. English leads everywhere, but a shared US-live option would draw
from a narrow slice of it.

## Measured recommendation

**Could a curated handful of high-connection, long-expiry accounts back an
optional built-in live source? Technically yes, but the durable, US-useful
subset is tiny and fragile — on this data it is not worth wiring.**

The funnel:

- **91** accounts have a connection limit ≥ 50 (55 hosts).
- Require real US live (≥ 500): **18** accounts remain.
- Also require long life (≥ 180 days or no expiry) and at least medium renewal
  confidence: **13** accounts across **8** hosts.
- Tighten renewal to *high*: **5** accounts across 5 hosts, only **1** with
  ≥ 500 US live.

So the strict "high-connection, long-expiry, high-confidence, US-carrying" cell
is a single-digit set — effectively 1–8 providers, most of them already
part-utilised.

What breaks a built-in option built on them:

1. **Durability is unproven.** The high-limit accounts are almost all
   no-expiry/medium-renewal reseller panels. The daily rebuild shows churn; a
   source pinned to a handful of them would break without warning and need
   constant re-curation. That is an operational commitment, not a one-time wire.
2. **Shared headroom is thin.** Limits are often already near their ceiling
   (29/91 ≥ 50% used). A connection the whole user base shares would contend with
   the provider's other resellers, so advertised caps overstate real capacity.
3. **US coverage concentrates in the wrong accounts.** The accounts that match
   the owner's ~1,700 US scale are overwhelmingly **single-connection** (109 US
   accounts, but only 1 of the ≥ 1,700-US accounts is high-limit). High limit and
   strong US catalog rarely coexist.
4. **These are third-party credentials.** Bundling them means shipping someone
   else's logins and standing up a sharing layer the provider's connection cap
   exists to prevent — a support, legal and abuse surface the issue explicitly
   keeps out of scope.

The dataset is most valuable as **measurement and matching input** — scale of
addressable US content, expiry/renewal signals, a ranked candidate pool — rather
than as a bundled source. If an optional source is ever pursued, it should be a
*user-supplied* Xtream login validated against these same signals (connection
limit, days remaining, renewal confidence, US live count), not a built-in set of
scraped accounts.
