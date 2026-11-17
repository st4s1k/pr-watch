---
name: a-shipped-items-spec-files-go-when-it-ships-audits
date: 2026-11-17
section: how-we-build
state: in force
---

# A shipped item's spec files go when it ships, and audits and plans live in dev/topics/ (2026-11-17).

dev/specs/ holds the specs of items not built yet. When `prw-dev run queuedir done` marks an item done, it deletes the
spec files that item's text names, in a commit of its own. A file stays while another queued, later or parked item or
a tracked file still names it. design-system.md and ts-kept.txt always stay. dev/notes/ is gone, and an audit or a
plan is a topic file in dev/topics/. Git keeps every deleted file.

Why: the maintainer, 2026-11-17 02:11, asked why dev/specs was so full and what it was for. It held 322 files and 56 MB,
and 149 of its 200 specs were named nowhere, since their items had shipped. At 02:12 they said yes to deleting the
unused files. They also said yes to deleting a spec when its item ships, and at 02:24 to dev/notes going. Built in
e9464eeed and 574fced51.
