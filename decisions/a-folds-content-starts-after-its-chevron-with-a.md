---
name: a-folds-content-starts-after-its-chevron-with-a
date: 2026-10-24
section: how-we-build
state: in force
---

# A fold's content starts after its chevron, with a thin line under the chevron (2026-10-24).

One shared fold
piece: the caret's column, then the title. The content is in the same columns, with a 1 px line down the caret
column's middle to the content's end. A fold inside a fold steps in one column with its own line. The same piece opens
and closes every fold. The chevron and the whole title bar toggle it, links and buttons on the bar do not. My tickets'
story and subtask rows use it too (2026-10-24; subtask rows leave it 2026-10-25 because they never open). Why: the
maintainer, "content should be after chevron, indentation, can be achieved by having a general component" (their
scenario-rs expandable), "I like fold indent B with the line, makes it easy to find with my eyes what belongs to what"
(~/.pr-watch-dev/mockups/fold-indent/fold-indent.png). On My tickets' subtasks: "subtask chevrons don't work, but also chevrons
usually have titlebars as well that close it, like the story itself, it works, do you have a common component for
collapsible element?", "One fold component". Built in ui/foldpiece/ (the bar and body; <details> and open bands by
CSS). A body that is a surface of its own (a check step's open block, a question's card) keeps it and has no line.
Then (2026-10-24) the line sits under the chevron's centre by layout, never by numbers. An opened fold is a 2-column
grid, a column exactly the chevron's width holding the line, then the content (as scenario-rs's expandable). A fold
inside a fold gets a half-width column. Every fold kind alike (the fold piece, <details>, an open band); no title bar
carries its own left padding. Why: the maintainer, "it is not centered under the chevron" (measured 17.5 px off on
four of five folds). The cause was the bars' own 16 px padding against a line painted at the edge + 9 px. The
maintainer also said "look how this resolves the issue of line under chevron" (scenario-rs). The answer was "Queue as
a bug" to ~/.pr-watch-dev/mockups/fold-grid-column/ (0.5 px off on every fold, 18 px more width at the deepest).
Then (2026-10-24) the half-width column is only for a fold whose content is only folds. Every other fold, wherever it
sits, gets the chevron-wide column, so its content starts after its chevron. Why: the maintainer, "why does the
content cross into the chevron + line column?" (an optional checks fold inside Not ready), "only nested chevron
spoilers get half, but if the content is not a spoiler it gets full" (scenario-rs sets nested only on On-Fail Steps
and the sub-steps stepper, both lists of folds), "Queue it".
