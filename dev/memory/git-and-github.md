---
name: git-and-github
description: "Commits + repos: origin = private personal copy since 2026-11-17 (Claude may push), company copy deleted 2026-11-18, delete only on the word, job repos need GH_HOST, company repo settings out of reach, hand push to main, push DECISIONS/memory commits at once"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 0727a4fa-3821-4137-9f43-1621dbeedd94
  modified: 2026-11-26T11:37:08.691Z
---


## Personal GitHub copy is home

github.com/st4s1k/pr-watch = origin since 2026-11-17 22:30, fetch + push, no 2nd push address. Private, full history since 2026-10-15. Runners, queue branch, lock ref, tags, releases live there; installed app's `UPSTREAM` points there. Its 2 workflows disabled, files stay (maintainer 2026-11-17); release-mirror copies nothing. DECISIONS "PR Watch's own code, queue and releases live on the personal github.com copy".
Company copy froze at v1.382.0, maintainer deleted it 2026-11-18 00:48; at 00:41 I checked every ref, release, issue, PR on both: nothing lived only there. The 1 release personal lacked (unfinished draft v1.358.6) is a draft on personal now.
Why: goes public later from a filtered export (tools queue's Later, "Public copy"), never this history. Before: rewrite w/ filter-repo, mailmap to personal name, drop Co-Authored-By + "Generated with Claude Code" lines, name check over every commit. 2026-10-15 "no co-authored by claude".
How: Claude pushes origin main there via gh's HTTPS login (worked 2026-11-17 22:33, after the company push was refused 16:05). Before public, suggest what to clean.

## Commits, deletes, gh

- Replaced thing stays until the maintainer says delete (2026-10-05); then delete outright, no backup copies, git = backup (2026-10-08). Runner's cut items + one-offs = exceptions.
- Job repos on the job GitHub host: gh w/ `GH_HOST` set (2026-11-03 "Could not resolve to a Repository").
- Stacked PR's base set to main by hand drops PR Watch's link to the merged PR; old commits need the conflict path; prefer Auto-rebase (2026-11-05 #139).
- Company repo settings (auto-merge, update branch, delete branch on merge) off, nobody reachable can change them: never propose a repo setting or asking admins; PR Watch keeps its own rebase/merge/clean-up; a GitHub Action via PR = only lever (2026-10-29).
- Push to main by hand = `prw-dev run hand-push`: waits its turn at the ship lock, then fetch, rebase, push (2026-12-08 a hand push failed after 1 h 52 min at the lock).
- Push a DECISIONS or memory commit to main at once, w/ hand-push (2026-11-13 one sat local until flow watch said clone 2 behind; 3 notes commits of 2026-11-12 stayed local, flow watch 18:46 "3 ahead and 7 behind").
