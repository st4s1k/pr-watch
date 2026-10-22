---
name: queue-order
description: "pr-watch queue order: turns over size S S S M M L since 2026-10-21, a 3-day item goes next; each item tagged with size and kind"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 7a62e93f-ecd4-49db-8b50-81930dd27c30
  modified: 2026-10-21T08:39:55.641Z
---

Since 2026-10-21 (the maintainer: "I want a weighted round robin on the queues, to avoid item starvation", then "yes, build it") each queue (WORK.md Queue and Bugs, the tools' work.md) goes by turns over size, S S S M M L, from the list's turn in state/queue-turns.json; an empty size passes its turn on; an item with a "Queued:" line over 72 hours old goes right after the pinned ones; within a size the importance order below, then the oldest. History, the rule before: order by size ascending (S, M, L, XL), then by importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what runs by itself) > feature asked for > docs > polish (and what the maintainer called "not important"). Each item carries its size and kind after its bold title, e.g. `*(S · bug)*`. A new item goes in by the same rule. Move-outs (no visible change) go after every visible item (the maintainer, 2026-10-06: "yes reorder the queue, move-outs last", for colleagues to get the polished product fast); queue-add.py ranks them so. Bugs have their own list (the bug runner). The tests job's "<test> fails on vX.Y.Z." bugs go after every other bug, whatever their size (the maintainer, 2026-10-09: "move test bugs to the bottom plz"; groom.py rank(), tools 11cd7c7).

SHIPPED 2026-10-21 (tools 4374ecfd), the maintainer: "I want a weighted round robin on the queues, to avoid item starvation", then "yes, build it"): each build queue picks by turns over size S,S,S,M,M,L (3:2:1), within a size bug first then importance then oldest; an item waiting >3 days goes next; pinned still first; the shown order is the real one. The old rule is kept above as history; failing-test bugs moved to the tests runner's own queue.

Test bugs last in Bugs (the maintainer, 2026-10-22: "make sure tests stay last in bugs until we get a separate test queue"): moot since 2026-10-22 12:14. The tests runner holds them in dev/tests-work.md (20 moved from the Bugs once), and the tests job queues new ones there; none reach the Bugs. Its tools item was dropped from the inbox unapplied.

**Why:** 2026-09-30 the maintainer asked "ORDER (queue) BY size, importance", then settled it: "size asc, importance desc".

**How to apply:** new items go into dev/inbox/<pos>-<name>.item with a spec in specs/ (README there: "Adding to the queue while the runner works"); find <pos> by this rule instead of putting new items on top; the maintainer's own "important"/"not important" shifts the kind. Related: [[autonomous-queue-work]], [[usage-conservative]].

Grooming is the runner's job, not the maintainer's (2026-10-06: "groom the queue, I'd rather not ask you to do it
randomly, but you do it yourself somehow"): runner/groom.py sorts by this rule at every inbox apply; an item the
maintainer placed by hand carries "Pinned: …" and keeps its place; a weekly session drops only what is proven
shipped or duplicated and asks about the rest.

No pins to the bottom, any queue (the maintainer, 2026-10-22: "I'd rather you not pin stuff to the bottom of the queue (any queue) but just move it there, so that if it stays too long our priority algo saves it from starvation"). A "Pinned: last" item never takes the 72 h jump, so it can starve. Low items (polish the maintainer wants last) get the bottom placement that still ages (queued in tools 2026-10-22); until it ships, no new "Pinned: last" lines.
