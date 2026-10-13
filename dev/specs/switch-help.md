# A question circle next to each switch says what it does

The maintainer (2026-10-06): "tooltip question circles near the toggles explaining what they do" (queued "not last
not top").

## What

- Every switch on the dashboard and the menu-bar panel gets a small "?" circle right after its label: Automatic
  review, Notifications, each repo's Auto review (and Auto-rebase while it is per repo), Auto-rebase and Auto-fix on
  the My PRs title, Working hours in the check menu, and any switch added later (a guard test finds a switch with no
  circle). Settings keeps its help line under each field: no circle there.
- Hover (or focus, or a tap on the phone) shows a tooltip of two or three short lines, in DECISIONS' order "what it
  gives and when you need it, first": what happens when it is on, what when off, and its default. Example, Auto-fix:
  "On: the Claude session on your PR's branch is told each new finding and fixes it: tests, stages, never commits or
  pushes. Off: nothing is sent by itself; Copy as prompt and Send stay. Off by default."
- One table of the words, one row per switch, next to Settings' help in `bin/setup.py` (RULES), so the circle and
  Settings never say different things; the page gets it with the config.
- The look: a 14 px circle, "?" in the muted text colour on the soft background, 6 px after the label, the page's own
  tooltip style (as the workers ring's hover); keyboard focus shows it too; the panel's rows the same, smaller type.
  Settled by these words: no mockup needed; the build's screenshot shows it in the item's report.

## Tests

Plain functions where they can: every switch's row has on, off and default words; a guard: each switch in the
dashboard's and the panel's markup has its circle; one page test: hover and focus show the words, in every theme
readable (the gallery's contrast check).

Docs: each switch's doc page shows its circle; the tour names the circles once (the controls stop).
