# The menu-bar panel, compact

The maintainer (2026-10-01), on the panel (380 px, big title, boxed rows, all-caps bands, empty states as boxes): "this
is too big for a tray app and layout is not smartly utilized", "tray apps usually have smaller sharp fonts, compact
layout", then picked a mockup: "we like the status cards from C I want them in A", then "I also like native menu stuff,
toggles look intuitive, and the lower half looks good with errors and settings and stuff".
The accepted look: ~/Workspace/pr-watch-tools/specs/panel-accepted.png (source panel.html beside it):
three states, empty, with PRs, shut down: A's toolbar line and C's tiles on top, B's native-menu rows below.

Build (the /panel view of dashboard/index.html only; the dashboard itself is unchanged):
- 300 px wide; system font, 12 px text, 11 px secondary, 10.5 px labels; rows about 22 px; no all-caps; no boxes
  around rows. Every theme (the colours are the theme's tokens, not the mockup's).
- Line 1, left to right: the Power button first, at the far left (the maintainer: "check now and shut down are too
  close to each other layout-wise": the whole status line sits between them), then the status (spinner or dot, "Checking" / "2 min ago" / "Paused since …"), the interval dropdown ("every
  1m ▾", the same picker as today), then, at the far right, **Check now** as words on a solid green button, as on the
  dashboard (the maintainer: "I want a background for the check now button", then "check now looks
  like a refresh symbol": no icon). Power is the coloured button from item "Power and Pause are icon buttons" (red while
  running, green while shut down). Its Shut down asks first, as on the dashboard (item "Power and Pause are icon buttons"),
  the question shown inside the panel. No pause icon here: Pause is the
  first toggle row below. No title line ("acme PR watch" goes; the app's name is in the menu bar).
- Four count tiles: your turn (orange when > 0), reviewing, queued ("in line should be queued"), my PRs (the maintainer: "need my prs card as well
  there on top": your open PRs; blue while some have open findings, its hover "2 with open findings"); zero is muted.
  A click on a tile picks what the list under the tiles shows (your turn by default; reviewing, queued, my PRs),
  the picked tile outlined, with one caption line over the list naming it and what a row does; it never opens the
  dashboard. The maintainer: "it's unclear what happens when I click on the other cards": each tile's list, as in
  panel.png states 2a-2d:
  - your turn: PRs waiting for you; hover: Review now, GitHub ↗ (a row click: GitHub).
  - reviewing: the pass running now with its step and time; hover: Stop, GitHub ↗.
  - queued: what starts next, in order ("1st", "2nd"), with the drag handle (item "Drag the review queue"); hover: ↑,
    ↓, Go first; "Reset to automatic order" when you placed any.
  - my PRs: your PRs with their private review state ("2 findings", "behind main" in red, "queued", "nothing found"
    in green); hover: Copy prompt, Review now, GitHub ↗.
- Then the Your turn rows and the Review queue rows, one line each: repo tag, title (ellipsis), and #N, a check pill
  (red / amber as on the cards) or the step ("step 3/6", "next"). On hover a row shows its actions in place of its
  number, the same as its card's (Review now, Go first, Approve, Stop, Copy as prompt for My PRs) and "GitHub ↗"; a
  click on the row opens the PR on GitHub in the browser, not the dashboard. A
  band with no rows is not shown (the tiles already say zero); at most 5 rows a band, then "+3 more".
- Paused (the maintainer: "there is no paused state in the examples"; panel.png state 5): line 1 says "Paused since
  21:50" with an amber pause mark and no interval; Check now is grey and does nothing (Pause turns Check now off too,
  DECISIONS), its hover "Paused: resume to check"; the Pause checks switch is on, in amber; tiles and rows stay.
- Shut down: only line 1 ("Shut down since 21:40", the green power button, Open) and one line "Nothing is checked,
  reviewed or updated until you power it on."
- The maintainer: "I want to avoid redirecting to the main app when possible". What can happen in the panel does:
  the tiles and rows above; Errors opens a view inside the panel ("‹ Back", the open errors with their fix hint,
  Acknowledge, Copy details, and one line "All errors, also closed ones: open the dashboard"); the Shut down question
  shows inside the panel. Only Open the dashboard, Settings… (too big for 300 px) and Logs (its own small window) open
  a window. Mockup: specs/panel-accepted.png (states 2 and 3).
- Below, native-menu rows (full-width, highlight on hover, a thin separator between groups):
  - Pause checks, then Automatic review and Notifications, each with its switch at the right of its row (the whole
    row toggles). The maintainer: "I want to make the pause button a toggle first in the list of toggles". Pause checks
    on = paused (the chip says "Paused since …"); its timed pauses, if any, stay in the dashboard.
  - Open the dashboard (⌘D), Logs, Errors (with its badge), Settings… (⌘,).
  - Quit (⌘Q), in red: just "Quit", the panel is PR Watch's own (the maintainer: "Quit is enough, remove PR Watch").
  The shortcuts work while the panel is open. Shut down shows only these menu rows under its status line.
- Tests (test_pages panel): a tile click changes the list and opens nothing; a row's hover actions post the same
  actions as the card's; Errors opens in the panel and Back returns; width 300; the three states as in the mockup (tiles, rows, switch rows, menu rows, shut
  down); a click anywhere on a switch row toggles it; the shortcuts; a band with no
  rows hidden; tile and row clicks open the dashboard where they say; every theme's contrast; shoot.py look.
- Accepted 2026-10-01 (the maintainer: "for now everything looks good on menu panel side", "закрепи": lock it in).
  The picture is frozen at specs/panel-accepted.png (source panel-accepted.html); build to it, do not restyle it.
- DECISIONS.md, a rule next to "A click on the menu-bar icon opens its panel": "The menu-bar panel is compact and does
  its work in place: 300 px, small system type; Power at the far left, Check now at the far right; four count tiles
  (your turn, reviewing, queued, my PRs) that pick the list; rows act in place (hover actions, a click opens GitHub);
  errors and the Shut down question show inside it; native-menu rows below (Pause checks, Automatic review,
  Notifications; Open the dashboard, Logs, Errors, Settings…; Quit in red). Only Open the dashboard, Settings and
  Logs open a window." Why: the maintainer's words above ("too big for a tray app", "avoid redirecting to the main
  app when possible", "I like native menu stuff").
- When item "My PRs rebase themselves when main moves" ships, its "Auto-rebase my PRs" toggle row joins the switch rows
  after Notifications (the one agreed addition to the accepted picture).
