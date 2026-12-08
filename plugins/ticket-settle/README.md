# ticket-settle

A mod for any session on this Mac, with a ticket or without one. It hands a chat over and starts it fresh; the work
goes on, only the chat is cleared. The steps are the "Settle" section of `prw-ticket-workflow` (no skill of its own).
The mod gives:

- one tool, `mcp__ticket-settle__clear`, called after the hand-over is written. With a ticket it takes `key` and `name`:
  the `## Hand-over <name>` section in the ticket's WORK.md. With no ticket it takes `file`: a hand-over file in the
  session's own folder under `~/.claude/projects/`, never in the repo. A file outside it, or not there, is refused. At
  the end of that turn the chat clears; at the start after the clear one prompt (it begins with Resume) continues from
  the hand-over. The flag lives in the mod's memory.
- the commands `/settle` and `/handover`, which run the team's `ticket-workflow` (else `prw-ticket-workflow`).
  `/handover` saves the state, clears and resumes. `/settle` with no ticket first marks the work done and saves its
  lessons to memory. Each is added only in an interactive session whose folder has no project skill of that name, so
  the pr-watch clone keeps the dev chat's own two.
- two buttons under the prompt, `handover` and `settle`, before the usage line when there is one. A press does what
  typing the command does. They show only where the mod added both commands, and no command turns them on or off.

It is separate from the dev chat's /settle on purpose (DECISIONS.md, 2026-11-08): no shared code, file or flag.
It adds nothing in a session PR Watch started (`PR_WATCH_BACKGROUND` set) nor in `claude -p`.

- Install: `ln -s <this folder> ~/.claude/skills/ticket-settle-mod`, then `/reload-plugins` in open sessions.
- Allow the tool without a prompt: `"mcp__ticket-settle__clear"` in `permissions.allow` of `~/.claude/settings.json`.
- Check: `./check.sh` must end with ALL CHECKS PASSED. `.claude-plugin/types/` is written by the engine when the mod
  loads; a fresh worktree has none (see the create-mod skill).
