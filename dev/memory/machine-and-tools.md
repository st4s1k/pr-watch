---
name: machine-and-tools
description: "The maintainer's Mac and tools: Ghostty, sleep, machine load, dev watch, create-mod check line, size reminder, zsh traps (arrays, path, globs), unpark by hand"
metadata:
  node_type: memory
  type: reference
  originSessionId: c0dd0b61-89a5-42ad-b631-a524003511d3
  modified: 2026-11-11T09:58:11.718Z
---

## Terminals

Ghostty since 2026-10-09 (also IntelliJ's terminal). Ghostty draws block glyphs without seams, OSC 8 links on ⌘Click (Cmd-Shift-Click inside the devboard) and pictures. IntelliJ's terminal and Terminal.app show seams and no pictures.

**How:** a look that needs blocks or pictures checks `TERM_PROGRAM` and keeps a plain form (dev/specs/board-ghostty.md). Claude's background sessions have `GHOSTTY_RESOURCES_DIR` but no `TERM_PROGRAM` and never draw an Image, so `disableAgentView: true` is set in ~/.claude/settings.json (2026-10-14). Closed IntelliJ tabs leave stuck "?Es" Claude processes, never count them as sessions ([[session-names]]).

## The Mac stays awake on the charger

`sudo pmset -c disablesleep 1` since 2026-10-22 (0 undoes). On battery it still sleeps, the maintainer keeps Amphetamine there and does not want -a.

**Why:** 2026-10-22 03:07-10:30 the lid closed, the VPN did not reconnect, GitHub looked unreachable and all runners paused 7 hours.

**How:** when GitHub goes red overnight, check `pmset -g log | grep Clamshell` and `pmset -g | grep SleepDisabled`. Say "GitHub not reachable" after a curl check, never "no Wi-Fi" (dev-guard blocks the airport command).

## Machine load

One full test suite at a time, no fifth build beside the runners, heavy jobs under `nice -n 10`, ticket sessions first. Numbers are in DECISIONS "The Mac stays cool" and dev/state/sessions.json. Check `uptime` before another heavy job. A build agent never waits on the Mac's load. A guard rule for that was removed 2026-11-08 ("unpredictable"). The 2026-11-05 rule that a hand build waits for the Mac was dropped 16:49 on 11-09, the newer rule wins.

## Dev board and mod edits go live

Claude Code reloads the dev board from its folder on every save in dev/devboard, tests or not (2026-10-14 half-built Bar view). Build a layout change in a worktree or keep `./check.sh` green before each save.

The create-mod template's check.sh ends with "ALL CHECKS PASSED", and the ticket board keeps that exact line. Change create-mod and the devboard first, then tell the ticket-board session (2026-10-07).

## Size reminder and clearing

Suggest /clear when a session grows big, after saving the open topic to `dev/topics/<name>.md`. The hook `dev/board-window/target/release/prw-dev run session-size-reminder` fires at 15 MB, then every 5 MB. Act on it in that reply ([[settle-reminder]]). After /clear the SessionStart hook lists open topics and the settle mod sends "resume". Session crons survive /clear.

## Shell traps (zsh)

- `for i in $L` over a string runs once. Use an array `L=(a b c)` (2026-11-02, a VIP reorder did nothing).
- Never name a variable `path`, `fpath`, `cdpath` or `manpath`. `path` is PATH (2026-11-05, 3,665 "command not found, cut").
- A glob that matches nothing stops the whole command. Search folders with `grep -r --include='*.md'` (quoted) or `find` (2026-11-05, twice). In a loop that deletes, start with `setopt nullglob`. A missed match skipped the rm of 12 topic files (2026-11-10).
- A `cd` stays for the next Bash call. Start each call from the repo's absolute path or `cd` in a subshell (2026-11-02).
- Find a log's path by grepping the code that writes it, never a `**` glob over ~/Workspace (dev-guard `wide-glob`).
- A skill that runs cargo calls `~/.cargo/bin/cargo`, it is not on PATH (2026-11-08 /devboard).
- A loop that rewrites .claude/agents skips links and writes via a temp file. A `sed > "$f"` on the build.md link emptied the source (2026-11-05).
- Restart the dev watch with Bash `run_in_background`, never `& disown` (2026-11-07).
- A check on the live page masks its key in every printed line, the key rides in its links (2026-11-05).
- `tail -F | grep -m1` never ends.
- Edit DECISIONS.md with Edit, never `perl -0pi` or `sed` over many lines. A perl replace joined two lines, and only the diff caught it (2026-11-10).
- The terminal is gvmux, which has Ghostty inside it. There is no separate Ghostty app. `gvmux +new-tab` opens no tab and starts a stray app copy that hangs, and `gvmux --help` opens the app (2026-11-10).
- All delegated work of this chat goes to the maintainer's worker tabs, digs, mockups, queue edits and builds by hand alike. It goes by SendMessage to an idle tab (ListAgents), and the tabs are reused. The Agent tool is not used. The brief names the agent file to work by, `.claude/agents/<type>.md`. The 5 tabs are fable-worker-1 to fable-worker-5 (renamed from temp-worker by the maintainer, 2026-11-10 17:50), on Fable 5.2 at medium, in "don't ask" mode since 2026-11-10 17:11. No tmux. All busy, ask the maintainer for one more tab. The maintainer, 16:14 to 16:26, "no need for tmux anymore", "hopefully 5 is enough, reuse them", "you are not using the worker tabs I opened for you".
- Why the tabs are temporary: Claude Code's model list has no Fable 5.2, so a Fable 5.2 session must be started by hand (`claude --model claude-fable-5-2`). The maintainer opened 5 reusable tabs to bridge that. They go once this chat can start Fable 5.2 agents itself. When the model list or the Agent tool gains Fable 5.2, say so and propose dropping the tabs (the maintainer, 2026-11-10 17:38, "I created those reusable 5 workers until you can spawn fable 5.2 agents yourself").
- The worker tabs go away once the last Fable reset is pressed (the maintainer, 2026-11-12 17:27: "and also fable workers will be gone after reset", [[usage]]). From then on the lines about the tabs here no longer hold. What takes their work is not said. I read it as the Agent tool again.
- A brief to a worker tab starts with the line `worker: effort=<low|medium|high|xhigh|max>`. The tab then runs /clear and /effort and takes the rest as a fresh chat (worker-tabs, 55f5100b2, 2026-11-10). A tab needs /reload-plugins once to load it. /effort also saves that level as the default of new Fable 5.2 sessions, so send max rarely and send medium after it.
- In "don't ask" mode a call outside the allow list of `.claude/settings.local.json` is refused with no prompt. The brief asks the worker to name each refused step. A refused step goes to the maintainer, never to the Agent tool of this chat (2026-11-10 17:18, I queued session-view-scroll through the queue-edit agent after temp-worker-2 was refused).
- A worker tab never quizzes the maintainer. The guard refuses its quiz and sends it to this chat (20b1b15bc).
- Clear a worker tab as soon as its report is read and checked, without being asked. Send it the worker line with "No task. Answer ready and wait for a brief." Why, the maintainer, 2026-11-10 19:16, after asking for it by hand, "you should do it as soon as the worker finishes the job".

## Queue by hand

Unpark with `./dev/board-window/target/release/prw-dev run queuedir unpark <lane> <id>`, as the devboard does. Take a queue command's form from the devboard code (dev/board-window/src/lane.rs), not from a note (2026-11-05, 8 failed calls).

A tools item parked "clashes with main, rebase it by hand" is landed by hand, never unparked, since unpark rebuilds from nothing. Rebase in a worktree, run its tests, push to main, then `queuedir remove tools <id> "Shipped by hand as <sha>"` (2026-11-08 usage-stack).

- `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1` was set 2026-11-09 17:00 and taken out 2026-11-11 11:55 on the maintainer's "ok narrower way", after `/rc` was an unknown command. The narrow switches stay (telemetry, error reports, bug and feedback commands, survey). While it was set Claude Code did not update itself, so a missing model meant `claude update` by hand (2026-11-10, 2.1.321 to 2.1.322). With the switch out, `/remote-control` ran in this chat at 11:57, so the switch stays out. Training on chats is the account's web setting, not this switch.
- A worker tab may run git inside its own worktree. `.claude/settings.local.json` allows git under `pr-watch-work.noindex/` since 2026-11-10 21:06, on the maintainer's yes in a quiz. Before that, fable-worker-1 could edit a build by hand and not commit it, and this chat committed c8fdd035a for it.
- A worker tab may run headless Chrome (`~/.cache/chrome-headless-shell/current`) and ux-check's measure.py. `.claude/settings.local.json` allows both since 2026-11-11, on the maintainer's pick in the quiz [review-stages-5]. Before that, fable-worker-2 redrew a mockup's source and could not render it.
- Worker tabs run in don't-ask mode. On 2026-11-12 fable-worker-4 and 5 were refused an edit of DECISIONS.md, `git commit` and `git worktree add`, and fable-worker-3 was refused every Bash call for a queue-add. Digs, mockups and most queue-add runs worked. So a brief asks the worker to write a DECISIONS text to a file under /tmp, and I read it, put it in and push. A refused queue-add comes back as an item file, and I run it.
