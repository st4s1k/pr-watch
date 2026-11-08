# ticket-settle

A mod for ticket sessions. It hands a chat over and starts it fresh; the ticket goes on, only the chat is cleared.
The steps are the "Settle" section of `prw-ticket-workflow` (no skill of its own). The mod gives:

- one tool, `mcp__ticket-settle__clear`, called after the session wrote a `## Hand-over <name>` section in the ticket's
  WORK.md. At the end of that turn the chat clears; at the start after the clear one prompt (Resume and the key)
  continues from the section. The flag lives in the mod's memory, no file.
- the command `/settle`, which runs the team's `ticket-workflow` (else `prw-ticket-workflow`) on its Settle section.
  It is added only in an interactive session whose folder has no `.claude/skills/settle`, so the pr-watch clone keeps
  the dev chat's own `/settle`.

It is separate from the dev chat's /settle on purpose (DECISIONS.md, 2026-11-08): no shared code, file or flag.
It adds nothing in a session PR Watch started (`PR_WATCH_BACKGROUND` set) nor in `claude -p`.

- Install: `ln -s <this folder> ~/.claude/skills/ticket-settle-mod`, then `/reload-plugins` in open sessions.
- Allow the tool without a prompt: `"mcp__ticket-settle__clear"` in `permissions.allow` of `~/.claude/settings.json`.
- Check: `./check.sh` must end with ALL CHECKS PASSED. `.claude-plugin/types/` is written by the engine when the mod
  loads; a fresh worktree has none (see the create-mod skill).
