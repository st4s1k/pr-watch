---
name: prws-tables-are-enums-with-rows-as-data-in-their
date: 2026-10-30
section: how-we-build
state: in force
---

# prw's tables are enums with rows as data, in their feature's crate; the door reads only the data (2026-10-30).

A
state's id, word, owner and time limit are one exhaustive `match` (no `_` arm). A row is (from, event, to, who may
send it), and a key with no state starts only by a first row. A move that no row allows by that sender parks its key
with one line and is kept as a refused move. An event that already led to the state a key is in changes nothing. prw's
logs are `<state folder>/logs/<name>.log`, archived to `logs/archive/`, apart from the old app's files in the same
folder. `prw libfile --find <name>` with no path exits 2 and names the caches (error d48383cbe6ba). The path goes
first.
Why: the item "The Rust ground and the door", approved on 2026-10-29 by the maintainer across all five parts and the split.
Then (2026-11-08, topic review-mac-wait, "C2+N" at 02:58): a pass in Queued has no time limit. A PR's In review limit
does not run while its pass is queued, running or paused. The app's park, the flow watch and Health's Late rule all
skip it. The Running (10) and Paused (15) limits stay, and so does In review for a PR with no pass. Three things
together make one Errors record after 10 minutes. They are a queued pass with no hold, a free worker and a start that
fails for any reason but a hold. Was: Queued 10, In review 10 beside it. 9 false alarms in 3 days, every one a named
session of the same PR holding the review, 0 real stalls.
Then (2026-12-22): the flow watch has no late rule of its own; a late step is Health's row.
