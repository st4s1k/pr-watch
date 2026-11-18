# My tickets, calmer: one click opens one card, its subtasks and comments inside

Why: the same colleague's "crowded" as the PR card (specs/card-redesign.md), and on My tickets the maintainer found a
click that opens two things, a label column that eats the width, a Jira part that repeats the key link, and a status
taken from a subtask. Approved 2026-10-22: "yes". Then 2026-10-22: "yes" to everyone's comments, as in the mockup
(round 5).

Pictures:
- Now: `~/.pr-watch-dev/mockups/specs/ticket-redesign-now.png` (v1.230.0, the release's own markup and CSS, 1100 px and 520 px): a story's
  row with its status from a subtask ("Closed in Jira" beside the story's "Pending"), "Not moved: Jira offers no
  move…" under it, the short card's "Its PRs" label column, "Jira comments · 11" and Open in Jira.
- Accepted: `~/.pr-watch-dev/mockups/specs/ticket-redesign-accepted.png` (mockup A5; CSS values in `mockups/ticket-redesign/a5.html`, built
  by `mockups/ticket-redesign/build.py` with `dirs.css`). Wide closed, wide opened, wide with a subtask expanded, the
  same three at 520 px.
- The comments thread: `~/.pr-watch-dev/mockups/specs/ticket-redesign-comments.png` (round A4; `mockups/ticket-redesign/a4.html`). At rest,
  hover, the story's thread opened, a subtask's thread opened. A5's one surface wins over A4's inner boxes.
- Where the words below and the pictures differ, the words win:
  - the picture's "Reviewers: PR #118 waits for an approval" is "Nothing for you now: PR #118 waits for an
    approval": the owner line has two forms only (round 1);
  - the picture's "Not yours" on a subtask line stands for whose it is, as today ("Ana's").

Scope: My tickets only (its rows, its card, `bin/tickets/card.py`'s words). My PRs' cards are the PR card item's
("A My PRs card is calmer…"); card.py's owner words reach My PRs' story groups too (below).

## What was settled, round by round (all the maintainer's words, 2026-10-22)

1. The row: the key link (opens Jira), the title, then two quiet lines. The owner line first: "You: …" in amber when
   it is yours, "Nothing for you now: …" otherwise ("Its move." goes). Then, muted, "<story's own status> in Jira ·
   priority". The status is always the story's own, never a subtask's.
2. One click opens one thing: the story's card ("it's confusing that my tickets title opens a panel and list of
   subtasks"). The subtasks are one part inside the card, "Subtasks · N": one line each with key, short title,
   status, who acts, and "· N comments" when N > 0. Each opens a short detail in place ("PR #107 on My PRs ›", its
   own comments spoiler). No second list outside the card.
3. No label column ("this column eats up a lot of horizontal space"): each part's name is a small muted heading over
   full-width content.
4. No Jira part: the key link already opens Jira ("do we need this whole section?"). No "Open in Jira" and no "Pick
   another status" anywhere ("why does it put it on me to figure out how statuses work"). After the path-walk fix
   (Bugs: "A Jira move walks the shortest path…"), PR Watch moves through Jira's path itself. When Jira truly has no
   path, the row's own owner line says "You: Jira has no way from Pending to Ready to Test."
5. Comments are a spoiler ("should be a spoiler, nice one, like a button on hover with an arrow ›, and when you click
   it shows the comments nicely drawn and formatted"): one row "› Comments · N", quiet at rest, a soft rounded button
   surface on hover, the arrow turning. Opened: a thread with the author's name and initial, the time ("2 h ago",
   the full date on hover, linking to that comment in Jira), the body drawn from Jira's format, newest last, a long
   comment folded after about 8 lines with "Show all". The story's spoiler holds only its own comments; each subtask
   has its own ("subtasks can also have comments potentially"). Everyone's comments, as in the mockup, not only your
   account's: the maintainer, 2026-10-22, "yes" (it replaces the 2026-10-19 rule).
6. One rounded surface ("I hate this connection between title and content: the content is rounded, the title is a
   rectangle"): an opened ticket's title row is the top of one rounded surface, the parts inside it, the same
   radius, one background, no inner box, no inset. An expanded subtask is one small rounded surface: its line plus
   its detail. Closed rows are flat lines.
7. Flow: the Fully automatic switch with its ? help, as one line, no paragraph.
8. Chevrons stay in place when a fold opens (the bug "A fold's chevron stays where it is when the fold opens." is
   queued; this keeps it for every fold it adds).
9. Contrast: every text passes 4.5:1 in every theme, the muted grey too.

## The row

Closed, top to bottom (`ui/mytickets/`):
- The caret, the key "ABC-12 ↗" (the one link to Jira), the title. At the right, where it has one: Start, Resume,
  the Ask-me move's Move and Not now, the ⋯ menu on the Mac, as today.
- The owner line, one line, its dot in the tone (amber yours, blue while PR Watch works, hollow otherwise):
  "You: …" amber, or "Nothing for you now: …" muted with the label in the tone's colour.
- The status line, muted: "Pending in Jira · ↑ High". The status is the row's own ticket's, never a subtask's (the
  path-walk bug's part 3 does this if it fit; else this item, `own.py` ~177 with `delivery.facts()`). Points, where
  the team's Jira has the field: "Pending in Jira · 3 pts · ↑ High" (Claude's choice: the points column goes with
  the row's columns). The priority keeps its arrow and colour.
- Wide, the status line may sit on the owner line's right, as the picture; narrow (under 560 px), it wraps under.

Every row opens its card: a click anywhere but the key (Enter or Space too). No subtask rows under a story in the
list any more: the story row stands for them; its card holds them. A story someone else has, holding your subtasks,
stays a grey row with whose it is, and opens its card the same. A Done row opens its card too (no Start, no ⋯).
"A ticket is needed" stays under its story's row.

The owner line's words come from one table, `card.SAY` by `situation.py`'s name (today the row reads `own.WORDS`
and the card `card.SAY`: two tables for one state). `own.py` keeps each row's kind, tone, button, link and hover.

| situation | owner line |
|---|---|
| starting | Nothing for you now: PR Watch starts its session in api. |
| failed | You: it could not start (<why>). Start tries again. |
| ended | You: its session ended (<why>). Resume goes on from its plan. |
| ended, by Stop | You: you stopped it. Resume goes on from its plan. |
| left | You: it stopped before the push (<why>). Its branch, worktree and plan stay. |
| dialog | You: pick an answer in its window. |
| asks | You: answer its question before it plans the build. / You: answer its 2 questions. |
| answer held | You: approve your answer in its session. |
| build held | You: approve Build it in its session. |
| prompt | You: approve what waits in its session. |
| plan ready | You: its plan is ready, 4 criteria. Build it starts the build. |
| plan ready, Build on | Nothing for you now: its plan is ready, 4 criteria; PR Watch builds it. |
| answered | Nothing for you now: it has your answer and goes on. |
| planning | Nothing for you now: it reads the ticket and writes the plan. |
| building | Nothing for you now: it builds the change, 1 of 3 criteria. |
| pr | You: <the first thing that waits for you on its PRs>, else Nothing for you now: <what happens on them> ("PR Watch fixes 1 finding on PR #120 while its checks run", "PR #118 waits for an approval") |
| finishing | Nothing for you now: PR #199 merged; its session finishes the delivery in Jira. |
| done | Nothing for you now: the delivery is done. |
| Ask me move | You: its last subtask merged. Move it to Ready to Test? (Move, Not now) |
| no path in Jira | You: Jira has no way from Pending to Ready to Test. (hover: what Jira offers from Pending) |
| no PR Watch session | today's words: "PR #194 · on My PRs", "Your session is on it", "You claimed it", "Branch ABC-12-void on origin"; nothing: "No session on it" |

The build writes each line to writing-std and keeps the two labels. A line runs to one line; the rest goes in its
hover. "Moved to Pending" under a row goes: the status line shows where it is.

`ITS_MOVE` ("Its move.") goes from `bin/tickets/card.py`, its README ("The card": "It runs the repo's tests. Its
move."), `bin/tickets/tests/test_card.py`, `tests/test_pages.py` (~1207-1218), the gallery samples in
`ui/ticketcard/` (~108, ~115) and `ui/ticketgroups/` (~100). My PRs' story groups say the same owner line, as they
read `card.sentence()`.

## The card

Opened, one rounded surface whose top is the title row (no gap, no inner box, no inset; the A5 radius and
background, `mockups/ticket-redesign/a5.html` `.acard.a5`). Its parts, each a small muted heading over full-width
content, split by space (`ui/ticketcard/`'s `named()` loses the label column):

1. **Subtasks · 7** (a story with subtasks). A head line: "6 closed, 1 not yours · 5 PRs merged · On My PRs ›" (the
   link: `#my-prs/ticket/<KEY>`, while My PRs has its group). Then one line per subtask: caret, key ↗, short title
   (one line, ellipsis, whole on hover), status (dot and kind colour, as today's status column), who acts ("PR #107
   merged", "Its session plans it", "You: answer its question", "Ana's", "Nothing left"), "· 2 comments" when it has
   any. A click opens its detail in place, the line and the detail one small rounded surface: one sentence of where
   it is ("Its session finished it: PR #107 merged and the subtask closed in Jira. Nothing waits on it."), "PR #107 on
   My PRs ›" when it has one, its own Comments spoiler.
2. **Flow** (while PR Watch's session holds it): "Fully automatic" with its switch and a ? whose hover is today's
   `PRS_LINE` ("From the dialog at Start. Off: its PRs wait for you in My PRs."). One line.
3. **Comments · 4**: the spoiler (below), the ticket's own comments only.

A ticket with no subtasks and a session: "On My PRs ›" heads the card; then Flow and Comments. A ticket with nothing
on it: Comments alone. Gone: "Its work goes on in My PRs." (the owner line says it), the "Its PRs" label, the Jira
comments part, Open in Jira. An opened card, an expanded subtask and an opened spoiler stay open across the tab's
redraws while the page stays loaded, as folds do today.

## The comments spoiler and thread

- At rest: "› Comments · 4", quiet text. On hover and focus: a soft rounded surface under it and the arrow turns the
  text's colour (A4's `.spoil.hover`). A button with `aria-expanded`. No comments: "No comments yet." muted, no fold.
- Opened: a thread, newest last, the newest in view. Each comment: the author's initial in a round mark, their
  name, the time ("2 h ago", "6 days ago"; its hover the full date, "Fri 16 Oct 2026, 13:13 · edited Wed 21 Oct"; a
  link to that comment in Jira, a new tab), then the body.
- The body is drawn from Jira's own format (ADF from `/rest/api/3/issue/<key>/comment`): paragraphs, headings,
  bullet and numbered lists, bold, italics, inline code and code blocks, tables, links, @mentions, quotes, panels,
  rules, emoji. Built as nodes, never as HTML text (no `innerHTML`); a node it does not know shows its text. Links
  open in a new tab.
- A comment over about 8 lines folds there with "Show all"; pressed, it shows whole.
- Which comments: everyone's, as in the mockup (the maintainer, 2026-10-22: "yes"; it replaces the 2026-10-19 rule
  of your account's only). `jiracomments.py` drops its own-account filter (the `accountId == me` match, ~line 92);
  the author line names each one.
- Read when the card opens, one call per key as today, so each subtask line's "· N comments" shows once the read is
  in; read only, nothing kept. A failed read: "Can't read Jira comments: <why>" in the spoiler's place.

## Built in 3 parts, one per build

### Part 1: the row and the one card
- The row's lines (caret, key, title; the owner line; the status line), the story's own status, every row opens its
  card, no subtask rows outside the card.
- `card.SAY` the one table of the owner line; `ITS_MOVE` gone everywhere (above); the table's words checked for each
  situation name.
- The card as one rounded surface; part names as headings, no label column; Subtasks with its lines and the
  expanded detail; Flow as one line. The Jira comments part stays where it is until part 2.
- Chevrons: the row's, the card's and a subtask line's keep their x and y open and closed.
- Tour (`ui/tourchapters/`, each stop at most 4 words of title and 15 of line, writing-std): "My tickets." keeps its
  words; new "A ticket." on a row: "Click it to open its card. The key opens Jira."; new "Who acts." on the owner
  line: "You, in amber, when it waits for you. Else nothing for you now."; new "Subtasks." on the part: "Each
  subtask, its status and who acts. Click one for more."
- Docs: `docs/using/README.md`'s My tickets part (~23-56: subtasks under the row, the caret, the short card, "Its
  PRs"), `bin/tickets/README.md` ("The card", "The row and the card read one name…": one table now),
  `docs/using/tour/README.md` (the stops).

### Part 2: the comments spoiler and thread
- The spoiler and thread above, for the story and each subtask (`ui/jiracomments/` becomes the spoiler;
  `bin/tickets/jiracomments.py` keeps each comment's body as Jira's format, its author and its link, grouped by key,
  oldest first, everyone's: no own-account filter).
- The counts on the subtask lines.
- Tour: "Jira comments." (`#prs .tkcard .jcpart`) becomes "Comments." on the spoiler: "Jira's comments as a thread.
  Each subtask has its own."
- Docs: `docs/using/README.md` (~49-53: the part becomes the spoiler, a thread, newest last, Show all).

### Part 3: no Jira part, the no-path line, contrast, pictures
- No Open in Jira and no Jira part on My tickets' card. The no-path case is the row's owner line (above), the
  statuses Jira offers in its hover; `move.py`'s "Not moved: …" words become it.
- Builds after part 1 of the path-walk bug ("A Jira move walks the shortest path to its status…") is on main. Not
  there when this part comes up: end WAITING · waits for that part (the runner parks the item).
- Contrast: every text of the tab passes 4.5:1 in every theme, the muted grey and the status line included (the
  gallery's contrast check, each new state in the gallery).
- Picture: a new `docs/using/my-tickets.png`, made by `docs/development/make-screenshots.sh` from the gallery (a story
  opened with a subtask expanded), never by hand; `docs/using/README.md` shows it. Claude's choice: My tickets has no
  picture today.
- Docs: `docs/configuration/tickets/README.md` (~73: "the row says why, such as Not moved: …" becomes the owner
  line), `docs/using/README.md` (~54: the card's buttons, no Open in Jira).

## Tests first, each seen failing

- Part 1 (`bin/tickets/tests/test_card.py`, `tests/test_mytickets.py`, `tests/test_ticketrows.py`,
  `tests/test_carets.py`, headless $CHROME):
  - `card.sentence()` never returns "Its move."; for each `situation.NAMES` it gives "You: …" or "Nothing for you
    now: …" and fits one line; "done" says "Nothing for you now: the delivery is done.";
  - a story whose subtask is Closed and whose own status is Pending shows "Pending in Jira" on its row;
  - a click on a story's title opens its card and nothing else; the list draws no subtask rows; the card draws
    "Subtasks · N" with one line per subtask (`test_ticketrows`'s "a click on a story's title folds and shows its
    subtasks" is rewritten to this);
  - the opened card has no label column: each part's heading sits above its content, both at the same left edge;
  - the title row and the card share one surface: the same background, one radius, no inner box;
  - a subtask's click opens its detail inside one small surface; the row's, the card's and the subtask's chevrons
    keep x and y (±0.5 px) open and closed.
- Part 2 (`bin/tickets/tests/test_jiracomments.py`, `tests/test_mytickets.py`):
  - a comment in Jira's format with a list, a table, a code block, a link and a mention draws each as its element, and
    a `<script>` in a text node shows as text;
  - the thread is newest last; a comment over 8 lines shows "Show all" and opens whole;
  - the story's spoiler holds only the story's comments; a subtask with 2 shows "· 2 comments" and its own spoiler;
  - a comment by another account shows beside yours, under its author's name (`test_jiracomments.py`'s
    own-account-only test rewritten);
  - the time's hover is the full date and its link the comment's Jira link.
- Part 3:
  - no "Open in Jira" text on My tickets' card;
  - a move Jira has no path for says "You: Jira has no way from Pending to Ready to Test." on the row, amber;
  - the gallery's contrast check finds no text under 4.5:1 in any theme on the row, the card, the subtask lines and
    the thread.

## DECISIONS (the build writes them, each in the part that ships it)

New entry (part 1, completed by parts 2 and 3):

- **My tickets: one click opens one card, the story's, with its subtasks and comments inside (2026-10-22).** A row is
  the key link, the title, then two quiet lines: "You: …" amber when it is yours, else "Nothing for you now: …"; then
  muted "<its own status> in Jira · priority", the story's own status, never a subtask's. A click opens its card,
  one rounded surface whose top is the row, the parts inside under small headings, no label column: Subtasks · N
  (one line each, a click opens its detail on one small surface), Flow (Fully automatic, one line), Comments · N (a
  spoiler: a thread drawn from Jira's format, newest last). No Jira part and no Open in Jira: the key opens Jira;
  PR Watch walks Jira's path itself and says on the row only when Jira has none. Every text passes 4.5:1 in every
  theme. Why: the maintainer, 2026-10-22: "it's confusing that my tickets title opens a panel and list of subtasks",
  "this column eats up a lot of horizontal space", "do we need this whole section?", "why does it put it on me to
  figure out how statuses work", "should be a spoiler, nice one, like a button on hover with an arrow ›, and when you
  click it shows the comments nicely drawn and formatted", "subtasks can also have comments potentially", "I hate
  this connection between title and content: the content is rounded, the title is a rectangle", then "yes"
  (~/.pr-watch-dev/mockups/specs/ticket-redesign-accepted.png).

Changed:
- "A ticket has a card, with or without a PR Watch session…" (was "A ticket PR Watch's session holds has a card"): its comments line is already changed (the dev session,
  2026-10-22: everyone's comments, not only your account's). Add "Then (2026-10-22) a click on any row opens its card; a
  story's subtasks are inside it, never under the row; the card says no state sentence (the row's owner line does),
  has no Jira comments part (a Comments spoiler) and no Open in Jira (the entry above)."
- "My tickets: your Jira tickets, one line each…" (its Then of 2026-10-12, "a story's subtasks sit under its row,
  titles indented, folded by the caret before its title"): add "Then (2026-10-22) the subtasks sit in the story's
  card, not under its row; every row has the caret first and opens its card (the entry above)."
- "My tickets colours a status by Jira's kind of status…": add "Then (2026-10-22) a row's status is muted in its
  second line, '<status> in Jira'; the dot and the kind's colour stay on the subtask lines; the priority keeps its
  arrow and colour."
- "My PRs: a colour and a word per state…" (its named parts "in a muted left column"): add "Then (2026-10-22) on My
  tickets' card no label column: each part's name is a small muted heading over full-width content."
- "My PRs groups PRs by ticket…" (part 4: "its short card keeps Fully automatic, the Jira comments and Open in Jira"):
  add "Then (2026-10-22) My tickets' card: Subtasks, Flow, Comments; no Open in Jira (the entry above)."
- "Jira moves map each point of a ticket's work to a status…" ("the row says why"): add "Then (2026-10-22) a move
  Jira has no path for is the row's owner line, 'You: Jira has no way from Pending to Ready to Test.'" (part 3).

Memory, for the dev session (not the build): `dev/memory/card-structure.md` gets "My tickets card (2026-10-22): the
row's owner line first, one click one card, part names as headings, one rounded surface; specs/ticket-redesign.md."

## Fits with what is queued

- "A My PRs card is calmer…" (inbox 08-card-redesign, the PR card): the same rules (calm cards), another tab and
  other files (`ui/groupcard/`, `ui/mine*` there; `ui/mytickets/`, `ui/ticketcard/`, `ui/jiracomments/` here), no
  order between them. Shared: `card.py`'s owner words show in My PRs' story groups (a one-PR ticket's group sentence
  goes in that item's part 1). That item has no Open in Jira in its ⋯ menu either (settled there, 2026-10-22: the
  title row's key link opens Jira), so neither build moves it.
  Both add to "My PRs: a colour and a word per state…" and "My PRs groups PRs by ticket…": the second keeps both.
- Bug "A Jira move walks the shortest path…" (Bugs 1): this relies on it. Its part 3 (the story's own status) is
  this item's part 1 if it did not fit there. Its "Not moved: no way from Pending to Ready to Test; Jira offers …"
  becomes this item's owner line in part 3, the offered statuses in the hover. Part 3 waits for its part 1.
- Bug "A story's card on My PRs says one consistent thing…" (inbox/bugs, being written): the same `card.py` table.
  Its rules stay: the "pr" line takes the PR rows' owners, "done" never says "Its move.", no "PR Watch works" when
  nothing runs. Its "Yours: <the first thing>" reads "You: <the first thing>" and its "Nothing left to do." reads
  "Nothing for you now: the delivery is done.": this item's words are the later round. Whichever builds second keeps
  both.
- Bug "A fold's chevron stays where it is when the fold opens." (inbox/bugs): it already checks My tickets' rows and
  the ticket card; this keeps it for the card surface, the subtask lines and the spoilers.
- "My tickets has 'Questions for others'…" (Queue): its row words "Waits for a decision · <who>" become an owner
  line, "Nothing for you now: <who> decides …" or "You: …"; whichever builds second.
- "The light themes get values of their own…" (Queue): both raise contrast; whichever builds second keeps both.
- Bug "unittest.loader._FailedTest.test_jiracomments fails…" (Bugs): part 2 runs that module; if it still fails on
  the missing `startfixtures` import, part 2 fixes the import first.
- "Docs sweep: …" (Queue): its My tickets tour lines are made moot by parts 1 and 2.
