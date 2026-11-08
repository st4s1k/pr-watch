---
name: machine-and-tools
description: "The maintainer's Mac and tools: terminals, sleep, machine load, dev board edits go live, create-mod check line, clear-session reminder, zsh's path is PATH, unpark by hand, a glob with no match stops zsh"
metadata:
  type: reference
---

## Terminals

The maintainer moved from Terminal.app to Ghostty on 2026-10-09 (installed by brew cask) and also opens Claude in
IntelliJ's terminal. Tested that night with one printf:
- Ghostty: block glyphs drawn edge to edge (no seams; box-drawing ┃ ┇ on stacked rows join into one bar), OSC 8 links
  open on ⌘Click, pictures (the mod API's `Image`, kitty graphics). Inside the dev board the links need ⌘⇧Click (the
  board takes mouse clicks); on 2026-10-10 the maintainer declined a double-click-opens fix: "I'll use cmd shift".
- IntelliJ's terminal: links open on ⌘Click; blocks show seams between cells and rows; no pictures.
- Terminal.app: no links, blocks with seams, no pictures.

**Why:** the dev board's look depends on it (specs/board-ghostty.md: Ghostty-only block bars and a week chart, others
keep today's lines; links everywhere they work).

**How to apply:** a look that needs blocks or pictures checks the terminal (`TERM_PROGRAM`) and keeps a plain form for
the rest. Closed IntelliJ tabs leave Claude processes stuck exiting (ps "?Es") until IntelliJ quits: never count them
as sessions (see [[session-names]]).

2026-10-14: Claude Code (2.1.296) can move a running session into a process its daemon starts (`claude daemon run`,
`claude bg-pty-host`, `claude bg-spare`). That process has Ghostty's `GHOSTTY_RESOURCES_DIR` but no `TERM_PROGRAM`,
and there Claude Code shows an `Image`'s alt text, not the picture. The board draws block bars by either variable,
pictures only by `TERM_PROGRAM` (dev board 1.30.6). Docs name it a background session (agent view, its supervisor):
started by ← or /background, /fork, `claude agents`, `--bg`; mods/gallery.md says Image never draws in one. Off:
`disableAgentView: true` (or CLAUDE_CODE_DISABLE_AGENT_VIEW=1); PR Watch does not use background sessions. Set in
~/.claude/settings.json on the maintainer's "yes" (2026-10-14); tested: ← in a fresh session leaves it in the terminal.

## Network check

Say "GitHub not reachable", not "no Wi-Fi"; dev-guard blocks the airport command (see checks.md).

## The Mac stays awake on the charger

Amphetamine's "no sleep when the display is closed" never held: pmset's log shows 'Clamshell Sleep' on every lid close (2026-10-18 to 10-22, AC and battery), then a DarkWake every 15-40 min. On 2026-10-22 03:07-10:30 the company VPN (GlobalProtect) did not reconnect in those wakes, GitHub looked unreachable and all runners paused for 7 hours.

**Why:** the maintainer closes the lid at night and while driving; the runners need GitHub through the VPN.

**How to apply:** since 2026-10-22 the maintainer ran `sudo pmset -c disablesleep 1` (no sleep on the charger, lid closed or not; `0` undoes). On battery it still sleeps; the maintainer keeps Amphetamine for battery and does not want -a (2026-10-22: "charger only, amphetamine for battery"), though the log shows Amphetamine did not stop clamshell sleep on battery either. When GitHub goes red overnight, check `pmset -g log | grep Clamshell` and `pmset -g | grep SleepDisabled` first. See "Network check" above.

## Machine load

Keep the Mac cool: at most one full test suite at a time, no fifth build beside the runners, heavy jobs under
`nice -n 10`, ticket sessions first. The numbers (jobs per suite, which runners, the tests runner's limits) live in
DECISIONS "The Mac stays cool", dev/state/sessions.json and run-queue.sh; read them there, they change.

**Why:** 2026-09-26 four parallel builds plus two merge agents each running the full suite pushed the load to about 290
on 10 cores and the maintainer asked why the MacBook's fan was running; later a suite at full load made the installed
dashboard's GitHub read take 5 min and its page sat blurred under "Reading GitHub..." ("I get this often"); and the
maintainer 2026-10-21: "ticket flow never waits on the dev pipeline".

**How to apply:** start heavy jobs (suites, builds) with `nice -n 10`; queue items sequentially instead of side by side;
check `uptime` before starting another heavy job; tell build and merge agents the same. Speed matters less than a quiet
machine.

A build by hand waits while dev/state/queue.log says "holds: <pr> waits for the Mac". On 2026-11-05 I started two at
17:08 and 17:13, at load 80 to 107, with "orders-179 waits for the Mac since 16:49" in the log. At about 17:25 the
flow watch had orders#179 Queued 17 min and In review 18 min.

## Dev board edits run live

2026-10-14: the Bar view, built in the main checkout with one test still failing, showed on the maintainer's board
with the ▲▼ boxes a row too high and "about NaN h"; they sent a screenshot: "I don't think this is what it was supposed
to look like".

**Why:** the board loads from its folder and Claude Code reloads it whenever its files change, so every save in
dev/devboard is live in the maintainer's pane, tests or not.

**How to apply:** build a board change that touches layout or a new row in a worktree (../pr-watch-work/…), or keep
it in a state where `./check.sh` passes before each save; take a half-working change out of the main checkout at
once (park it as a patch) rather than leave it live.

## The create-mod check line

~/.claude/skills/create-mod/assets/template/check.sh ends with "ALL CHECKS PASSED". The ticket board (~/Workspace/pr-watch/plugins/ticketboard,
v0.25.0, 2026-10-07) keeps that exact line because create-mod expects it.

**Why:** the ticket-board session, 2026-10-07: "If you change the line, change it in create-mod and devboard first, and then I'll follow."

**How to apply:** any change to that line (e.g. a writing-std pass): change create-mod and devboard first, then tell the
ticket-board session.

## Clear-session reminder

When a pr-watch session grows big, suggest /clear, but always save progress first: what is in flight and what waits for the maintainer into the open topic's file `dev/topics/<name>.md`, and memory for anything settled. Then one line suggesting /clear and where the notes are.

**Why:** the maintainer (2026-10-04): "remind me to clear the chat ... from time to time, have a limit of some kind when you start suggesting to clear the session, but before suggesting always save progress somewhere, so that info isn't lost". Long sessions reread their whole transcript at every reply (this one reached 23 MB).

**How to apply:** the UserPromptSubmit hook `dev/run-queue.sh session-size-reminder` (in this repo's `.claude/settings.local.json`) adds the reminder at 15 MB, then every 5 MB more. Act on it in that reply. See [[usage]].

After /clear the SessionStart hook `prw-dev topics start` (matcher "startup|clear") lists the open topics and the settle mod (`dev/settle-mod`) sends "resume" (2026-11-05): the maintainer types only /clear (2026-10-20, "I see a repetitive pattern, with /clear -> resume"). Session crons survive /clear; do not redo their checks on resume.

## zsh loops need arrays

`for i in $L` over a space-separated string runs once with the whole string in zsh; write `L=(a b c)` and loop over
`$L`. **Why:** 2026-11-02 my first VIP reorder (unvip, then vip in order) changed nothing and said nothing.

## Find a file's path in the code that writes it

Before searching folders for a log or state file, grep the code that writes it for its path (dev-guard blocks the wide glob). **Why:** 2026-11-02 a `**` glob for the cargo
check logs ran past 2 min and was stopped; shipworld.mjs's cargoLog named dev/sessions/ in one grep.

## A cd stays for the next Bash call

A `cd` into a subfolder stays for the next Bash call. Start each call with `cd ~/Workspace/pr-watch &&`,
or put the subfolder's cd in a subshell: `( cd dev/runner/ts && … )`. **Why:** 2026-11-02 `cd dev/runner/ts && sed …`
stayed, and the next call's `git -C dev/queue …` found no such folder. Same root as "never cd into dev/queue and stay
there".
Gotchas: `vip <lane> <id>`; a `tail -F | grep -m1` trigger never ends (tail keeps the pipe). Never `pkill -f` a pattern that is also in your own command line (dev-guard pkill-self).


## The path variable in zsh

The Bash tool runs zsh, where `path` is the array form of `PATH`. A loop variable named `path` replaces `PATH` inside
the loop, so the shell finds no `cut` or `basename`. Name it `p` or `file`.
**Why:** on 2026-11-05 a `while read born path` loop failed 3,665 times with "command not found: cut".
**How to apply:** never name a shell variable `path`, `fpath`, `cdpath` or `manpath`.

## Unpark by hand

Run `./dev/run-queue.sh queuedir unpark <lane> <id>` to unpark an item by hand, as the devboard does. For every lane
but tools, `run-queue.sh unpark <lane> <title>` refuses to run without the item's JSON path.
**Why:** on 2026-11-05 at 00:38 I ran `run-queue.sh unpark` with the id and then with the title. All 8 calls failed
with "no item file to read", and the overnight topic's own note had given that form.
**How to apply:** take a queue command's form from the devboard's code (dev/board-window/src/lane.rs), not from a note.

A tools item parked as "it clashes with main: rebase it by hand" is landed by hand, never unparked: unpark builds it again from nothing on a new branch. Rebase its branch in a worktree, run its tests, push it to main, then `queuedir remove tools <id> "Shipped by hand as <sha>"` (`done` refuses a parked item). **Why:** on 2026-11-08 at 13:44 I unparked usage-stack after rebasing it; it would have cost a second 0.39 M build.

A tools item parked as "it clashes with main: rebase it by hand" is landed by hand, never unparked: unpark builds it again from nothing on a new branch. Rebase its branch in a worktree, run its tests, push it to main, then `queuedir remove tools <id> "Shipped by hand as <sha>"` (`done` refuses a parked item). **Why:** on 2026-11-08 at 13:44 I unparked usage-stack after rebasing it; it would have cost a second 0.39 M build.

## A glob that matches nothing stops a zsh command

In zsh a glob that matches nothing stops the whole command with "no matches found", before any part of it runs.
Search several folders with `grep -r --include='*.md'` (quoted, or zsh expands it too) or `find`, not with a list of globs.
**Why:** on 2026-11-05 a grep over `dev/queue/{tools,later,bugs,parked,rust,tests,app}/*.json` stopped at "no matches
found: dev/queue/later/*.json" and searched nothing.
**How to apply:** one `grep -r` over the parent folder, or `find`, for any search across folders that may be empty.

## The page's key rides in its links

The dashboard's key is in its address and also in its page links (`/look.css?t=<key>`).
**Why:** on 2026-11-05 a `grep -o '<link…>'` over the live Settings page printed the key into the chat.
**How to apply:** a check that reads the live page prints counts, or masks the key in every line it prints.

A shell loop that writes `sed … src > "$f"` over .claude/agents/ must skip links: `.claude/agents/build.md` is a link
to dev/agents/build.md, so the redirect empties the source before sed reads it. Write to `"$f.tmp"` and move it, and
skip `[ -L "$f" ]`. **Why:** on 2026-11-05 that loop emptied dev/agents/build.md, I committed it (b99b2472d), and the
build agent type vanished until the file was rebuilt from e16d9213b.

The dev watch restarts with Bash run_in_background, never with `& disown`: a disowned watch exits with no notice. On
2026-11-07 at 03:14 I restarted it with `& disown` and had to stop it and start it again.

A build agent never waits on the Mac's load. On 2026-11-07 at 03:51 I added a dev guard rule that refused one above
twice the cores. On 2026-11-08 at 00:44 the maintainer called it unpredictable, and at 00:45 said "let's not keep mac
coolers rusting useless". The rule is gone (552aec0bc). Heavy jobs still run under `nice -n 10`, so their sessions
come first.
