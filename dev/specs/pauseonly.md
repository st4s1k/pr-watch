# One way to stop the automatic checks: Manual

The maintainer (2026-10-02/03), on Pause turning Check now off and silencing critical notifications: "seems like pause
was just a way to stop autocheck, extra stuff that it does, I don't remember asking"; "I wonder if we need pause and
manual together"; "I don't remember asking for pause having a timer"; then: "I like manual cause it implies something,
that the user should press the button, but pause doesn't do this, it's vague, unclear what can I do as a user when I
paused and what is happening when I pause". Without Pause's extras and timer the two were the same; **Manual stays,
Pause goes.**

Build:
- **Manual** (check_interval 0) is the one way to stop the watcher's own PR checks: only Check now checks; what it
  finds is handled as usual (notifications, automatic review); a critical error notifies as always; updates go on.
  Its texts say what to do: the chip "Manual · press Check now · last check 14:41"; hovers "Manual: PRs are checked
  only when you press Check now".
- **No button for it** (the maintainer: "what if we make manual part of the picker"): Manual is only the interval
  picker's "manual" (it is there today). The Pause button goes from the dashboard row and the panel's line 1 (the
  panel's line 1: Power alone at the far left, then at the right the picker and Check now, Check now at the far right
  edge: the maintainer, "and move the check button to the right"; the picker next to Check now, never next to Power: "do
  you see how every 1m is right next to the power off? are we powering off every 1m?"). In Manual the picker reads "manual ▾"; going back is picking an
  interval (and a check at once, as Resume did). Nothing is remembered.
- **Pause goes:** the pause API action, the "Paused since …" strip and chip, the panel's paused dot, the menu-bar
  icon's paused badge (the icon shows Manual its own way: the badge becomes a small hand, or none: pick the plainer and
  say which), the 1 hour / until I resume question (dashboard and panel). A watcher or config that is paused when this
  ships opens in Manual with its interval remembered, said once on the page ("Pause is now Manual: press Check now, or
  the Manual button to go back to every 1m").
- After hours keeps its "manual" (only Check now until the hours start).
- Notifications: only their own switch turns them off (critical always on).
- Texts, tour, docs, settings help, DECISIONS.md (the Pause decisions go or change; "Manual means no PR check by
  itself" keeps, without "Pause turns Check now off too"), with the maintainer's words above.
- Tests: picking manual stops the watcher's own checks; picking an interval checks at once; no Pause button left; Check now works
  in Manual; a critical error notifies in Manual; a config paused before opens in Manual; no pause action, strip or
  badge left.

**The panel's line 1, accepted** (the maintainer, 2026-10-03: "I am positive on the combined button", then "let's
swap back check and picker"): build to `specs/panel-combined-accepted.png` (all states, the picker open with working
hours off and on; the CSS and DOM move used: `specs/panel-combined-accepted.js`). Power alone at the far left; at the
right one joined shape: the picker ("every 1m ▾", "manual ▾", "☾ every 1h ▾" after hours) and, joined to its right at
the far right edge, **Check now** (green, in words: the debate kept the words, 11 points: "press Check now" in the
status must match the button; ▶ was misleading, ↻ means the rejected Refresh); one rounded outline, a thin seam
between. Shut down: the shape hidden. The picker's menu opens under the shape, right-aligned with it.

**The panel's picker menu, compact** (the maintainer, 2026-10-03: "the picker popup is too bulky for the panel", then
picked P2 on `specs/panel-picker-accepted.png`, column "P2 · one line per list"): in the panel the menu is narrow
(about 236 px), right-aligned under the joined shape; each interval list on ONE line with short labels ("manual 1m 5m
15m 30m 1h"), the one in force lit; with working hours on, two such lines under "inside: check every" and "outside:
check every"; the working-hours row (switch and times) small, on one line at the top. The CSS used: 
`specs/panel-picker-accepted.js`. The dashboard's menu keeps its look.

**A wrapped status keeps its dot on the first line** (seen again on v1.55.4, state 9 "Can't reach github.example.com ·
check the VPN": the dot alone on a line, the words under it; the maintainer: "the red dot is going places"). The dot
(or spinner) stays on the first line beside the first words; the wrapped words line up under the first word. Test: with
that long text, the dot's top is on the first line box (same top within 2 px).
