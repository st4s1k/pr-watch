---
name: each-pr-band-folds-at-its-heading-and-a-long-one
date: 2026-10-03
section: product
state: in force
---

# Each PR band folds at its heading, and a long one shows one line per PR, by itself; no density switch.

The heading
is one button. It has a blue caret, the name and count, and Fold on the right. Folded, it shows the count, "· nothing
needs you" where that is true (Author's turn, Quiet, an empty Your turn), and Show <n>. It is not true in Reviewing
now, where a review may wait for your answer. Quiet and Not reviewed start folded. Each band stays as you left it,
also after a reload (kept in the browser, as the tab). Your turn and Ready keep two lines per PR. Reviewing now,
Author's turn, Quiet and Not reviewed show one line (title, repo and number, the state, the time) past 4 PRs. They
also show one line when the PR column is under 600 px. That is a phone, a window under about 650 px, or under about
1050 px with the side column. The wide line needs 444 px before its title, and a narrow column's line drops the repo
and number. Back to wide only at 616 px, so a scroll bar that comes and goes does not flip it. The line is the card's
own row cut to one line (`prRow.line`), so no state's words are written twice. A click on a line opens its card in
place, a click on that card's row makes it a line again. The card a link or Next names opens with its band once. A
Fold after it holds, and a band opened so is folded again after a reload. The page grows about 11 KB (ui/bandfold/,
the line): dashboard_bytes raised.
Why: the layouts investigation (2026-10-03), "Unanimous" 3; the maintainer (2026-10-08) picked it, then "yes" to
the mockup's panel 3 (layouts-picked).
Then (2026-10-12) the caret before the band's name is the one caret of every fold, grey (`ui/caret/`). A line has
that caret before its title; a click anywhere on it opens its card, but on its one link, the PR's number, "#97 ↗".
A click anywhere on an opened card's row, its title too, makes it a line again, and Escape folds the card opened
last (`ui/foldlast/`).
Then (2026-10-24) the bands where you wait (Reviewing now, Author's turn, Queued, Quiet, Not reviewed) show a line
per PR at any length. That is not only past 4 PRs. Nothing there needs you (every review session runs in dontAsk, so a
running review never waits for an answer). Each PR's row is GitHub's. The state mark, the title, the checks mark.
Under it one muted line, repo #number · by author · age · the state words without the band's own name. At the right
only the … menu. An always-open card (Your turn, Ready) has no line between its head and its review line.
Why: the maintainer, on Author's turn with 3 PRs: "it's unclear what the separator separates", "there's no way to
hide the content", "do I need to think about all of them at once?", "everything is so far right, for example
github, simple, structured"; picked A of ~/.pr-watch-dev/mockups/review-rows-github/. Built as the rule "Others' PRs are
two-line rows like GitHub's" (below): the MANY and NARROW limits are gone.
