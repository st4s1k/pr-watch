# States and words

Read this at step 4 (states) and step 5 (words). Both lists go under the verdict table.

## States to trace

For each control on the main path, write what the user sees and can do in each state.

| State | Set it up as |
|---|---|
| loading | the data is on its way: first load, a refresh, a review still running |
| empty | nothing there yet: no PRs, no findings, no session |
| typical | a normal day's real data (the card's live data, events.log) |
| extreme | very long text (a 120-character title, a long repo or branch name) and far more rows (a hundred PRs, thirty findings) |
| error | GitHub or Jira down, a failed check, the session gone. A failure shown as an empty result is a bug |
| stale | the data is older than the screen says: a push since the review, a ticket moved since the last read |
| disabled | the control cannot act now. Does the screen say why? |

A state you did not check is written "not checked". Never a guessed pass. Empty and error are the ones most often
missing.

```
| Control | loading | empty | typical | extreme | error | stale | disabled |
|---|---|---|---|---|---|---|---|
| Review row | "Reviewing · step 3 of 6", no count yet | not checked | "AC 8 of 10 met" | 30 findings: folds, all shown | not checked | reviewed at a1b2c3d, head moved: says so? | n/a |
```

PR Watch example: the Review row while a review still runs. What does the row say? Can it be opened? Does it show
the last round's findings, and if so, does the count look final when it is not?

**The odd-data walk.** Walk the main task once more with odd data:
- empty first visit: no PRs, no tickets, no session. Does the page say what to do first?
- a hundred PRs: do the bands scroll or fold, and can the user still find the one card they came for?
  Show every row (no "and N more").
- very long names: title, repo, branch, person. Does the text wrap, cut with the full text on hover, or push a
  control off the card?

Source: https://github.com/EnchStyle/ui-ux-audit-skill/blob/main/ui-ux-audit/references/user-simulation.md
(read 2026-10-22; we added "stale").

## Words that promise too much

List every sentence on screen along the path: state sentences, labels, buttons, tooltips, empty texts, tour stops.
For each, find the code that makes it true. When the code does not do what the words say, it is a bug, always in
scope, even when the check was about something else.

Write each one as: the words · what the code does · fix the words or the code.

PR Watch example: a card's state sentence names a person or a step the code does not mean. "Waits for you"
when the code only knows the last review asked for changes. A "Push" step shown when the session cannot push yet.

## Would I know to click this?

Before each click on the path, ask: "How would I know to click this without reading the code?" Answer as the
first-look colleague (walkthrough.md). "You couldn't" is a finding: write the step, the control and what was
needed (a word only insiders know, a hover, a shortcut). Then go on as if you knew, so the rest of the path is still
checked.

Source: https://github.com/dmsakamoto/ux-audit-skill/blob/main/SKILL.md (steps 2 and 4, read 2026-10-22).
