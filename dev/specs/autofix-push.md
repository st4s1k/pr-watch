# Auto-fix pushes once everything is settled; what waits for you shows plainly

The maintainer, 2026-10-07: "how about we change one rule, I don't want to always manually approve changes with
autofix", "lgtm" to the plan below, then "but I need to see it evidently in UI that something is waiting for my
call". It replaces the rule "no no push, just staged" (DECISIONS, Auto-fix) for a PR whose switch below is on. Built
right after "A review and your session settle each finding together" (its end state is this item's start).

## Push by itself

- When every open finding of a PR is settled (fixed and checked by the review on the staged change, or agreed not a
  problem), your session commits exactly the agreed changes in one commit (message: the ticket key when the branch
  has one, then "Review fixes: f1, f3", each finding's few words in the body) and pushes it.
- Only when: the tests your session ran for them pass; the working tree's staged and unstaged changes are only
  those fixes (anything else: no push, the card says what is in the way); the branch on GitHub has not moved since
  the review read it (moved: Auto-rebase's rules, else wait). Never a force push. One push per round: approvals are
  dismissed once, not per finding.
- The card: "pushed 4a1b2c3 · fixed “Rename the amount field” and 1 handed change ›" under the findings; the next private review reads that head as usual.
- A switch beside Auto-fix, "push by itself" (on by default), per PR as Auto-fix is; off: as before, staged and
  "ready to push" for you.

## What waits for you, plainly

Anything that needs your decision ("your call" after 3 rounds without agreement, a push held by changes that are not
the fixes, a review that asks a question):
- the card's first line ends with an amber "needs your call" (count when more than one), and the finding itself
  says what is asked, both positions one line each, with the choices as buttons;
- My PRs puts that card first, and the page's header shows "Needs you · 2" that scrolls to the first one;
- the menu-bar icon and the panel show the count; one notification per new call (not repeated, not for the
  ones already shown).

## Stays

Auto-fix off per PR: nothing is sent. The review never posts on GitHub for your own PRs. The push is the one
automatic GitHub write, and only for your own PRs.

## Tests

- All settled, tests passed, tree clean, branch unmoved: one commit with exactly the agreed files, one push, the
  card's "pushed …" line.
- Changes beyond the fixes, or the branch moved: no push; the card says why.
- A "your call" finding: no push; the amber "needs your call" on the card's first line, the card first in My PRs,
  the header count, one notification.
- The switch off: staged and "ready to push", as before.
