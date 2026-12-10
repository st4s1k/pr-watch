---
name: machine-and-tools
description: "The maintainer's Mac + tools: gvmux terminal, Mac awake on charger, machine load, mod/devboard edits go live, size reminder, zsh traps, unpark/landing by hand, delegation via Agent tool, mode band, watchdog in tmux, no prw-dev on PATH"
metadata:
  node_type: memory
  type: reference
  originSessionId: c0dd0b61-89a5-42ad-b631-a524003511d3
  modified: 2026-12-10T09:58:06.493Z
---

## Terminals

Ghostty since 2026-10-09 (+ IntelliJ's terminal). Ghostty: block glyphs w/o seams, OSC 8 links on ⌘Click (Cmd-Shift-Click inside devboard), pictures. IntelliJ terminal + Terminal.app: seams, no pictures.
- Look needing blocks/pictures: check `TERM_PROGRAM`, keep a plain form (dev/specs/board-ghostty.md). Claude background sessions have `GHOSTTY_RESOURCES_DIR` but no `TERM_PROGRAM`, never draw an Image → `disableAgentView: true` in ~/.claude/settings.json (2026-10-14).
- Job sessions (e.g. API-5673-orders) run in IntelliJ's terminal w/ a ticketboard: never call IntelliJ idle or suggest closing it to free memory (2026-11-19). Closed IntelliJ tabs leave stuck "?Es" Claude processes: not sessions ([[session-names]]).
- Terminal = gvmux (Ghostty inside); no separate Ghostty app. `gvmux +new-tab` opens no tab + starts a hanging stray app copy; `gvmux --help` opens the app (2026-11-10). Stays: cleanup of other terminals (Rex, cmux, 2026-12-03) never touches it.

## Mac awake on charger

`sudo pmset -c disablesleep 1` since 2026-10-22 (0 undoes). On battery it still sleeps; maintainer keeps Amphetamine there, doesn't want -a.
Why: 2026-10-22 03:07-10:30 lid closed, VPN didn't reconnect, GitHub looked unreachable, all runners paused 7 h.
How: GitHub red overnight → `pmset -g log | grep Clamshell` + `pmset -g | grep SleepDisabled`. Say "GitHub not reachable" after a curl check, never "no Wi-Fi" (dev-guard blocks the airport command).

## Machine load

1 full test suite at a time, no 5th build beside runners, heavy jobs `nice -n 10`, ticket sessions first. Numbers: DECISIONS "The Mac stays cool" + ~/.pr-watch-dev/state/sessions.json. `uptime` before another heavy job. A build agent never waits on Mac load (guard rule removed 2026-11-08 "unpredictable"; the 2026-11-05 rule that a hand build waits dropped 16:49 on 11-09, newer wins). Build brief says: check red from load alone → wait + rerun, never push red (usage part 4 brief said push when green; agent pushed 3630fb27b w/ `prw-dev run check` red from load timeouts). Parked "fmt" check failure → `cargo fmt --check` on main first, main may be the unformatted one (2026-11-24 a test fix parked twice for main's own files).

## Edits go live

Claude Code reloads a mod from its folder on every save in dev/settle-mod, tests or not (2026-10-14 half-built Bar view, dev board was a mod then). Build in a worktree or keep `prw-dev run check` green before each save (dev/devboard gone, 2026-11-20). create-mod template's check.sh ends "ALL CHECKS PASSED", ticket board keeps that exact line: change create-mod + devboard first, then tell the ticket-board session (2026-10-07).

## Size reminder + clearing

Suggest /clear when a session grows big, after saving the open topic to `~/.pr-watch-dev/topics/<name>.md`. Hook `dev/board-window/target/release/prw-dev run session-size-reminder` fires at 15 MB, then every 5 MB; act in that reply ([[settle-reminder]]). After /clear SessionStart hook lists open topics, settle mod sends "resume". Session crons survive /clear.

## Shell traps (zsh)

- `for i in $L` over a string runs once → array `L=(a b c)` (2026-11-02 VIP reorder did nothing; worktree list stayed 1 word).
- Never name a var `path`, `fpath`, `cdpath`, `manpath` (`path` = PATH; 2026-11-05 3,665 "command not found, cut").
- Glob matching nothing stops the whole command: search w/ `grep -r --include='*.md'` (quoted) or `find` (2026-11-05 x2); deleting loop starts `setopt nullglob` (2026-11-10 skipped rm of 12 topic files; 2026-11-18 stopped 3 commands in a night). Auto mode refused `setopt NO_NOMATCH` in ~/.zshenv → waits for the maintainer.
- `cd` stays for next Bash call: start from repo's absolute path or `cd` in a subshell (2026-11-02).
- Find a log's path by grepping the code that writes it, never `**` over ~/Workspace (dev-guard `wide-glob`).
- Skill running cargo calls `~/.cargo/bin/cargo` (not on PATH; 2026-11-08 /devboard).
- Loop rewriting .claude/agents skips links, writes via temp file (`sed > "$f"` on the build.md link emptied the source, 2026-11-05).
- Restart dev watch w/ Bash `run_in_background`, never `& disown` (2026-11-07). Check on the live page masks its key in every printed line (key rides in links; 2026-11-05). `tail -F | grep -m1` never ends.
- Word starting `=` (`echo ===`, `echo ==HEAD`) = command lookup, stops the call: quote it or `--- name` (2026-11-17 x2 in 1 cleanup).
- Edit DECISIONS.md + any source file w/ Edit, never multi-line `perl -0pi`/`sed`: joined 2 lines on DECISIONS.md, diff caught it (2026-11-10); 2026-11-12 a build's `perl -0pi -e 's|..|..|'` garbled minefold.rs + minerow.rs (a Rust closure's `|` ends the pattern).
- `prw-dev` is on PATH since 2026-12-10 07:15: `~/.local/bin/prw-dev` links `dev/board-window/target/release/prw-dev` (like `ticketboard`). Before, plain shell had none: 2026-12-08 and 2026-12-10 07:07 "command not found" on `prw-dev run usage --gate`. Another Mac: make the same link after its first build.
- Fable 5.2 tabs (temporary): Claude Code's model list had no Fable 5.2, so a session needed `claude --model claude-fable-5-2` by hand; maintainer opened 5 reusable tabs (2026-11-10 17:38 "I created those reusable 5 workers until you can spawn fable 5.2 agents yourself"). Gone, see Delegation.
- "Don't ask" mode: a call outside `.claude/settings.local.json` allow list is refused w/o prompt; brief asks the worker to name each refused step; a refused step goes to the maintainer, never to this chat's Agent tool (2026-11-10 17:18 queued session-view-scroll via an agent after temp-worker-2 was refused).

## Queue by hand

- Unpark: `./dev/board-window/target/release/prw-dev run unpark <lane> "<title>" [item file]`, as the devboard does (`LaneCmd::unpark_command`, lanecmd.rs; tools: title only). Take a queue command's form from `dev/board-window/src/lanecmd.rs`, not a note (2026-11-05 8 failed calls).
- Before unparking a kept build: `git merge-tree --write-tree --name-only origin/main <parked sha>` (no --merge-base: git finds the fork point; `git log $(git merge-base <sha> origin/main)..<sha>` lists what lands). Clash → rebase it by hand first (build agent, `git update-ref` w/ old value), then unpark; else the lane builds the whole item again from its plan (2026-12-10 usage-card: unparked, caught, parked again; I guessed part 3 as the base, briefed "2 test files", part 3 code clashed too).
- Unparked item resumes its parked build `refs/parked/<slug>` when it replays onto main + the item's words are unchanged; else lane builds again from the plan (`resume_parked`, `dev/board-window/src/loops/buildrun.rs`, checked 2026-12-07). So a park on a failing check is unparked (lane runs a fix session on the kept build). Never edit a parked item's words before unpark (drops the build).
- Picture "no" on a parked tools item: never unpark (tools unpark lands the parked build as is, `resume_parked` tools.rs:352), never edit its words (drops the build). Build agent commits the fix on top of `refs/parked/<slug>`, then `git update-ref refs/parked/<slug> <new> <old>`; on the yes, unpark lands it (2026-12-10 usage-card, 61eb461c79).
- Tools item parked "clashes with main, rebase it by hand" → landed by hand, never unparked (build doesn't replay → lane builds from nothing): rebase in worktree, run its tests, push main, `queuedir remove tools <id> "Shipped by hand as <sha>"` (2026-11-08 usage-stack). A parked item is landed at once in any mode, never "raise in the morning" (2026-11-14 08:14 night mode tools park sat 90 min). By-hand landing of a parted item removes only parts shipped or re-queues the rest the same minute (47d2cf7e8 shipped part 1 of 2, `queuedir remove` dropped part 2, 2026-11-15 01:48).
- Start watchdog only in tmux session `pr-watch-watchdog`, the way devboard does (`control/runners.rs`); never `prw-dev run watch` as a chat's background job (lives only as long as the chat; 2026-11-14 18:31).

## Delegation, mode, switches

- Delegated work (digs, mockups, queue edits, hand builds) → my own agents via Agent tool, model my pick, Fable included; agent files in `.claude/agents/`. Worker tabs fable-worker-1..5 gone. 2026-11-12 18:07 "you can forget about fable workers and start using your own agents on your discression (including fable)".
- Mode band buttons set the mode themselves: on away/normal said or pressed, never reread the mode skill; confirm in 1 line, go on; watch already runs in every mode (2026-11-13 03:36 "what is the point in pressing a button for night mode if you need to read the skill?").
- `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` set 2026-11-09 17:00, removed 2026-11-11 11:55 on "ok narrower way" (`/rc` unknown). Narrow switches stay (telemetry, error reports, bug/feedback commands, survey). While set Claude Code didn't self-update → missing model = `claude update` by hand (2026-11-10, 2.1.321 → 2.1.322). Out: `/remote-control` ran in this chat 11:57 → stays out. Training on chats = account's web setting, not this switch.
- Code Mode stays off: needs telemetry on, maintainer "no telemetry" (2026-11-18 11:17).
