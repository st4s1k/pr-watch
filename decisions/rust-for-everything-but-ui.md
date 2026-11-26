---
name: rust-for-everything-but-ui
date: 2026-10-30
section: how-we-build
state: in force
---

# Rust for everything but UI (2026-10-30).

PR Watch's backend and its dev tools are Rust. JavaScript or
TypeScript stays only for UI, the page and the Claude Code plugin behind /devboard (Claude Code loads only
JavaScript plugins). No Python after the switch. No shell scripts, because they do not run on Windows. Each becomes a
`prw` command, or a command of the dev tools. Order: the app first. Its Rust items take the shell scripts that ship
with it (install, uninstall, bin/, the skills' scripts) as `prw` commands. The dev tools (the runner, run-queue.sh,
setup, the git hooks) move right after the switch, in a plan of their own. The board's reader goes to Rust now, as
decided the day before (tools/board-reader-rust). Sizes that day: Python 77,000 lines and 107,000 lines of tests.
The dev tools' TypeScript is about 73,000 lines with its tests. There are 30 shell scripts, 3,300 lines. Why: the
maintainer, 2026-10-30: "no JS/typescript except UI, no python, just rust for backend, btw shell scripts are not
cross-platform,
gotta use rust there I think as well", then quiz "App first, then dev tools".
Then (2026-11-05): the /devboard plugin is gone. The one TypeScript allowed outside the page is the settle mod.
Its 20 or so lines run /clear and "resume" inside Claude Code, which loads only JavaScript mods. Rust decides
when, and the mod only calls Claude Code. Why: quiz "Now, in tools", on the cut message ("Chats settle by
topic, not by size").
Then (2026-11-06, 12:55): the ticket board plugin moves its logic (reading Jira, syncing, sorting) to `prw` commands.
Its pane and the hooks Claude Code must load stay JavaScript. See "The empty Rust lane first clears the way for the
Python's end".
Then (2026-11-06, 13:16): a second TypeScript exception, the mode band. A local mod outside the repo, in
`~/Workspace/mods/mode-indicator`, shows the dev mode as buttons above the prompt. It adds the no-turn commands
mode-off, mode-remote, mode-night and mode-backpack. It reads `~/.pr-watch/dev-mode.json` and calls `mode.sh set`.
The mode skill stays the way to set it from the phone. The mod is local only, like `mode.sh`, and ships with
nothing. Why: the maintainer said yes at 13:16 to option 3 of the topic "mode-indicator". Claude Code loads only
JavaScript or TypeScript mods.
Then (2026-11-07): Off in the pr-watch chat also runs "/mode off" from remote, night or backpack, as the settle
mod runs /clear. So the chat reads the notes of the ended mode back. The other three buttons stay no-turn. The
resume after a clear also names the mode, its notes file and that no quiz is asked. Why: the maintainer turned
night mode off at 11:44 and no recap came. They said: "worth adding hooks for messages from the mod, when off -
recap" and "you already know how to send commands and messages from the mod".
Then (2026-11-22): the board's logic goes to its own binary in `dev/ticketboard/`, not to `prw`; its 2026-11-06 12:55 line
above no longer holds. Only the pane and the hooks stay JavaScript, and they call that binary. Why: the maintainer,
2026-11-22: "I want this to be a separate tool, isolated, independent".
Then (2026-11-26, 08:26): the mode band sets the mode with `prw-dev run mode <mode>`, no longer `mode.sh set`. A stopped
dev chat does not stop it, so the file is set at once. A refused "/mode normal" recap or Remote Control waits for the next
input. It shows an error only if it is refused again. The mod commit is `56868cc` in `~/Workspace/mods/mode-indicator`.
Why this change: on 2026-11-24 `/mode normal` was typed after the dev chat had stopped, and the mod refused it. The dev
chat added this line.
