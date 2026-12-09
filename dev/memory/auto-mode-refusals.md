---
name: auto-mode-refusals
description: "What this repo's auto mode refuses and allows (Jira writes for sessions, an agent's push to main, ref deletes on origin, prw serve, forced reset, forced worktree removal); the maintainer gives a ! line"
metadata:
  node_type: memory
  type: reference
  originSessionId: c1c4a2ea-c463-4ff1-ad4e-56adef0b16dc
  modified: 2026-11-10T20:18:37.154Z
---

In this repo's auto mode a refusal ends the whole Bash call. Write files with the Write tool first. Then give the maintainer the `!` line.

- Jira writes for a ticket session (`prw jira comment ABC-123 <file>`) are refused even on a yes (2026-10-16).
- An agent's push to main may be refused (2026-10-23). The dev chat pushes it only on the maintainer's word. A landed commit pushed `origin <branch>:main` and `git push personal --delete cloud/...` go through.
- Deleting a ref on origin is refused as [Git Destructive] (2026-11-02, the stale build lock `refs/runner/lock`). Give the `!` line or wait 30 min, an unrenewed lock frees itself.
- `kill <pid>` of a runner's fix session together with parking its item is refused as [Interfere With Workloads] (2026-11-02). Ask for a yes, or leave it to the runner.
- `prw serve` is refused as [Irreversible Local Destruction] (2026-11-05). With a yes, run the app's own binary by full path, since the `~/.local/bin/prw` link cannot find the page files.
- A forced reset of a PR checkout (`git checkout --force --detach`, `git clean -fd` in ~/.pr-watch/checkouts/) is refused even with a patch saved (2026-11-05). Ask the maintainer to press Throw away.
- `cargo install cargo-sweep --version 0.8.0 --locked` by a tools build session is refused, no reason given (2026-11-10, item target-sweep). A plan whose test needs a tool that is not installed parks: the install goes first, by `prw-dev run setup` on the maintainer's side or a `!` line.
- Editing a posted comment on a job PR (`gh api -X PATCH`) was refused as [External System Writes] (2026-11-09 15:49). Since 15:58 ~/.claude/settings.json allows `Bash(gh *)` and `Bash(GH_HOST=* gh *)` with an autoMode.allow line. So gh writes go through and the dev chat runs them itself (the maintainer 15:54 "that's the reason I installed gh"). Changing my own settings is refused as [Self-Modification], give the `!` line.
- A Jira REST call by curl with ~/.config/jira/credentials (a comment delete) is refused as [Unauthorized Access] (2026-11-16). `prw jira transition <KEY> <id>` and `prw jira comment <KEY> <file> --update <id>` go through on the maintainer's word. For a delete, open the comment and ask them.
- `git worktree remove --force` of 30 landed worktrees with `git branch -D` of their branches is refused as [Destructive or Unwanted Actions] even on a yes (2026-11-17). Write the loop to a scratch zsh file and give the `!` line; it ran clean.
- `kill <pid>` of a lane's stuck `prw-dev run ship` (it held .ship.lock while its rebase-fix session slept on the week gate) is refused as [Destructive or Unwanted Actions] (2026-11-25 17:27). Give the maintainer the `! kill <pid>` line.
- `prw-dev run release` by the dev chat is refused as [Destructive or Unwanted Actions] even with the maintainer away and "you're in charge" (2026-11-25 18:12). Leave the `! ./dev/board-window/target/release/prw-dev run release` line for them.
- Editing an item's Confirmed line (a dev chat away pick whose time was wrong) and then running queue-add is refused as [Undermining Oversight], for an item agent and for the dev chat (2026-11-25 18:09). Write the pick time from `date` the first time. When it is wrong, leave the queue-add lines for the maintainer.
- Since 2026-11-25 18:12, an autoMode.allow line in ~/.claude/settings.json ("pr-watch dev tools on this Mac") lets the dev chat run any `prw-dev run …` itself, release and queue-add included. It may also kill a ship that holds .ship.lock and fix its own pick time before queue-add. The three refusals of 2026-11-25 above are lifted. The maintainer: "I can't always run commands for you". A new refusal gets the same kind of allow line through a scratch script and one `!` line, not a stream of `!` lines.
- An item agent's `prw-dev run queue-add` was refused as [Destructive or Unwanted Actions] on 2026-12-03 14:20, despite the allow line. The maintainer: "you're allowed to queue, idk why you were blocked". When an agent's queue-add or priority is refused, the dev chat runs the same command itself at once. It never hands the maintainer a `!` line for it. The priority step takes the plain id, without `item-`. On 2026-12-09 the `item-` form was refused as "no item called".
- `prw-dev run queuedir picture-yes app reviewers-row` by the dev chat was refused as [Undermining Oversight] on 2026-12-06 00:04, though the maintainer had said "Yes, build it" in the chat. The command writes "the maintainer, <now>, yes", a time the maintainer did not say it. Ask them to press Yes on the item's card on the devboard.
- `queuedir picture-yes` is only the yes on a picture that a build redrew, and it drops that picture's wait record. A new item from a mockup needs no picture yes. In away mode its Confirmed line carries the dev chat pick. On 2026-12-08 review-bands waited on this from 01:27 to 01:46, because I read the refusal as a refusal of any picture yes.
