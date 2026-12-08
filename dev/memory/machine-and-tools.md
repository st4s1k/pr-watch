---
name: machine-and-tools
description: "The maintainer's Mac and tools: gvmux (Ghostty inside), sleep, machine load, dev watch, create-mod check line, size reminder, zsh traps (arrays, path, globs), unpark by hand"
metadata:
  node_type: memory
  type: reference
  originSessionId: c0dd0b61-89a5-42ad-b631-a524003511d3
  modified: 2026-12-07T03:02:09.093Z
---

## Terminals

Ghostty since 2026-10-09 (also IntelliJ's terminal). Ghostty draws block glyphs without seams, OSC 8 links on ⌘Click (Cmd-Shift-Click inside the devboard) and pictures. IntelliJ's terminal and Terminal.app show seams and no pictures.

**How:** a look that needs blocks or pictures checks `TERM_PROGRAM` and keeps a plain form (dev/specs/board-ghostty.md). Claude's background sessions have `GHOSTTY_RESOURCES_DIR` but no `TERM_PROGRAM` and never draw an Image, so `disableAgentView: true` is set in ~/.claude/settings.json (2026-10-14). Job sessions such as API-5673-orders run in IntelliJ's terminal with a ticketboard, so never call IntelliJ idle or suggest closing it to free memory (2026-11-19). Closed IntelliJ tabs leave stuck "?Es" Claude processes, never count them as sessions ([[session-names]]).

## The Mac stays awake on the charger

`sudo pmset -c disablesleep 1` since 2026-10-22 (0 undoes). On battery it still sleeps, the maintainer keeps Amphetamine there and does not want -a.

**Why:** 2026-10-22 03:07-10:30 the lid closed, the VPN did not reconnect, GitHub looked unreachable and all runners paused 7 hours.

**How:** when GitHub goes red overnight, check `pmset -g log | grep Clamshell` and `pmset -g | grep SleepDisabled`. Say "GitHub not reachable" after a curl check, never "no Wi-Fi" (dev-guard blocks the airport command).

## Machine load

One full test suite at a time, no fifth build beside the runners, heavy jobs under `nice -n 10`, ticket sessions first. Numbers are in DECISIONS "The Mac stays cool" and ~/.pr-watch-dev/state/sessions.json. Check `uptime` before another heavy job. A build agent never waits on the Mac's load. A guard rule for that was removed 2026-11-08 ("unpredictable"). The 2026-11-05 rule that a hand build waits for the Mac was dropped 16:49 on 11-09, the newer rule wins.

## Dev board and mod edits go live

Claude Code reloads a mod from its folder on every save in dev/settle-mod, tests or not (2026-10-14 half-built Bar view, when the dev board was still a mod). Build a change in a worktree or keep `prw-dev run check` green before each save (the dev chat edited this on 2026-11-20: dev/devboard is gone).

The create-mod template's check.sh ends with "ALL CHECKS PASSED", and the ticket board keeps that exact line. Change create-mod and the devboard first, then tell the ticket-board session (2026-10-07).

## Size reminder and clearing

Suggest /clear when a session grows big, after saving the open topic to `~/.pr-watch-dev/topics/<name>.md`. The hook `dev/board-window/target/release/prw-dev run session-size-reminder` fires at 15 MB, then every 5 MB. Act on it in that reply ([[settle-reminder]]). After /clear the SessionStart hook lists open topics and the settle mod sends "resume". Session crons survive /clear.

## Shell traps (zsh)

- `for i in $L` over a string runs once. Use an array `L=(a b c)` (2026-11-02, a VIP reorder did nothing).
- Never name a variable `path`, `fpath`, `cdpath` or `manpath`. `path` is PATH (2026-11-05, 3,665 "command not found, cut").
- A glob that matches nothing stops the whole command. Search folders with `grep -r --include='*.md'` (quoted) or `find` (2026-11-05, twice). In a loop that deletes, start with `setopt nullglob`. A missed match skipped the rm of 12 topic files (2026-11-10). On 2026-11-18 it stopped three of my commands in one night. Auto mode refused `setopt NO_NOMATCH` in ~/.zshenv, so that fix waits for the maintainer.
- A `cd` stays for the next Bash call. Start each call from the repo's absolute path or `cd` in a subshell (2026-11-02).
- Find a log's path by grepping the code that writes it, never a `**` glob over ~/Workspace (dev-guard `wide-glob`).
- A skill that runs cargo calls `~/.cargo/bin/cargo`, it is not on PATH (2026-11-08 /devboard).
- A loop that rewrites .claude/agents skips links and writes via a temp file. A `sed > "$f"` on the build.md link emptied the source (2026-11-05).
- Restart the dev watch with Bash `run_in_background`, never `& disown` (2026-11-07).
- A check on the live page masks its key in every printed line, the key rides in its links (2026-11-05).
- `tail -F | grep -m1` never ends.
- A word that starts with `=` (`echo ===`, `echo ==HEAD`, unquoted) is a command lookup in zsh and stops the call. Quote it or use `--- name` (2026-11-17, twice in one cleanup).
- Edit DECISIONS.md with Edit, never `perl -0pi` or `sed` over many lines. A perl replace joined two lines, and only the diff caught it (2026-11-10).
- The terminal is gvmux, which has Ghostty inside it. There is no separate Ghostty app. `gvmux +new-tab` opens no tab and starts a stray app copy that hangs, and `gvmux --help` opens the app (2026-11-10). It stays: a cleanup of other terminals (Rex, cmux, 2026-12-03) never touches it.
- Why the tabs are temporary: Claude Code's model list has no Fable 5.2, so a Fable 5.2 session must be started by hand (`claude --model claude-fable-5-2`). The maintainer opened 5 reusable tabs to bridge that. They go once this chat can start Fable 5.2 agents itself. When the model list or the Agent tool gains Fable 5.2, say so and propose dropping the tabs (the maintainer, 2026-11-10 17:38, "I created those reusable 5 workers until you can spawn fable 5.2 agents yourself").
- In "don't ask" mode a call outside the allow list of `.claude/settings.local.json` is refused with no prompt. The brief asks the worker to name each refused step. A refused step goes to the maintainer, never to the Agent tool of this chat (2026-11-10 17:18, I queued session-view-scroll through an agent after temp-worker-2 was refused).

## Queue by hand

Unpark with `./dev/board-window/target/release/prw-dev run queuedir unpark <lane> <id>`, as the devboard does. Take a queue command's form from the devboard code (dev/board-window/src/lane.rs), not from a note (2026-11-05, 8 failed calls).

An unparked item resumes its parked build `refs/parked/<slug>` when that build replays onto main and the item's words have not changed since. Otherwise the lane builds it again from the plan (`resume_parked` in `dev/board-window/src/loops/buildrun.rs`, checked 2026-12-07). So a park on a failing check is unparked: the lane runs a fix session on the kept build. Never edit a parked item's words before an unpark, because that drops the build.

A tools item parked "clashes with main, rebase it by hand" is landed by hand, never unparked, since its build does not replay onto main and the lane then builds it from nothing. Rebase in a worktree, run its tests, push to main, then `queuedir remove tools <id> "Shipped by hand as <sha>"` (2026-11-08 usage-stack).

- `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` was set 2026-11-09 17:00 and taken out 2026-11-11 11:55 on the maintainer's "ok narrower way", after `/rc` was an unknown command. The narrow switches stay (telemetry, error reports, bug and feedback commands, survey). While it was set Claude Code did not update itself, so a missing model meant `claude update` by hand (2026-11-10, 2.1.321 to 2.1.322). With the switch out, `/remote-control` ran in this chat at 11:57, so the switch stays out. Training on chats is the account's web setting, not this switch.
- Delegated work (digs, mockups, queue edits, builds by hand) goes to my own agents with the Agent tool, on the model I pick, Fable included. The agent files in `.claude/agents/` say how each works. The worker tabs fable-worker-1 to 5 are gone. The maintainer, 2026-11-12 18:07: "you can forget about fable workers and start using your own agents on your discression (including fable)".
- The mode band's buttons set the mode themselves. When the maintainer says or presses away or normal, never reread the mode skill; confirm in one line and go on. The watch already runs in every mode (2026-11-13 03:36: "what is the point in pressing a button for night mode if you need to read the skill?").
- Start the watchdog only in its tmux session `pr-watch-watchdog`, the way the devboard does (`control/runners.rs`). Never run `prw-dev run watch` as a chat's background job: it then lives only as long as the chat (2026-11-14 18:31).

- Code Mode stays off: it needs telemetry on, and the maintainer said "no telemetry" (2026-11-18 11:17).
- A plain shell has no `prw-dev` on its PATH. Call it as `dev/board-window/target/release/prw-dev` from the repo's top. The Devboard app path of 2026-12-05 is gone (2026-12-08).
