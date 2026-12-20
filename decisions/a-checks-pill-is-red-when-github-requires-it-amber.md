---
name: a-checks-pill-is-red-when-github-requires-it-amber
date: 2026-10-23
section: product
state: in force
---

# A check's pill is red when GitHub requires it, amber when not; only a red one makes Author must fix.

One pill per
failing check, named as on GitHub, its click its Details; required first, past 3 "+N more". The review reads the
required ones only, and names the check, never "CI red". Why: the maintainer asked to ignore non-blocking checks like the PR size labeler. They wanted non-required failures shown in another color instead of red, since one PR sat under Author must fix with only the labeler failing. Then (2026-10-23): the "+N more" pill is a fold, never a cut. A click opens every failing check on the row, a second click folds it back (the rule "Every row of a list is shown, never 'and N more'", fold or scroll). On `~/.pr-watch-dev/mockups/failing-checks/all-checks.png`, the maintainer asked for clicking "+2 more" to expand and show all failing checks.
