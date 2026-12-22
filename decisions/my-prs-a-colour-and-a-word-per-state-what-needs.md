---
name: my-prs-a-colour-and-a-word-per-state-what-needs
date: 2026-10-08
section: product
state: in force
---

# My PRs: a colour and a word per state, an edge where it needs you or fails, what needs you first, every card folds.

Amber findings, red behind main
or conflicts, blue reviewing, grey queued, base moved or not reviewed, green clean. These show in the mark and the
words of the card's row (look A, no coloured edge). The ones that need you come first and open; the rest are one
row. A click on the row opens or folds a card until the next press; a `#my-prs/<repo>/<n>` link always opens it.
Under the row's words, what it waits for and on whom ("waits for API-12", "waits for an approval").
A muted › before each title, right on a closed row, down on an opened one. Opened, as `mockups/cardparts` (C2 + ›,
`~/.pr-watch-dev/mockups/specs/mycard-parts-accepted.png`), it is the card on its own darker flat surface. The surface is 78 % panel, 22 %
black, with a faint edge, 10 px in from the band. First comes one muted sentence, what it waits for and on whom, then
its checks ("2 open findings wait for API-12. Checks green.", `ui/minesay/`). That is the only line in the card under
it. Then come its parts, each name in a muted left column on its first line, split by space (`ui/mineparts/`).
Branch shows behind, conflicts, one commit. Open N lists each finding (severity and where, what, its owner, a blue ›
with words). Session shows "API-12 ▾ is on it", the name its menu. Checks shows the check's name as its Details link
(all green, "all 9 checks passed"). Merge shows while it is on. Review shows summary, criteria, then one line (the
steps fold with the review's facts on it, no status line). The buttons come last. Every fold a blue › with words.
Below 560 px each name is a heading above its part. The review's stages show only while it runs, as Reviewing now's
bar.
Why: the maintainer found My PRs too crammed and colour-blended, and asked for collapsible sections. On #90's card (2026-10-08), they noted invisible spoilers and unstructured information, picking `card-structure.png`. On an opened card (2026-10-09), they found it unclear where each part started and chose C2 + ›. The parts' component and its tour stop
grow the page by 8 KB. tests/architecture.json's dashboard_bytes raised to 942440 (the base was already 3 KB over
930888).
Then (2026-10-12) the one caret of every fold (`ui/caret/`) takes the place of the muted › and of the folds' blue ›.
It is 14 px in an 18 px column. The title is plain words. A click anywhere on the row, the title too, opens or
folds the card. The PR's link is its number, "#97 ↗". The Session part's name shows the dropdowns' drawn ⌄, no
▾. Why: on 2026-10-12, the maintainer approved column A of mockups/carets.
Then (2026-10-12, part 1 of 5 of ~/.pr-watch-dev/mockups/specs/mycard-owners-accepted.png) one sentence under the row says whose move it
is (`ui/minemove/`). The owner's name is its menu, and the one action comes after it ("API-12 ⌄ has not answered 4
findings for 49 min. Open terminal"). Under it sits where the PR stands, as Review, Fix, Push, Merge
(`ui/minestrip/`). Both take the place of the muted sentence and the Session part. The Session part's facts (how the
session got the PR, when it was told) sit small under the sentence. This lasts until part 2 moves them into the owner
groups. Stop telling and Tell again stay in the name's menu. A stage that is yours is amber, beside the picture's red
and blue. Merge says "an approval", not "1 approval", because GitHub does not say how many. The two parts, their
gallery states and tour stops grow the page by 16 KB. tests/architecture.json's dashboard_bytes raised to 1022982.
Why: on 2026-10-10, the maintainer asked to improve My PRs cards because they had too much text and little structure, then approved the updated picture.
Then (2026-10-12, part 2) the Open part lists every open item, one row each. These are the review's findings, the
teammates' comments, the failing checks and a conflict with main (`ui/mineitems/`). The rows are grouped by who has
them (`ui/mineowners/`, `ui/mineopen/`): a session by its name, The review, Nobody yet, You. Red groups come first,
then amber with You first, then blue. The session's facts move from under the sentence to the head of its group. Its
name is a menu there only when the sentence holds none, which keeps one menu per card. Until part 3, a row opens to
the whole item as it was. One that waits for your call, or holds Start a new one, starts open. On a phone, where
goes under the title, as part 3 has it, so nothing runs past the card. A conflict leaves Branch for a row of yours.
Checks and Review are one line each. The review's summary, its criteria (no longer a fold of their own) and its steps
sit in one fold. So the tour's "What it did" stop is gone. The picture's Re-run and Solve are not built. Both would
act on GitHub, so they wait for the maintainer. The three parts, their gallery states and the tour's words grow the
page by 28 KB. tests/architecture.json's dashboard_bytes raised to 1050839.
Why: the same picture.
Then (2026-10-12, part 3) an opened row has one shape for a finding and a teammate's comment. It shows what is wrong
in full (a comment's first comment), its owner line, and the newest 3 replies (older behind "2 earlier replies").
Then comes one row. At the left are where in full and Send to my session. Where in full is the file's path and line,
a link to GitHub; its row has the name alone. At the right are the status menu and Copy as prompt, wrapping together
(`findingsUi.side()`, one for both). The fix, or the suggested words, comes last behind its own fold; a finding with
no fix has none. The severity and "new" leave the opened part, because the row says them. A row opens on a click or
on Enter on its caret, a button with aria-expanded. On a phone each stage of the strip says one word, its state
("done", "stuck", "running", "yours", "ahead"). The word "under way" became "running" for a screen reader too. The
picture has no opened row, so it follows the spec's words. A teammate's comment gets no Send to my session, because
the server sends only findings. The page grows by 1 KB. dashboard_bytes raised to 1052162.
Why: the same picture; specs/mycard-owners.md, part 3.
Then (2026-10-12, part 4) a finding's row shows the title the review wrote, asked for in at most 8 words and kept
as written. The accepted picture's own titles have up to 10, so a longer one is not refused. One with none (an
older finding, one added on your local work) shows its problem's first sentence. A comment shows its first line. A
check shows its name and the failing test the check pass names first in backticks in "What failed" ("failingTest").
A long title wraps under itself, never cut with "…"; the mark, name, where and caret stay on its first line. The
gallery's longer problems grow the page by 2 KB. dashboard_bytes raised to 1054643.
Why: specs/mycard-owners.md, part 4; the maintainer found cards had too much text and were hard to read.
Then (2026-10-13, part 5) the opened card reads, top to bottom, its row, whose move (`ui/minemove/`) and where it
stands (`ui/minestrip/`). Then come Waits, Branch, Open, Checks, Merge and Review (`ui/mineparts/`). The muted
sentence and the Session part are gone. The tour's My PRs chapter gets two stops inside Open. They are "Who has
it." on the first owner's group and "Settled." on the settled line. A card with nothing settled skips that stop. The
gallery shows the sentence, the strip and the Open part each in the spec's five states, by the same names. They are
one owner stuck, three owners, a review running, clean and approved, conflicts. The whole card is no gallery
component, because it needs the page's own state. The strip's Review fact is the count alone when a review has no
time, with no stray dot. The page grows by 2 KB. tests/architecture.json's dashboard_bytes raised to 1056915.
Why: specs/mycard-owners.md, part 5.
Then (2026-10-13) the closed row says whose move it is, as the opened card's sentence does (`mineMove.row()`). A
session or the review stuck shows red, "4 findings · stuck 49 min", with the count the sentence names. It has "waits
for API-12" or "waits for the review" under it. A move of yours shows amber, "Your move · 1 failing check" (or "1
item" for your calls, "an approval", the open items). Who is on the rest is under it ("API-7 on 2 items"), else why
("test failed", "pick a session"). A session on it keeps the state's words (amber findings, "waits for API-12"). So
do the states with a word of their own (reviewing, queued, behind, a story's wait). The menu-bar panel keeps the
state's words.
`ui/minesay/` loses the lines that whose move now says. These are your calls and your approval in a session's window.
They are also a session that did not get the findings, said not mine or ended, and none told. The page grows by 2
KB. dashboard_bytes raised to 1059398.
Why: the review of part 5 found #194's row "2 findings" in red, "waits for API-7", under the sentence "Your move:
the check build failed"; the accepted picture shows it amber, "Your move · 1 failing check", "API-7 on 2 items".
Then (2026-10-22, built with "A My PRs card is calmer…", specs/card-redesign.md round 10) the Review part becomes
one row. It has "Review", the criteria count as the dropdown that opens the review, and "What it did ›" at the
right. The count says only met and out of scope ("AC 8 of 10 met · 1 out of scope"), because a partly or missed
criterion is already a row in the Not ready fold. It stays one line. Opened: the summary, then two lines per
criterion, the file's name and line only, the full path on hover. Chat, plan and Settled go in their own closed
fold below, "Chat, plan and settled".
Why: on 2026-10-22, the maintainer chose panel 3 of `mockups/review-row/compare.png` (`specs/review-row-accepted-*.png`); "1 partly" repeated the row above, and each thing appears once.
Then (2026-10-22, built with "A My PRs card is calmer…", specs/card-redesign.md round 11) the page uses a wide
window. `#page` takes the window's width up to `--page-max: 1600px` (was a fixed 1240 px). So cards get up to about
1,100 px, room for the longest one-line row, the title row. Text that wraps (the summary, a criterion, a finding's
details, the plan, the chat) stops at `--measure: 75ch`, about 85 characters. Up to 1240 px nothing changes; every
tab widens, the sheets do not. A Settled row stays one line, "done" or "pushed" on it, at 520 px too. Why: on a wide
window the cards sat in a narrow column with empty space on both sides. Past about 1,100 px width only pushes the
right column away from the words. On 2026-10-22, the maintainer approved the wide window.
Then (2026-10-22, built with "A My PRs card is calmer…", specs/card-redesign.md round 12) the ticket's chat opens
beside the card, never in it. A Chat button sits in the bar, beside Review now. It has a dot for messages you have
not seen (the icon alone on a phone, "Chat" on hover). "Ask ›" on a row you read (a criterion, a finding, a comment,
a row of yours or a session's) opens it. The chat has that row quoted in your draft, the quote removable. In the
opened Review it always shows, muted, blue on hover or focus. (2026-10-24: its own hover or keyboard focus, never the
row's. The maintainer questioned why Ask highlighted on distant hover and chose highlighting only on Ask itself.) From 820 px up the chat takes the side column's place (Review
queue, Repos and Recent hide while it is open). The card keeps its width. Narrower, it is a bottom sheet with the row
you asked about above it. The "Chat, plan and settled" fold is gone. Settled is the opened Review's last fold,
"Settled · N". The plan leaves the PR card ("What it did ›" and the ticket card show it). Why: the maintainer
measured that a Chat button anywhere on the card sits 320 to 1,400 px from the criterion you decide on. Clicking it
leaves what you read. On 2026-10-22, the maintainer asked for a visible chat button not hidden in a spoiler and approved `~/.pr-watch-dev/mockups/specs/side-chat-accepted.png` with Ask always shown faint.
Then (2026-10-22) on My tickets' card there is no label column. Each part's name is a small muted heading over
full-width content.
Then (2026-10-22) the card has no sentence and no named parts. It has the step bar and one fold (the entry "A My PRs
card says Not ready · N left before merge"). The Open part, the whose-move sentence and the Waits, Branch, Sessions
and Merge parts are gone.
Then (2026-10-26) a My PRs card's title gets its own line, two at most, then "…". The state sentence sits on the
next line at the same left edge on every card (see "A PR's number sits in a column", Then 2026-10-26).
Then (2026-11-14) a press on a row opens or folds the card until the next press, not until its word changes. The
kept row holds open or closed only. Was: A click opens or folds a card until its word changes. The band reuses a
status under 10 s old. Why: the folds looked dead, because each press read the whole state again, 1.7 to 2.9 s. And
#207 folded itself when its word went green (topic
my-prs-folds-dead).
Then (2026-12-03) each PR is a card of two lines, variant B of `my-prs-list-variants`. Line 1 is the PR's number and
its title, line 2 is muted: the subtask, the repo, the size and the age. The dot, the number and the state stand on
the card's centre line, and a 14 px gap follows each story. A card that needs you has a 3 px amber edge at its left,
a failing one a red edge; the rest have none. Was: look A, no coloured edge. Why: on 2026-11-24, the maintainer liked
C's table structure most, but chose B with centered links
(`~/.pr-watch-dev/mockups/my-prs-list-variants/b-two-line-cards.png`). The UX sweep, part 2, built it.
Then (2026-12-18, the dev chat added this) a failing check no longer shows the failing test's name. No pass investigates a check on
your own PRs since 2026-10-29: the check session does.
Then (2026-12-22): the card has no words for a stuck review, a session that said not mine, or one that missed the
findings. These words went with the messenger. Red with its minutes is for a stuck session alone. A not mine settles its
item. A message that could not be typed goes again at the next check.
