---
name: auto-mode-refusals
description: "What this repo's auto mode refuses (Jira writes for ticket sessions; an agent's push to main) and allows (landed commits to main, remote cloud branch deletes)"
metadata:
  type: reference
---

In this repo's auto mode (2026-10-16):
- Jira writes on a ticket session's behalf (jira-comment.py) are refused, even on the maintainer's yes: give the
  maintainer the `! python3 ~/.claude/skills/jira-ticket/jira-comment.py ...` line to run.
- Pushing a landed commit to main (`git push origin <branch>:main`) is allowed. An agent's push to main may be refused
  by auto mode (2026-10-23); the dev chat pushes it only on the maintainer's word.
- `git push personal --delete cloud/...` goes through (refused in the morning of 2026-10-16).
- Releases are cut through `./dev/run-queue.sh release` (AGENTS.md), never by hand.
- Deleting a ref on origin is refused ([Git Destructive], 2026-11-02): freeing a stale build lock with
  `git push origin --force-with-lease=refs/runner/lock:<sha> :refs/runner/lock`. Give the maintainer that line with
  `!`, or wait: a lock not renewed for 30 min is free by itself (dev/runner/ts/originlock.ts).
- Ending a runner's fix session and its test run (`kill <pid>`) together with parking its in-flight item is refused
  ([Interfere With Workloads], 2026-11-02 18:15, the Rust fix session crawling on macOS's first-start check). Ask the
  maintainer for a yes first (their "yes" let the same command through a minute later), or leave it to the runner:
  two failed fix sessions park the item by themselves.
- `prw serve`, run to read the live page's address and key, is refused as [Irreversible Local Destruction]
  (2026-11-05). With the maintainer's yes it ran. While PR Watch runs it only prints the address
  (`crates/features/serve/src/once.rs`). Run the app's own binary by its full path. The `~/.local/bin/prw` link cannot
  find the page files.
- A forced reset of PR Watch's own checkout is refused as [Irreversible Local Destruction] (2026-11-05 23:52), even
  with the leftover files saved as a patch first. That is `git checkout --force --detach <head>` and `git clean -fd` in
  ~/.pr-watch/checkouts/<repo>-<n>, what the card's Throw away does. Ask the maintainer to press Throw away on the card.
