# Auto-fix also sends a conflict's suggested resolution to the session on the branch

The maintainer (2026-10-06), on billing #62 (Conflicts, Auto-rebase and Enable Auto-fix on, "Not rebased:
conflicts with main", a "Suggested resolution · the choice is yours" under it): "why isn't this doing anything". Told
that Auto-rebase never guesses and Auto-fix only sends review findings, and shown:

- What you'll see: the Auto-fix switch also on a card with conflicts.
- What happens by itself: on, it sends the suggested resolution to the session on that branch; the session rebases
  in your checkout, runs the tests and stops.
- What stays: no push; Auto-rebase still never guesses.

the maintainer: "yes go, and queue the auto-fix for conflicts".

## What changes

DECISIONS "Auto-fix is per PR ..." and "A conflict with main gets a short pass that suggests the resolution ..." are
both kept; this widens the first.

1. **The switch.** A My PRs card shows its own Auto-fix switch (while Enable Auto-fix is on) when it has open findings,
   as today, **or a suggested resolution of a conflict with main** (bin/conflicts.py's text on the card), or when its
   own Auto-fix is on. Same switch, same `<state_dir>/autofix.json`, same settings.log line per flip. Its **?** words
   (the item "A question circle next to each switch", dashboard's one list of switch words) gain one line: "and a
   conflict with main: its suggested resolution".
2. **What it sends.** A PR's Auto-fix on, with a suggested resolution on its card: that resolution goes to the session
   on the PR's branch, in its channel, the same way findings go (opened when none is; while a review of that PR runs,
   only the switch moves; it goes when that ends). At once when the switch turns on, then by itself each time a new
   suggestion comes (the suggestion is once per (PR head, set of conflicting files) already: one message per
   suggestion, never twice). Findings and a resolution waiting together: the resolution first, in its own message.
3. **What the message asks of the session.** In your checkout of that branch: stop and say why, changing nothing,
   when the checkout has uncommitted changes, is on another branch, or its branch is not at the PR's head (local
   commits not pushed, or behind). Else fetch, rebase the branch onto origin/main, resolve each conflicting file with
   the suggestion as the guide (the author's intent on each side, as the suggestion states them), run the repo's tests,
   and stop: **no push, no force-push**. Then say in the channel: rebased onto <main's short sha>, per file what it
   kept, the tests' result, and "push when you are happy (git push --force-with-lease)". A rebase it cannot finish:
   `git rebase --abort`, the branch as it was, and why.
4. **On the card.** Under the switch, as for findings: "sent to <session> at 12:41 (conflict: 2 files)". The red
   "Conflicts with main ... / Not rebased" lines and Copy as prompt / Rebase now stay as they are.
5. **Off** (the default, and Enable Auto-fix off): nothing is sent by itself, as today; Copy as prompt is the way.
6. **Unchanged:** Auto-rebase never guesses and skips a conflict as today; nothing goes to GitHub; others' PRs get no
   switch (Auto-fix is My PRs only). Not in the menu-bar panel, not on the phone.

## Tour and docs

- TOUR (dashboard/index.html, the My PRs card's text): the Auto-fix switch also sends a conflict's suggested
  resolution; the session rebases in your checkout and does not push.
- DECISIONS "Auto-fix is per PR ...": add the conflict case and the maintainer's words above.
- CHANGELOG: **Added**.

## Tests (written, not run: the tests job runs them)

- A card with a suggested resolution and no findings shows the switch while Enable Auto-fix is on; none while it is off.
- On: one channel message to the branch's session carrying the suggestion's text and "no push"; the card says
  "sent to ... (conflict: N files)".
- The same suggestion is not sent twice across checks; a new one (new head or file set) is sent once.
- A review running on the PR holds the message until it ends.
- Off: nothing sent, the suggestion still on the card.
