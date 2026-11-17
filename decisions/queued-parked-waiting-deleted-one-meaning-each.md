---
name: queued-parked-waiting-deleted-one-meaning-each
date: 2026-10-27
section: how-we-build
state: in force
---

# Queued, parked, waiting, deleted: one meaning each, moved by the runner, every move one line (2026-10-27).

Queued: do it, in order. Parked: blocked on a named condition the runner checks ("Waits: item X done", "state machine
step N", "maintenance mode", "the maintainer's word"). When it is met, it goes back by itself and the maintainer gets
one line of what moved. Later (`dev/queue/later/<lane>/`, its row button "Queue it"): valuable, not now, with a
"Valuable:" line; no timer, no question. Cut items: the groom moves the valuable ones to later and deletes the rest
(git keeps them). A condition that cannot be checked, or a failed move, is shown, never silent. Why: the maintainer
sorted about 20 mixed parked items by hand; "having park as a temporary state for the items that can't be queued yet,
like a backlog", "by themselves, and tell me in one line what moved", "I want a smooth automated pipeline, with robust
rules and transparent handling of edge-cases and errors". "Later", not "archive": the maintainer, "archive ...
presumes something saved to history", then "later, with Queue it as the button".
Then (2026-11-07): later has a "Valuable:" line that names what it waits for. That is an item done, an empty lane, a
decision or the maintainer's word. The groom reads later and brings an item back when its reason is gone (see "Groom
the queue means checking..."). Why: the maintainer, 2026-11-07 01:45, "not only when dry, the groom is an overseer of
the whole devboard and it grooms the queues, making sure they make sense and are correctly organized, like an
orchestrator".
Was: "no timer, no question", and later was never looked at again.
Then (2026-11-07): a done item leaves the folder once a release carries it. The overseer deletes its json and its
text; git keeps them and the log line says which commit to restore from. One index on the queue branch keeps the
item's id, title, size, kind, sha and release, so a "Needs: item X done" check still holds. The item stays until Mark
all seen has passed it, so the Done list keeps its text. Why: the maintainer, 2026-11-07 02:26, "also queue groom
should cleanup released items, no need for them to occupy space". Built in groom-overseer, part 5. Was: done items
stayed in done/ for good (569 of them).
Then (2026-11-07, 23:56). A done item leaves 14 days after its commit, released or not, unless a queued, later or
parked item still needs it. No index is kept. A need whose item is gone counts as met when the queue branch's log
shows it moved to done. The Done list reads a cleaned item's text back from git. Was: it left once a release carried
it and Mark all seen had passed it, with an index. Tools items are never released, so 237 of 578 would have stayed.
The maintainer, "yes" (groom-overseer part 5).
Then (2026-11-08, 00:00). Shipping does it, not the groom. When an item moves to done, the code drops it from the
needs of every queued, later and parked item. A later or parked item with no needs left moves to the queue. The done
file goes in the same commit, and the Done list reads it back from git. No item stores its dependents, since two lists
of one fact drift. Was: the groom deleted done items at a sweep. The maintainer, "it's not a grooms job, an item that
other items depend on is done - those items unwait anymore, automatically, in code".
Then (2026-10-27): an item that depends on other items is not parked. It stays in the queue with the items it needs
listed (`Needs:`). The runner skips it, in any lane, until each needed item is done, and picks the next one. The board
shows it in the queue list as "waits for <item title>", never under Parked. A needed item that was cut or does not
exist is shown, never silent. "Parked" means only waiting on something that is not a queue item. That is the
maintainer's word, maintenance mode, or work not queued yet (e.g. "state machine step N" while that step has no item).
Why: the maintainer, "why do we need parking with waits for if we have a queue which is ordered", picking "needs in
the queue; park only non-item waits". It fixes: alive-readers stayed parked after alive-one-check shipped; sm-step6-3
had to be parked by hand because the runner ignores `Needs:` lines.
Then (2026-11-08, 01:28). Later becomes Waiting. It holds only items with a need still open, each need a real item in
its `needs` field, never words alone. The queue holds only items that can build now, the first of each chain. When a
need ships, its waiting items move to the queue by themselves. Parked keeps one meaning, something went wrong.
Was: an item with open needs stayed in the queue as "waits for" (Then 2026-10-27), and later held items kept for a
reason in words. The maintainer: "the first in the chain to be built, that doesn't wait for anything, should be in the
queue, other items in chain waiting, should be in Parked, or renamed to Waiting".
Then (2026-11-14): a clash with main on the tools lane is settled by a short session, as the other lanes do it. It
parks only when that session fails. Why: seven tools items parked on a clash from 2026-11-07 to 2026-11-14, and no
runner can check "rebase it by hand". The maintainer's pick through the dev chat in night mode, 09:24, the recommended
pick of [add-builder-missing-2].
