# ticket-board

The ticketboard mod (`ticketboard/`): the ticket-workflow skill's progress for one story, in a Claude Code pane, and
one status line. SPEC.md says what it is, DECISIONS.md what was decided version by version, WORK.md what is being built
now and what is open.

## Working here

- **This folder is live.** Claude Code's `skills/ticketboard` links to `ticketboard/`, and every session reloads the mod
  by itself when a file there changes. Build on a branch in a git worktree outside this folder (the session's
  scratchpad), and merge only finished, checked work.
- The reader's program is the Rust crate `crates/ticketboard` (out of the workspace, its own `target/`): test it with
  `cargo nextest run --manifest-path dev/ticketboard/crates/ticketboard/Cargo.toml`. `prw-dev run setup ticketboard`
  builds it and links it as `~/.local/bin/ticketboard`. No `prw` call, no `prw-core`, no `prw-jira`: the board runs with
  no `prw` on the machine.
- A worktree has no `ticketboard/.claude-plugin/types/`: build it from plugin-authoring's types file, as the create-mod
  skill says. Without it tsc fails with "Cannot find module 'claude-code/testing'".
- `./check.sh` in `ticketboard/` runs every check and must end with ALL CHECKS PASSED. Then fast-forward main, bump
  `version` in `ticketboard/.claude-plugin/plugin.json`, and add the version's entry to DECISIONS.md.
- Never reinstall `ticketboard@ticket-tools` from the marketplace: it takes the name, and the linked copy stops loading.
- Ticket board work is queued in the tools lane (`dev/queue/tools/`): the tools runner builds items for
  `dev/ticketboard` with its own `check.sh` and version bump (the maintainer, 2026-10-13: "yes", once the board
  installs from Setup's Extras). A small change you already understand may still be built by hand as below.
- Live after `prw-dev run setup ticketboard`, which links the skill and points the marketplace here.
- Commit each finished change on pr-watch's main: pull first, push right after. The runners push main too, so a
  commit left unpushed collides with theirs.
- The tests press buttons by key, so they never prove a click lands. For hover and clicks, run the worktree's copy in
  tmux in a service repo (`claude --plugin-dir <worktree>/ticketboard`; it has its own $.store), type `/ticketboard`,
  send mouse escapes with `tmux send-keys -l` (`\e[<0;X;YM` then `\e[<0;X;Ym` a click, `<35;` a hover, `<64;`/`<65;`
  the wheel) and read `tmux capture-pane -p -e`. Never press Start on the start question: it sends a prompt.
- Tests, fixtures and code use made-up names only (ABC-123, acme-*, github.example, jira.example), never a real repo,
  URL, ticket key or person.
- The shape is the create-mod skill's Step 4: `register.tsx` holds the board's own events; a feature with hooks of its
  own has its own file; what decides is pure and tested without stubs; components draw behind `ui/context.ts`; no file
  over 300 lines.

## The board and the ticket-workflow skill are one system

The ticket-workflow skill's `SKILL.md` owns the shape of a story's WORK.md. Its section "What the ticket board
reads" lists every element the board parses: when the board starts reading something new, or a need can only be met
by WORK.md carrying a fact, change that table and the skill's instructions in the same change, and say so.

## Other sessions

- The pr-watch-dev sessions build the board, in this repo (the maintainer, 2026-10-13: "no need for another session,
  given that we have the same repo"). The create-mod skill and the devboard are in dev/.
- Find sessions with ListAgents; show the maintainer a request before sending it (global CLAUDE.md).
