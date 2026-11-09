---
name: machine-and-tools
description: "The maintainer's Mac and tools: Ghostty, sleep, machine load, dev watch, create-mod check line, size reminder, zsh traps (arrays, path, globs), unpark by hand"
metadata:
  type: reference
---

## Terminals

Ghostty since 2026-10-09 (also IntelliJ's terminal). Ghostty draws block glyphs without seams, OSC 8 links on ⌘Click (Cmd-Shift-Click inside the devboard) and pictures. IntelliJ's terminal and Terminal.app show seams and no pictures.

**How:** a look that needs blocks or pictures checks `TERM_PROGRAM` and keeps a plain form (dev/specs/board-ghostty.md). Claude's background sessions have `GHOSTTY_RESOURCES_DIR` but no `TERM_PROGRAM` and never draw an Image, so `disableAgentView: true` is set in ~/.claude/settings.json (2026-10-14). Closed IntelliJ tabs leave stuck "?Es" Claude processes, never count them as sessions ([[session-names]]).

## The Mac stays awake on the charger

`sudo pmset -c disablesleep 1` since 2026-10-22 (0 undoes). On battery it still sleeps, the maintainer keeps Amphetamine there and does not want -a.

**Why:** 2026-10-22 03:07-10:30 the lid closed, the VPN did not reconnect, GitHub looked unreachable and all runners paused 7 hours.

**How:** when GitHub goes red overnight, check `pmset -g log | grep Clamshell` and `pmset -g | grep SleepDisabled`. Say "GitHub not reachable" after a curl check, never "no Wi-Fi" (dev-guard blocks the airport command).

## Machine load

One full test suite at a time, no fifth build beside the runners, heavy jobs under `nice -n 10`, ticket sessions first. Numbers are in DECISIONS "The Mac stays cool" and dev/state/sessions.json. Check `uptime` before another heavy job. A build agent never waits on the Mac's load. A guard rule for that was removed 2026-11-08 ("unpredictable").

A build by hand waits while queue.log says "holds, <pr> waits for the Mac" (2026-11-05, two builds at load 80 to 107 while orders-179 waited).

## Dev board and mod edits go live

Claude Code reloads the dev board from its folder on every save in dev/devboard, tests or not (2026-10-14 half-built Bar view). Build a layout change in a worktree or keep `./check.sh` green before each save.

The create-mod template's check.sh ends with "ALL CHECKS PASSED", and the ticket board keeps that exact line. Change create-mod and the devboard first, then tell the ticket-board session (2026-10-07).

## Size reminder and clearing

Suggest /clear when a session grows big, after saving the open topic to `dev/topics/<name>.md`. The hook `dev/run-queue.sh session-size-reminder` fires at 15 MB, then every 5 MB. Act on it in that reply ([[settle-reminder]]). After /clear the SessionStart hook lists open topics and the settle mod sends "resume". Session crons survive /clear.

## Shell traps (zsh)

- `for i in $L` over a string runs once. Use an array `L=(a b c)` (2026-11-02, a VIP reorder did nothing).
- Never name a variable `path`, `fpath`, `cdpath` or `manpath`. `path` is PATH (2026-11-05, 3,665 "command not found, cut").
- A glob that matches nothing stops the whole command. Search folders with `grep -r --include='*.md'` (quoted) or `find` (2026-11-05, twice).
- A `cd` stays for the next Bash call. Start each call from the repo's absolute path or `cd` in a subshell (2026-11-02).
- Find a log's path by grepping the code that writes it, never a `**` glob over ~/Workspace (dev-guard `wide-glob`).
- A skill that runs cargo calls `~/.cargo/bin/cargo`, it is not on PATH (2026-11-08 /devboard).
- A loop that rewrites .claude/agents skips links and writes via a temp file. A `sed > "$f"` on the build.md link emptied the source (2026-11-05).
- Restart the dev watch with Bash `run_in_background`, never `& disown` (2026-11-07).
- A check on the live page masks its key in every printed line, the key rides in its links (2026-11-05).
- `tail -F | grep -m1` never ends.

## Queue by hand

Unpark with `./dev/run-queue.sh queuedir unpark <lane> <id>`, as the devboard does. Take a queue command's form from the devboard code (dev/board-window/src/lane.rs), not from a note (2026-11-05, 8 failed calls).

A tools item parked "clashes with main, rebase it by hand" is landed by hand, never unparked, since unpark rebuilds from nothing. Rebase in a worktree, run its tests, push to main, then `queuedir remove tools <id> "Shipped by hand as <sha>"` (2026-11-08 usage-stack).
