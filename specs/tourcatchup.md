# The tour shows every part of the page

The maintainer (2026-10-01): "dont forget to update the tour while adding/removing features". The tour (`TOUR` in
dashboard/index.html) fell behind: parts shipped since have no stop.

Build (on top of the guard's removal, which took its stops out):
- Add stops, in the page's words: Power (`#powerBtn`: Shut down stops everything, Pause only the checks), the
  working hours switch (`#hoursSw`, with the hours), the My PRs tab (a private review of your own PRs; nothing goes
  to GitHub), Events log and Actions log (they open the Logs window), team presets (`#teamBtn`/`#presetsBtn`).
  Everyday parts in the first list (Power, My PRs), the rest under More.
- Go over every control in the header, the controls row, the tabs and the side column, and every existing stop's
  words, against what the page does today (e.g. the Activity stop still says "holds, notes, releases"; the card stop
  names "a hold"): fix each one that no longer holds.
- The tour's page test: every stop's target exists on a fixture page with My PRs; no stop names the guard.
- DECISIONS.md, How we build: "The tour follows the page: an item that adds, removes or changes a part changes its
  stop in the same commit." Why: the maintainer's words above.
