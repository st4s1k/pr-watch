# ticket-board

The ticketboard mod (`ticketboard/`): the ticket-workflow skill's progress for one story, in a Claude Code pane, and
one status line. SPEC.md says what it is, DECISIONS.md what was decided version by version, WORK.md what is being built
now and what is open.

## Working here

- **This folder is live.** `~/.claude/skills/ticketboard` links to `ticketboard/`, and every session reloads the mod
  by itself when a file there changes. Build on a branch in a git worktree outside this folder (the session's
  scratchpad), and merge only finished, checked work.
- A worktree has no `ticketboard/.claude-plugin/types/`: build it from plugin-authoring's types file, as the create-mod
  skill says. Without it tsc fails with "Cannot find module 'claude-code/testing'".
- `./check.sh` in `ticketboard/` runs every check and must end with ALL CHECKS PASSED. Then fast-forward main, bump
  `version` in `ticketboard/.claude-plugin/plugin.json`, and add the version's entry to DECISIONS.md.
- Never reinstall `ticketboard@ticket-tools` from the marketplace: it takes the name, and the linked copy stops loading.
- Commit each finished change. Never push: this repo is local.
- Tests, fixtures and code use made-up names only (ABC-123, acme-*, github.example, jira.example), never a real repo,
  URL, ticket key or person.
- The shape is the create-mod skill's Step 4: `register.tsx` holds the board's own events; a feature with hooks of its
  own has its own file; what decides is pure and tested without stubs; components draw behind `ui/context.ts`; no file
  over 300 lines.

## The board and the ticket-workflow skill are one system

`~/.claude/skills/ticket-workflow/SKILL.md` owns the shape of a story's WORK.md. Its section "What the ticket board
reads" lists every element the board parses: when the board starts reading something new, or a need can only be met
by WORK.md carrying a fact, change that table and the skill's instructions in the same change, and say so.

## Other sessions

- pr-watch-dev (`~/Workspace/pr-watch-tools`) keeps the create-mod skill and devboard; it sends requests here.
- The pr-watch session decides when channels retire (WORK.md, "Open").
- Find sessions with ListAgents; show the maintainer a request before sending it (global CLAUDE.md).
