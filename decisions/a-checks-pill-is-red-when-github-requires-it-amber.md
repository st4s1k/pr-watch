---
name: a-checks-pill-is-red-when-github-requires-it-amber
date: 2026-10-23
section: product
state: in force
---

# A check's pill is red when GitHub requires it, amber when not; only a red one makes Author must fix.

One pill per
failing check, named as on GitHub, its click its Details; required first, past 3 "+N more". The review reads the
required ones only, and names the check, never "CI red". Why: the maintainer: "CI red should ignore PR size labeler,
its non blocking", then "we can display all the checks that fail, even those non required, but with another color, not
red" (a PR sat under Author must fix with only the labeler failing). Then (2026-10-23): "+N more" is a fold, never a
cut. A click opens every failing check on the row, a second click folds it back (the rule "Every row of a list is
shown, never 'and N more'", fold or scroll). The maintainer, on the mockup ~/.pr-watch-dev/mockups/failing-checks/all-checks.png:
"allow clicking those +2 more and expanding to all".
