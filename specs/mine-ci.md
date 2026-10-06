# Your PR's card says when its checks fail

The maintainer, 2026-10-06, on trading #190's My PRs card (green "Nothing found" while its required `test` check
was red: a compile error from the 1.7.0-SNAPSHOT pin): "ci failed, nothing here". Confirmed: "yes" (2026-10-06) to:

- You'll see: your PR's card gets a red line, "test failed · required · 19:42", linking to the run. The card's edge
  goes red while a required check fails; a failing check that isn't required gets an amber line instead.
- What happens by itself: each check reads your PRs' checks the same way it reads other people's. When the check
  goes green again, the line disappears.
- Stays: the review's result ("Nothing found") stays as it is, and nothing is posted on GitHub. Investigating the
  failure stays in the queued item "A failing test check gets a short pass that investigates and suggests a fix",
  which writes "under the red check's pill" on your card: this item makes that line.

## Today

bin/cardread.py reads `ci` (ci_of(checks_of(...)): failing checks with name, required, url, at; state red, running,
amber, green, none) only for others' PRs (`others`); your PRs (`mine`) get only `staleMain` from the list's
statusCheckRollup. dashboard/server.py turn_of/reason_of use `ci` for others' cards ("author must …").

## Spec

- cardread: `mine` PRs get `ci` too, read the same way and in the same pool (one GraphQL per PR per check; only when
  the PR's head or updatedAt moved, else the last check's `ci` is kept, as compares are).
- My PRs card: under the first line, while `ci.state` is red: one red line per failing required check, "<name>
  failed · required · HH:MM" (the check's completedAt, local), the name a link to its Details URL; a failing check
  GitHub does not require: the same line in amber without "required"; running checks: nothing new (the card says
  nothing while they run). The card's edge and state colour: red while a required check fails, above "Nothing found"
  green (the review's words stay); amber for only non-required failures. A check that turns green leaves the card at
  the next check. The Stale main check stays on its own line as today (cardread leaves it out of `ci`).
- The panel's My PRs row follows: its dot red, its words "test failed" when nothing more urgent shows there.
- The phone page shows the same line.
- DECISIONS: "Your PR's card says when its checks fail", with the maintainer's words. The tour (My PRs stop) and docs
  (My PRs) follow, with their pictures.

## Tests

- A PR of yours with a required `test` red: the card shows "test failed · required · <time>" linked to the run, edge
  red, "Nothing found" kept.
- Only a non-required check red: amber line, amber edge.
- Green again at the next check: no line, edge back to the review's colour.
- Stale main red stays its own line and is not doubled in the check lines.
- An unchanged PR (same head and updatedAt) is not read again; its `ci` is kept.
