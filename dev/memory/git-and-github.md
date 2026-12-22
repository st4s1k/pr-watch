---
name: git-and-github
description: "Commits + repos: origin = github.com/st4s1k/pr-watch, PUBLIC since 2026-12-11 (Claude may push), delete only on the word, job repos need GH_HOST, job repos' settings out of reach, hand push to main, push DECISIONS/memory commits at once"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 0f6f059f-b4e2-48d8-9570-a51e876c5f58
  modified: 2026-12-21T19:35:13.985Z
---

## origin is public

**Public since 2026-12-11**; `pr-watch-queue` (remote `queue`, queue branch) is private. Every push is read by others at once: no company text in files, commit subjects, changelog, pictures, branch names. Check who can see it w/o a login (`curl api.github.com/repos/...`), never from this note. This folder is pushed by itself within minutes: open findings go to `~/.pr-watch-dev/topics/`, private facts to `~/.pr-watch-dev/private/`, never in here ([[notes-in-my-words]]).

- github.com/st4s1k/pr-watch = origin since 2026-11-17, fetch + push, no 2nd push address. Runners, lock ref, tags, releases live there; installed app's `UPSTREAM` points there. Its 2 workflows disabled, files stay (2026-11-17). DECISIONS "PR Watch's own code, queue and releases live on the personal github.com copy".
- It's the only copy since 2026-11-18 (every ref, release, issue, PR checked then). v1.358.6 there is an unfinished draft release.
- Claude pushes origin main there w/ plain git (its kept login).
- No `gh` on this Mac any more (seen 2026-12-17; app + dev tools call the API themselves, DECISIONS "PR Watch calls the Jira and GitHub APIs itself"); older lines that name it are from before. Read this repo by hand: `curl -s https://api.github.com/repos/st4s1k/pr-watch/actions/runs/<id>/jobs`, no login, 60 calls an hour.
- What goes public is clean first, in every commit: 1 author name (mailmap), no Co-Authored-By + "Generated with Claude Code" lines (2026-10-15), `prw-dev run strings` passes; a rewrite = filter-repo. Suggest unasked what else to clean.

## Commits, deletes, gh

- Replaced thing stays until the maintainer says delete (2026-10-05); then delete outright, no backup copies, git = backup (2026-10-08). Runner's cut items + one-offs = exceptions.
- Job PR actions go through prw first: the app approves itself (the Approve press of a review card, `MergePress::approve_typed`), the maintainer's word 2026-12-21. `prw press` lists no approve word yet; only then the REST API at `https://<job host>/api/v3` with the token from `git credential fill` (host = the job host, `GIT_TERMINAL_PROMPT=0`): `POST pulls/<n>/reviews` with `{"event":"APPROVE"}`. No gh on this Mac.
- Stacked PR's base set to main by hand drops PR Watch's link to the merged PR; old commits need the conflict path; prefer Auto-rebase (2026-11-05 a job PR).
- Job repos' settings (auto-merge, update branch, delete branch on merge) are off, nobody reachable can change them: never propose a repo setting or asking admins; PR Watch keeps its own rebase/merge/clean-up; a GitHub Action via PR = only lever (2026-10-29).
- Push to main by hand = `prw-dev run hand-push`: fetch, rebase, quick checks here, full check in the cloud, only then its turn at the lock; 2nd check only when main is no ancestor of the checked commit (so a batch built on a running one lands w/o a 2nd check, 2026-12-22).
- Push a DECISIONS or memory commit to main at once, w/ hand-push (2026-11-13 one sat local until flow watch said clone 2 behind; 3 notes commits of 2026-11-12 stayed local, flow watch "3 ahead and 7 behind").
- Deleting a workflow's last run wipes its "disabled" mark: state `deleted`, neither on nor off can be set (403), its next trigger starts it again (2026-12-17, release-dmg after the clean-up). Way back: push a change of its file to main → `active` in 15 s → disable by its id (the file name answers 403). "Off" belongs in the file: `if: vars.X == 'on'`.
- GitHub gives 60 calls an hour without a login per address: a check that asks often signs in first.
