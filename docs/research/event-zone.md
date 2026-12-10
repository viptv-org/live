# Event-slot time zone

Measured 2026-12-10 against the owner's Xtream connection on the dev server, read
only and without opening any stream. Public start times come from ESPN's public
scoreboard API for 2026-12-09 and 2026-12-10. Aggregate numbers only.

## Result

The clock in an event-slot name (`… (2026-12-09 19:00:10)`) is US Eastern wall
time, so the event zone is `America/New_York`, not UTC.

## Evidence

1,498 channel names carry a bracketed clock: 500 in the ESPN/ESPN+ families
and 997 in the Flo family.

| Check | Names | Result |
|---|---:|---|
| Name also states the time in ET (`Dec 09 7:00PM ET`) | 83 | bracket equals the ET time in all 83 |
| Both teams match a public NCAA basketball game, ESPN family | 97 | bracket − UTC start: −5 h in 65, −4 h in 27, other 5, none near 0 |
| Both teams match a public game, Flo family | 3 | −5 h in all 3 |

In December, −5 h is EST. The −4 h group sits an hour after the listed tip-off.
These are most likely later or second airings in a multi-game slot. They also
rule out UTC.

Flo names rarely match the public NCAA scoreboard: they are mostly D2/D3,
junior hockey and other sports. Their times fit Eastern time:
- Junior and minor hockey start at 19:00–20:05 at venues in Atlantic, Eastern
  and Central time.
- A cricket slot at 03:00 is 08:00 UTC, a standard 13:30 IST start.

## Consequence

Event slots are read in `America/New_York`, DST aware. Other providers may
differ, so the zone stays a per-connection setting with this default.
