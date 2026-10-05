# The author on its own line, as GitHub does

The maintainer: "I don't like how names are displayed ... github handles this better" (the name after the title
wrapped onto a line of its own under a long title, "· sam-wright"). Chose mockup A ("A, go on"):
~/Workspace/pr-watch-tools/mockups/author-A.png.

- Cards (every band, also Reviewing now): the top line is the repo tag, the title and the actions (Review now,
  Unblock); the "#N" moves to a small muted line right under it: "#215 by Lena Kim" (display name, the login
  when there is none, the login on hover). Then the status line as today. `.card .meta` 12.5px, muted.
- Recent: the name leaves the bold line; the small time line ends with it: "08:28 · 47 min ago · by James Okafor".
  An item whose text already names the author ("new PR by Lena Kim", "reply from James Okafor") adds none.
- The menu-bar panel's rows and every other place that shows the author after a title follow the same rule
  (the name never sits after the title).
- The "#N" stays findable: tests that look for it look in the card.
- Tests: the title line holds no author; the meta line says "#N by <name>" with the login as its title; Recent's
  time line carries the name, not twice. Phone width and every theme: no sideways scroll (shoot.py).

## Also: the reviewing card's session lines become one
The maintainer: "seems redundant now that we have open terminal button" (the line "running in background (tmux
pr-watch-billing-58) Open terminal Stop" under "by session 35fba710").
- One line: "by session 35fba710 · Open terminal · Stop". The words "running in background (tmux …)" go; the tmux
  session's name moves to Open terminal's hover ("Open the review's terminal: tmux pr-watch-billing-58").
- A pass without a terminal (none to open) keeps "by session …" and Stop.

## Also: a flaky panel test
`test_pages.Pages.test_the_panel_shows_the_chip_the_controls_and_the_bands` compared "James Okafor replied · 48 min"
while the page said "49 min" (a minute boundary during the run; it cost a rerun on 2026-09-30). Read the age from
the page's injected clock, or compare without the minutes.
