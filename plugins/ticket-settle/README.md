# ticket-settle

A mod for ticket sessions: one tool, `mcp__ticket-settle__clear`, that the `ticket-settle` skill (`skills-prw/ticket-settle`)
calls after it wrote a `## Hand-over <name>` section in the ticket's WORK.md. At the end of that turn the chat clears;
at the start after the clear one prompt resumes the ticket. The flag lives in the mod's memory, no file.

It is separate from the dev chat's /settle on purpose (DECISIONS.md, 2026-11-08): no shared code, file or flag.
It adds no tool in a session PR Watch started (`PR_WATCH_BACKGROUND` set) nor in `claude -p`.

- Install: `ln -s <this folder> ~/.claude/skills/ticket-settle-mod` (not `ticket-settle`: the skill of that name is linked there), then `/reload-plugins` in open sessions.
- Allow the tool without a prompt: `"mcp__ticket-settle__clear"` in `permissions.allow` of `~/.claude/settings.json`.
- Check: `./check.sh` must end with ALL CHECKS PASSED. `.claude-plugin/types/` is written by the engine when the mod
  loads; a fresh worktree has none (see the create-mod skill).
