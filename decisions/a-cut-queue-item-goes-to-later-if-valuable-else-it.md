---
name: a-cut-queue-item-goes-to-later-if-valuable-else-it
date: 2026-10-23
section: how-we-build
state: in force
---

# A cut queue item goes to later if valuable, else it is deleted (git keeps it); nothing is archived.

A dropped or
merged-away item of any lane (WORK.md's lists, the tools', the tests') moves with its full text to
`dev/queue/archive/<lane>/`. That is on the `queue` branch. Its last line is "Dropped: <time> · <why>". Every drop
path archives first: the inbox's remove-*.txt (its second line "Why: <why>"), the groom's drop, `queuedir
drop` and `queue-remove`. It comes back as a re-add of that file without its last line. A parked item
stays under Waiting.
Was: A queue item is never deleted, only archived with its date and why.
Why: on 2026-10-23, the maintainer asked never to fully drop items and to archive them instead. That morning's tools groom dropped "A day on the week chart lights up on hover" and its text was in no queue.
Then (2026-10-24), once every lane has its Parked part on the dev board, a cut item is parked, never archived. It
goes to its lane's Parked with its why ("cut in the groom of 10-23: board polish") and comes back with Unpark. A
merged item or an item's replaced version leaves the queue folder outright. The item it went into holds its text,
and git keeps the old file. The word "archive" goes from the code, the docs and this file. The 128 archived items are
sorted once by a script (a title still queued or done is a replaced version; else cut, so parked).
Why: the maintainer wanted cut items moved to a parked queue so they stay visible. They picked calling it Parked for cut items while relying on git for the rest.
Then (2026-10-27): the older "never deleted, only archived" rule is superseded by "Queued, parked, later, deleted". A cut item goes
to later if it is valuable, else it is deleted outright (git keeps it). Its 2026-10-24 "parked, never archived" Then
is superseded the same way.
