# Reviews at once: choose how many run side by side, per queue

The maintainer (2026-10-01): "I want to manage queues as well, just like horizontal scaling with pods, I want to
choose how many agents work at the same time for given jobs, like PR reviews and My PRs". Today bin/background.py
runs one pass at a time for everything ("when no pass runs, the smallest queued PR starts").

Words: "queue", never "line", for what waits for a review (the maintainer, 2026-10-02: "gotta replace line with
queue i think everywhere for consistency").

Build:
- Two queues, each with its own number of sessions at once: **PR reviews** (other people's PRs) and **My PRs**
  (private reviews). Config `auto_review.at_once: {"prs": 1, "mine": 1}`; 1 to 4 each; missing means 1 (an empty
  setting means its default). Each queue starts its next PR whenever it has a free slot; a My PR never waits for a
  teammate's PR, nor the other way round. This replaces the "others first" order of the item "Your own PRs never
  hold up the others' reviews" (each queue has its own slots now); within a queue the order stays (Review now first,
  then smallest).
- Folders: a pass on pr-watch's own clone (`<state_dir>/checkouts/<repo>`) runs in a worktree of its own, one per
  pass, as private reviews already do (`own_copy()`), so two passes on one repo never share a folder. A repo with
  `repos[].folder` (your own folder) keeps one pass at a time there: pr-watch writes nothing into your repos, so no
  worktree is added to it; its other PRs wait for that folder, other repos go on.
- Everything else per pass stays: the start lock (one start at a time, starts in turn), the switches read again
  just before a start, the size and daily limits (the daily limit counts both queues), time limits, Stop, the
  open-for-questions time, the timer.
- Where to set it: the Review queue panel shows the two queues, each headed
  with its count as a compact dropdown ("PR reviews · 2 at once ▾", "My PRs · 1 at once ▾"; no pills), and
  Settings → Reviews has the same two fields with one line of help: what it gives first ("more reviews done in the
  same time"), then the cost ("each one uses usage at the same time; the Mac runs one Claude session per review").
  A change applies at the next start; running passes are never stopped by a lower number.
- **A warning before a higher number.** The maintainer (2026-10-02): "need a pop-up warning as well, that increasing
  the number may increase session usage, after the number is set and user acknowledged, need a backoff timer that
  won't show this warning again, but only for increasing". Raising either number (the panel's dropdown or Settings'
  Save) first asks, in the page's own dialog: "More reviews at once use more of your Claude usage: up to N sessions
  run at the same time." with OK (the number applies) and Cancel (the old number stays, nothing saved). A lower number,
  or the same, never asks. After an OK the warning stays quiet for raises for a while that grows each time: 1 day
  after the first OK, then 1 week, then 4 weeks (each later OK keeps 4 weeks). Kept in the state folder (not the
  browser), so the app, the browser and the phone agree; the dialog's small line says when it shows again. Tests:
  a raise asks, Cancel keeps the old value, OK saves; within the quiet time a raise saves at once; a lower number
  never asks; the quiet time grows 1 d → 1 w → 4 w (injectable clock).
- The card's place counts in its own queue ("Queued · 2nd · 2 at once, both busy").
- Tour: the panel's stop says the counts can be changed there. README: the part on background reviews.
- DECISIONS.md: "Each review queue (PR reviews, My PRs) has its own number of sessions at once, 1 to 4, default 1",
  with the maintainer's words; the "one at a time" wording elsewhere goes.
- Tests: with prs=2, two queued PRs on one repo start both, each in its own worktree; with repos[].folder set, the
  second waits for the folder while another repo's PR starts; mine=1 and prs=1: a private review and a teammate's
  PR run side by side; lowering 2 → 1 stops nothing and starts none until one ends; the daily limit counts both;
  settings rules (1 to 4, empty = 1); the panel's dropdowns save and show at once.
