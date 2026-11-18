# Usage tab: each user controls how much of their Claude plan PR Watch spends (draft 3, 2026-10-13)

The maintainer, 2026-10-13: "I want a usage tab, with gate and stuff, useful, to control own usage, especially on lower
subscriptions, I'm on x20 (which is bullshit, not x20 for the week), and I still run out, I want my fellow users to be
able to control how much they want to spend on PR Watch of their usage".
Draft 1 went through a critic and a rival designer (2026-10-13); what changed is at the end.

## Settings → Usage (a tab after Reviews)

1. **Your week**: "37 % used · resets Mon 07:59 · at this pace you reach 100 % Sat 09:00" (or "you end the week near
   72 %"; the pace of the last 24 h). Under it "5 h: 52 % · resets 01:09", and "read 14:20". A small week chart: your
   use against the hold line.
2. **PR Watch's part**: "about 6 % of your week on this Mac, 2 % today", then one row per kind of session: passes,
   model and effort, share ("Full review of others' PRs · 14 passes · Opus · 4 %"). Counted per reply since the plan's
   reset, Auto-fix and ticket sessions included. "About": the plan's % also counts the web, the phone and other Macs.
3. **Spend less**: one line, "Sonnet costs about 0.6 of Opus", a link to Reviews → Model per review (models keep one
   home).
4. Two controls:
   - **Read my plan's usage from Anthropic** · off on a new install.
   - **Leave for yourself: Off · 10 · 20 · 30 · 50 %** · greyed until the read is on; turning the read on picks 20 %
     (the user's own act: "Automatic review has no default limits" still holds).

## What "leave for yourself X %" does

- **The week**: PR Watch's sessions wait while your week is above a line that climbs evenly from 5 % at the week's
  start to 100 − X at its reset. The week's last 12 h hold nothing: what is left is lost at the reset.
- **The 5 hours**: a pass starts only if the window has room for one average pass of its kind (its last week's average)
  under 100 − X, counting the passes already running. Pro users meet this; on Max it seldom holds.
- **No flapping**: a hold ends only 2 points under its line; at most one notification a day ("PR Watch waits for your
  plan until about Thu 14:20").
- **A held pass** keeps its place in its queue; its card says "waits: your plan · goes on about Thu 14:20" (when the
  line reaches your use, or the window resets); the queue's head says the same; a running pass finishes; the
  "waits too long" clock stops while held.

## A pass that meets the limit anyway

Claude Code says the plan's limit is reached: the pass ends, its lock on GitHub is lifted, it waits in its queue for
the reset, no retry. (Today nothing in bin/ handles it: a review stalls with the PR locked "Reviewing".)

## The numbers

- The plan's %: Anthropic's own, the ones `/usage` shows, read with Claude Code's login (macOS keychain "Claude
  Code-credentials", https://api.anthropic.com/api/oauth/usage, the address Claude Code itself calls; not published).
  Kept 5 min; the token never written, never refreshed.
- A read that fails (401, 429, a changed answer): the last reading plus PR Watch's units since counts for up to 1 h,
  the line keeps climbing; then "Can't read your plan since 14:20: <why>", nothing is held, one line in Errors.
- PR Watch's share: its units turned into % with the units per % learned from readings of 10 % or more.

## For the maintainer

1. Read Claude Code's login from the keychain at all? It is the only source of the plan's %; the address may change
   with a Claude Code update; Anthropic's terms should be checked before teammates get it.
2. Review now and your own clicks: wait like the rest (DECISIONS: Review now's limits apply to it, "not a way around
   them"), or always start?
3. 20 % as the pick when the read is turned on?

## What the debate changed

- Four limits on mixed data became one number on the plan's exact %, with the share shown, not capped (a share cap
  does not stop "I still run out" when your own work takes 85 %).
- Off on a new install (draft 1's defaults held a heavy user's reviews on day one).
- The running pass that meets the limit, the 5 h room check counting running passes, no flapping, the read's failures,
  a forecast, "this Mac", counting since the plan's reset.

## Draft 3 (the maintainer, 2026-10-13: "I'd rather configure % how much I leave for PR watch instead of myself")

- The one control is **PR Watch may use: No limit · 5 · 10 · 20 · 30 · 50 % of your week** (a dropdown, Settings'
  own look; "No limit" on a new install, greyed until the read is on). It replaces "Leave for yourself".
- The budget is spread evenly over the week: PR Watch waits while its own use is above a line from 0 at the week's
  start to the budget at its reset, and while the 5 h window has no room for one more pass.
- The tab's head: "PR Watch: 6 % of its 20 % · ahead: by now it may use 2 %", the wait's end ("It waits until about
  Wed 10:20, when its budget line reaches 6 %"), a chart of PR Watch's use against its budget line, then "Your whole
  week: 37 % used · resets … · 5 h window … · read …", the kinds' rows, the read switch, the budget.
- A held card: "Waits for its budget · Wed 10:20".
- Mockup: mockups/usage-tab/usage-tab.png (A the budget at 20 %, B a new install, C a held card).

## No flapping: room for the next pass (the maintainer, 2026-10-13: "how about hysteresis", then "yes")

Replaces draft 2's "a hold ends only 2 points under its line" (on a 20 % budget the line climbs about 0.12 % an hour:
2 points would be 17 h of waiting). A pass starts only when PR Watch's use, plus what the passes already running are
expected to cost still, plus one average pass of its kind (its last week's average; about 0.2 % of the week today), fits
under the budget line; the 5 h window the same way. So passes come out evenly spaced at the budget's pace, never a
burst at the line followed by a hold. Its "goes on about" time is when the line has room for it. At most one
notification a day. The dev board's usage gate gets the same rule (tools queue: "The usage gate lets a build start
only if there is room under the pause line for it, counting the builds still running").

## From the dev board's gate (the maintainer, 2026-10-14)

The dev board's usage gate got, the same night: a resume line under the pause line (after a hold, builds go on only
once they fit under it; "can we keep em both?": the room check stays, the resume line adds to it; a gap of 0 leaves
the room check alone), and a chart that says where the week runs out (a zig-zag at the week's usual pace, the median
of its 15-minute steps with use, waiting at each hold for the resume line) and where the calendar catches up, each time
on top of its line, the days from midnight. The Usage tab takes both (WORK.md's item). Its gap is set in its own
budget's terms: the budget line climbs slowly (a 20 % budget about 0.12 % an hour), so the default is what it climbs in
about 8 h (1 point of the week on a 20 % budget), the dev board's 5 points being about 8 h of its own line. Pictures:
~/.pr-watch-dev/mockups/specs/usage-lines-accepted.png, usage-resume-accepted.png, usage-zigzag-accepted.png.

Later that night the dev board's gate got more, and the Usage tab item takes it too: the resume box shows the gap (not
the line's own %) and moves with the budget; its switch picks the mode (on: the two lines alone, no pass cost counted;
off: the room check alone); the zig-zag's row says how long passes run and wait; the Day pick names the next pause and
go-on, with rings and their times; the next pass's room line names its cost, its usual time and the line it fits under
("budget" in amber); the catch-up mark is thin grey. dev/specs/board-ghostty.md has each, with the maintainer's words.

## The lines became curves (the maintainer, 2026-10-20)

The dev board's pause line no longer starts at the calendar plus the points on the week's first instant: it starts at 0,
climbs at twice the calendar's pace and turns into the calendar plus the points, with a rounded corner. "Auto" is a
curve too, the builds' line: 0 at the start, 5 % a day, turning into the calendar less 5 %, no limit from Fri 17:00;
today's auto stays as "auto (daily)", its line kept in pieces. Each number is a box on the card. The Usage tab takes the
same shapes when it takes the gate: ~/.pr-watch-dev/mockups/usage-buildcurve (usage-buildcurve.png, body.html), and `usage/curve.py`.
