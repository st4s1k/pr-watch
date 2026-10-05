# Power and Pause are icon buttons; Quit is red

The maintainer (2026-10-01), while choosing the menu-bar panel's look: "one power button without text, green or red",
"red to shut down, green to power on, and it should be a button not just an icon", "quit should be red", then "in the
app itself, no need for the text on the shutdown button". Today the dashboard's header has `#powerBtn` with the
words "Shut down" / "Power on" (dashboard/index.html ~line 694, text set ~line 1157).

Build (dashboard header and the menu-bar panel, which is the same page at /panel):
- `#powerBtn` shows only the power icon, as a real button (a tinted background, a 1 px border, about 26x22 px, the
  size of the header's other buttons). Its colour says what a click does: red while PR Watch runs (click shuts it
  down), green while it is shut down (click powers it on). No text on it; its hover title and aria-label say it:
  "Shut down: no checks, reviews or updates until you power it on" / "Power on: checks, reviews and updates start
  again". Shut down always asks first, not only while a review runs (the maintainer: "need a confirmation dialog on shut
  down"): "Shut down PR Watch?", "No checks, reviews or updates until you power it on." plus, when one runs, "The
  review of auth #210 stops now."; buttons Cancel (focused) and Shut down (red). Power on does not ask. DECISIONS.md's
  Shut down rule: "It always asks first".
- Pause (`#pauseBtn`) the same way, the maintainer: "you can use play/pause icons on check pause": a pause icon
  while checks run (click pauses), a play icon while paused (click resumes); no text, the size of the power button,
  in the header's normal colour; hover title and aria-label "Pause: no PR checks or notifications until you resume"
  / "Resume: checks start again now". Its menu (timed pauses, if any) and the chip's "Paused since …" stay.
- Quit, where the page shows it (the panel's footer), is red: it stops everything too (item "Quit stops everything").
- Mockup the maintainer looked at: ~/Workspace/pr-watch-tools/specs/panel-accepted.png (the red and green
  power buttons, the red Quit).
- The tour's Power stop and the docs say the colours.
- Tests (test_pages): Shut down asks also with nothing running, Cancel changes nothing; Power on does not ask; Pause shows the pause icon while running and the play icon while paused, with no text and the
  right aria-label; the power button has no visible text, its aria-label and title per state, the red class while on and
  the green one while off; every theme's contrast for both; the panel's Quit has the red colour.
