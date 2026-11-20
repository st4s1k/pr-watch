# My PRs card, calmer: one card per one-PR ticket, the steps under the title, one "Not ready" fold

Why: a colleague who saw the app for the first time said the PR cards feel crowded. The maintainer saw a wide unused
left gutter (the ticket card's 96 px "PRs" column). Approved 2026-10-22: "yes, queue it". Then 2026-10-22: "yes" to
no Open in Jira in the ⋯ menu (round 9). Then 2026-10-22: "wide window: yes" (round 11). Then 2026-10-22: "I want
a beautiful chat button on the PR card not hidden in a spoiler", then "yes" to the side chat (round 12).

Pictures:
- Now: `~/.pr-watch-dev/mockups/specs/card-redesign-now.png` (v1.229.0, live data, 640 px and 1100 px): two titles, two step bars, eight
  points, the session named four times, Open terminal three times, the PR card pushed right by the "PRs" column.
- Accepted: `~/.pr-watch-dev/mockups/specs/card-redesign-accepted.png` (mockup A6; its CSS values: `mockups/card-redesign/a6.html`). Narrow
  520 px opened, 1100 px opened with the diamond's tooltip, 520 px closed, and the same card once ready.
- The Review row (round 10): `~/.pr-watch-dev/mockups/specs/review-row-accepted-1100.png` and `-1100-open.png`, `~/.pr-watch-dev/mockups/specs/review-row-accepted-520.png`
  and `-520-open.png` (panel 3 of `mockups/review-row/compare.png`, drawn on #120's live data by `compare.py`,
  `mock.js`, `mock.css` there). It is the card's lower part from the fold's last rows down.
- The side chat (round 12): `~/.pr-watch-dev/mockups/specs/side-chat-accepted.png` (`mockups/review-row/side-chat.html`, `side.js`,
  `side.css`; the bar's Chat button is version A of `mockups/review-row/chat-button.png`). Panel 1: 1600 px window,
  the chat in the side column's place. Panel 2: 1280 px, the same. Panel 3: 520 px, the bottom sheet. Panel 4: the
  card at rest with Chat in the bar.
- Where the words below and the pictures differ, the words win. They are later rounds:
  - every picture before round 12 that shows the "Chat, plan and settled" fold: it is gone. Chat is a button in the
    bar, Settled sits at the bottom of the opened Review, Plan leaves the PR card (round 12);
  - side-chat-accepted.png hides "Ask ›" at rest (panel 4 says "no Ask › anywhere"): in the opened Review it always
    shows, muted, and turns blue on hover or focus (round 12);
  - the A6 picture's closed card still shows the step bar; it has none;
  - the A6 picture's fold chevron is blue; it is amber, green when ready;
  - the A6 picture's "Review, chat and plan" fold is the Review row and the "Chat, plan and settled" fold (round 10);
  - the Review row pictures' count says "· 1 partly"; it does not (round 10, each thing once);
  - `mockups/review-row/fold-open.png` at 520 px wraps a Settled row's "done" and "pushed" under it; they stay on
    the row's line (round 11).

Scope: My PRs only (its ticket groups and its PR cards). The other bands' cards, My tickets' card and the menu-bar
panel stay as they are. One exception, the page's width (round 11): the page is one for every tab, so a wide window
widens them all.

## What was settled, round by round (all the maintainer's choices)

1. The ticket card's 96 px "PRs" label column goes (`ui/groupcard/` row(), `.tgrow`'s `96px 1fr`). A ticket with
   one PR is one card: one title, no "PRs" column. A story with several subtask PRs stays grouped as today.
2. One step bar: Built, Review, Fix, Push, Merge, right under the title line. Only on the opened card. The closed card
   is the title row plus the one status line below.
3. No state sentence. The status line is a fold heading: "⌄ Not ready · 3 left before merge". "Not ready" is amber,
   the rest muted, the chevron amber to match. This is the one exception to "folds are blue". When nothing is left:
   "Ready to merge · all clear" in green, the chevron green, nothing to open. The maintainer: "Not ready" followed by
   one thing it waits for wrongly suggests it'll be ready after that one thing.
4. Opened, it lists only what isn't green, one row each, with one right column saying who acts:
   - a session's name, which is its existing menu (Switch to / Tell again / Stop telling / Start a new fix session);
   - GitHub; a teammate; You.
   Then one muted line naming the green points: "Review, comments, waits, questions, your call: clear". Then one
   fold, "2 optional checks failed · 7 passed": a check not required that fails is muted, never a problem row.
   The 8-row checklist and the separate "Open · N that block" part are gone. Each thing appears once:
   - no criteria row repeating a finding;
   - the criteria count only on the Review row (round 10), never in the fold;
   - the required check only as its row.
5. A finding row: its severity shape only (a red diamond for critical), no "critical" word. The shape's tooltip
   says it: "Critical: the review found a real fault".
6. A change one session handed another that rides with a finding is part of fixing it. It is not drawn on the card.
   It shows only in the finding's › details, as "Asked by <session>, with this fix: <text>". A handed change that
   belongs to no finding is its own row under the fold, "asked by <session>".
7. Below: the Review row, the "Chat, plan and settled" fold (round 10), then the bar: Auto-fix, Auto-push, Review
   now, ⋯.
8. Added 2026-10-22 (the ticket card round; a delivered story's card on My PRs, approved by the maintainer):
   - One rounded surface, no inner box, no inset; the title row and the parts share it. The step bar has no darker
     rounded box inside the card (today `.mstrip`'s 3 % background and 10 px corners, `ui/minestrip/minestrip.css`
     lines 11-12): it sits on the card's own surface, set apart by spacing only.
   - No label column anywhere on the card. Today's "Chat" and "Plan" rows (a label at the left, the content to its
     right) become small headings over full-width content, or fold rows, as on the ticket card.
   - Links in normal weight, never bold. Open terminal and Stop, wherever the card shows them as links (a ticket
     with no PR keeps its bar), are quiet links: Stop is not pink at rest, red only on hover, and it still
     asks first.
   - Every text on the card passes WCAG 4.5:1 against its surface in every theme, muted grey too. Today "Ask its
     session", "done" under the steps and the Chat and Plan labels are too faint and read as disabled.
   - Every fold's chevron keeps its exact x and y open and closed, turning in place around its own centre (the bug
     "A fold's chevron stays where it is when the fold opens."; if it ships first, this keeps it).
9. Added 2026-10-22: no "Open in Jira" on the card. Not in the ⋯ menu, not on a no-PR ticket's bar: the ticket key
   link already opens Jira (the ticket card's round 4 said the same: none anywhere). Confirmed: the maintainer,
   2026-10-22: "yes".
10. Added 2026-10-22: the "Review, chat and plan" fold becomes two things. The maintainer chose panel 3 of
    `mockups/review-row/compare.png`: "I like it btw, compare.png 3".
    - A Review row: "Review", then the criteria count as the dropdown that opens the review ("AC 8 of 10 met · 1 out
      of scope ⌄"), then "What it did ›" at the right.
    - Under it, its own closed fold "Chat, plan and settled".
    Two choices of Claude's, by calm-cards (each thing once):
    - The count says only what no row above says. It drops "partly" and "missed": each such criterion is already a
      row in the fold (its own, or its finding's). Panel 3's "· 1 partly" repeated the "AC 9 partly met" row.
    - The count is one line. Without "· 1 partly" it fits beside "What it did ›" at 520 px (panel 3 wrapped it).
      Narrower, "What it did ›" moves into the opened review, at the top right of the summary; the count never wraps.
11. Added 2026-10-22: the page uses a wide window. The maintainer: "wide window: yes". Today the page stops at
    1240 px (`ui/shell/shell.css` line 5, `#page`'s max-width), so on a wide window the cards sit in a column of
    about 750 px with empty space on both sides (`mockups/review-row/fold-open.png`: the card is about 620 px in a
    1100 px window). The values, Claude's choice: "The page's width" below.
    Also at 520 px a Settled row keeps "done" or "pushed" on its own line, never wrapped under (fold-open.png, right,
    shows them wrapping).
12. Added 2026-10-22: the ticket's chat opens beside the card, from a Chat button in the bar or from "Ask ›" on the
    row you read. The maintainer: "I want a beautiful chat button on the PR card not hidden in a spoiler", then "yes"
    to `~/.pr-watch-dev/mockups/specs/side-chat-accepted.png` with one change (Ask always shows faint). Why: the maintainer measured that a
    Chat button anywhere on the card sits 320 to 1,400 px from the criterion you decide on, and clicking it leaves
    what you read. Asking from the row itself, with the chat beside it, keeps both in sight. "The side chat" below.
    - The "Chat, plan and settled" fold is gone. Settled moves to the bottom of the opened Review as its own fold,
      "Settled · N": they are the review's findings and changes. Plan leaves the PR card: it is the ticket's, and
      "What it did ›" and the ticket card show it.
    - One Chat button in the bar, beside Review now.

## The page's width (round 11)

- One token, `--page-max: 1600px`, in `ui/tokens.css` beside `--space-*`, the same in every theme. `#page` takes the
  window's width up to it (today's fixed 1240 px goes); past it, the page stays centred as today.
- Why 1600: the side column stays 400 px, so the cards get up to 1600 − 56 (the page's edges) − 28 (the gap) − 400 =
  1116 px. The card's longest one-line row, the title row (key, a 100-character title, "#120 ↗", the word at the
  right), is about 1,000 px at the body size. Up to that, more width puts more on one line; past it, width only
  pushes the right column (owner, verdict, "What it did ›") away from the words.
- Long text stays readable by a second token, `--measure: 75ch` (about 85 characters, under 640 px at the body
  size). Text that wraps onto several lines stops there, on its left edge, whatever the card's width:
  - the review's summary and each criterion's words;
  - a finding's or comment's words and replies in its › details;
  - the plan's lines where they still show (not on the PR card, round 12); the chat's messages (today `ui/chat/`
    stops its thread at 600 px: it takes the token).
  The token sits on these shared parts, so the other bands' cards that draw them read the same.
- One-line rows use the full width: the fold's rows, the Settled rows, the Review row, a criterion's file and test
  line, the bar. Their right column stays at the card's right edge, read down as a column, as in the pictures.
- Below 1240 px nothing changes: a window up to 1240 px draws as today, so the pictures at 1100 and 520 px and the
  docs pictures (shot at 1240 px) stay right. The breakpoints stay: two columns 1.6 : 1 under 1100 px, one column
  under 820 px, the phone's 16 px edges under 620 px (`ui/shell/shell.css`).
- Other tabs: the page is one, so they widen too. My tickets (`.grid.wide`, no side column) gives the width to its
  rows' title column (`ui/mytickets/mytickets.css` `.tkrow`'s `1fr`); its fixed columns keep their sizes. Settings,
  the terminal and the steps panel are sheets with their own max-width: unchanged.
- A Settled row (at the bottom of the opened Review, round 12) is one line at every width: its mark, its words cut with "…"
  (whole on hover and in its › details), then "done" or "pushed" muted and the › at the right, as at 1100 px. A
  settled finding shows its shape, no "critical" word (round 5).

## The card, top to bottom

Closed:
- The title row as today: "[KEY] Title #120 ↗", the word at the right where it has one ("PR Watch works", "Waits for
  you"), and the meta line: "api · API-4950 ↗ · 1,082 lines · pushed fd5cfa1 · 11 min".
- The status line: "Not ready · 3 left before merge", or "Ready to merge · all clear".
- Nothing else: two lines in all, title wraps aside.

Opened:
1. The title row and meta line.
2. The step bar (`ui/minestrip/`, its active step as today): Built, Review, Fix, Push, Merge. On the card's own
   surface, no box of its own.
   - Built is the ticket's whole Read, Plan, Build, Test, PR rail in one step: done once the PR is open.
   - A ticket with no PR yet keeps its rail and rows as today. It has no PR card yet.
3. The fold: "Not ready · N left before merge", opened with the card. Its rows, then the green line, then the
   optional checks' fold.
4. The Review row (round 10; `specs/review-row-accepted-*.png`), on the card's surface, no label column:
   - "Review" in the title colour, then the count in blue, which is the dropdown (⌄ after it, ⌃ when open), then
     "What it did ›" at the right, in blue, opening the steps panel as today (`ui/didpanel/`).
   - The count: "AC N of M met", then "· K out of scope" when there is one. Never "partly" or "missed": the fold
     above has a row for each. With no criteria read, it says "Summary". One line, never wrapped (round 10).
   - Opened, under the row:
     - the review's summary, full width;
     - one entry per criterion in scope, a hairline between: its number, then two lines. First, what it says; then
       the file's name and line only ("RetentionJob.java:117"), blue, and the test's name, muted, cut with "…" at the
       line's end. The full path and the full test name are the tooltip on hover and focus. Its verdict at the
       right: "met" muted, "partly" or "missed" amber;
     - one muted line "Out of scope: 7 …", then the source line ("From PRJ-1950 · Acceptance Criteria (AC)");
     - what the review fixed, when it has one (today's part), under the criteria;
     - last, "Settled · N", a closed blue fold (round 12): today's Settled list, its rows one line each (round 11).
       With nothing settled, no fold.
   - Each criterion's right column holds its verdict and, under it, "Ask ›" (round 12, "The side chat").
   - While a review runs, the row shows its step lines in place of the count, as today; What it did › stays.
5. No "Chat, plan and settled" fold (round 12). The chat opens beside the card ("The side chat"); the plan is not on
   the PR card.
6. The bar: Auto-fix and Auto-push at the left; Chat, Review now and ⋯ at the right. The ⋯ menu takes:
   - Copy all as prompt;
   - today's ⋯ items (Waits for someone…, Open terminal, Export, End session);
   - the ticket card's Open terminal and Stop.
   No Open in Jira (round 9): the ticket key link opens Jira.

A story with several subtask PRs: its title line and subtask lines as today, each PR's card in this shape under its
subtask line, no "PRs" column.

## The side chat (round 12)

The ticket's chat (`ui/ticketchat/` on `ui/chat/`, its own look, thread and box as today) opens beside the card, never
in it. The card stays where you were reading. One chat is open at a time.

- **The Chat button.** In the bar, right before Review now: the chat icon, "Chat", and a blue dot when the session
  wrote something you have not seen. Pressed while its chat is open; a click again closes it. Under 620 px (the
  phone's edges): the icon and its dot only, "Chat" as its tooltip on hover and focus and as its aria-label.
- **Unread.** The chat keeps the last message you saw, beside its thread in `<state_dir>/chats/<id>/`, so a reload
  and the phone agree (today `ui/chat/`'s `seen` lives only in the page). The dot shows when the session's newest
  message is newer. Opening the chat at its end marks it seen.
- **Ask ›.** On each row you read: each criterion of the opened Review (under its verdict), each finding and
  teammate's comment row of the Not ready fold, a row whose owner is You, a row whose owner is a session ("Fixing
  #120"). A click opens the chat with that row quoted at the top of your draft:
  - the quote: its head in blue ("AC 9 · RetentionJob.java:117", a finding's title, a comment's author), its words
    muted under it, and a × that removes it;
  - the focus goes to the box, under the quote; you type, then send;
  - the quote goes with the message as its first lines, and the thread shows it as a quote over your words;
  - the row you asked from gets a blue left edge while the quote is in the draft.
- **Ask always shows in the opened Review** (the maintainer's change to the picture). Each criterion shows "Ask ›"
  at rest, muted, in its right column under the verdict: it takes no room of its own. On hover or focus of the row,
  it turns blue. The muted text still passes 4.5:1 (round 8). On the fold's rows it shows on hover or focus, and on
  touch once the row is opened (tapped), as the picture has it: their right column holds the owner.
- **Beside the card: wherever the page has its side column** (820 px and up). The chat takes the side column's place,
  its left edge at the side column's left less the grid's gap, its right at the page's edge. Review queue, Repos and
  Recent hide while it is open and come back when it closes. The card keeps its width and its place: the row you
  read does not move. The pane sticks under the header and fills the window's height; its thread scrolls on its own.
  Why not narrow the page instead: at 1280 px the card would drop to about 340 px and AC 9's words to under 200 px a
  line (side-chat-accepted.png, note under panel 4).
- **One column (under 820 px): a bottom sheet** over the lower half, a grab bar at its top. The page scrolls so the
  row you asked from sits just above the sheet. Its thread starts on a message's top.
- **Closing.** The × in its head, Esc, or the Chat button again. The side column comes back; the focus returns to
  the button or the Ask › that opened it. A draft not sent is kept per chat, the quote with it.
- **Another card's Chat or Ask ›** while one is open: the pane switches to that ticket's chat, each draft kept.
- **The chat's head**: its avatar, "Chat · <KEY>", the ×. Nothing else outside the thread: no bars, no status beside
  it (every chat: everything happens in the thread).

## The fold's rows

The rows come from one place, `bin/myprs/ready.py`'s points: one row per point that is not green, in its order,
plus the approval while it is missing. Every row has: a mark, its words, the owner in the right column, a › when it
opens to details.

| Not green | Row | Owner (right column) |
|---|---|---|
| a finding open | its severity shape, its title | the session told, as its menu; else You |
| a teammate's comment open | ☐, its first line | the session told; else You |
| a criterion partly met or missed, with no finding naming it | its words | the session told; else You |
| a wait | its words ("waits for #109 to merge") | who it waits for |
| a question open | its words | who must answer |
| a required check running | ◠ amber, "test check running · 15 min" | GitHub |
| a required check failing | ✕ red, its name | the session on it; else You |
| behind main, a conflict | its words | PR Watch (Auto-rebase on), the session told, else You |
| your call | its words | You |
| a handed change with no finding | its words, "asked by <session>" | the session told |
| no approval yet | ○, "an approval" | a teammate |

- "N left before merge" is the number of rows. The approval's row counts.
- Green points are named, never listed: "Review, comments, waits, questions, your call: clear", only the green ones,
  in ready.py's order, by these short names: Review, comments, criteria, waits, questions, checks, your call.
- "Ready to merge · all clear": no row left, the approval in.
- Checks not required: one fold, "2 optional checks failed · 7 passed", only when one failed. Opened: each failed
  check, muted, its Details link and Re-run as today. With none failed, "checks" sits in the green line.
- Each thing once: a criterion a finding names (the same AC number) is that finding's row only. The required check
  is only its row, never also in a Checks line. The criteria count is only on the Review row, and says only met and
  out of scope (round 10).
- A row's › opens what today's Open row opens (`ui/mineopen/`): what is wrong in full, the newest replies, where,
  Send to my session, the status menu, Copy as prompt, the fix behind its fold.

## A finding's mark and its handed changes

- The mark alone, no word. A tooltip on hover and on focus (the mark is focusable), and the same words for a screen
  reader (aria-label), so a phone loses nothing:
  - red diamond: "Critical: the review found a real fault";
  - amber diamond: "Major: …";
  - hollow ring: "Minor: …".
  The build writes the major and minor words to writing-std.
- A handed change rides with a finding when its record names that finding. `bin/handed/store.py` keeps an optional
  `finding` (f1). The command that hands a change takes the finding's id. A change handed with no id but whose words
  name an open finding's criterion ("With the AC 9 fix") is matched to that finding.
- Riding: no row. The finding's › details end with "Asked by <session>, with this fix: <text>".
- Not riding: its own row, "asked by <session>", owner the session told.

## Built in 4 parts, one per build

Builds after part 1 of the bug "Your scroll stays yours: redraws update cards in place." That part moves the card
render out of `dashboard/index.html` (mineCard, renderPrs) into a module under `dashboard/ui/` and makes redraws
update cards in place, keyed by repo#number. This redesign builds on that module, so the render is rebuilt once. If
that part is not on main when this item comes up, end WAITING · waits for that part (the runner parks the item); never
rebuild the render in index.html.

### Part 1: the layout
- No "PRs" column (`ui/groupcard/`).
- A ticket with one PR is one card: the ticket's title line is the card's title line, no second title, no group
  sentence ("PR #120 is open, on My PRs. Its move.").
- The step bar right under the title, opened only; Built heads it; the ticket's rail goes once a PR exists. No
  box of its own: on the card's surface, spacing only.
- No label column anywhere on the card. No Chat or Plan row: the chat opens beside the card, the plan leaves the PR
  card (round 12).
- Links in normal weight; Open terminal and Stop as quiet links (Stop red only on hover, asks first). No Open in
  Jira anywhere on the card (round 9).
- Every fold's chevron in place open and closed.
- The Review row under the parts (round 10): the count as the dropdown, the opened review's two lines per criterion,
  What it did › at the right, and "Settled · N" as the opened review's last fold (round 12). No "Chat, plan and
  settled" fold.
- The bar: Auto-fix, Auto-push, Chat, Review now, ⋯, with the moves into ⋯ above.
- The side chat (round 12, "The side chat"), without Ask › (part 4): the Chat button and its unread dot (the chat
  keeps its seen mark), the pane in the side column's place from 820 px up, the bottom sheet under it, closing and
  the focus back, one chat at a time with each draft kept.
- The page's width (round 11): `--page-max` and `--measure` in `ui/tokens.css`, `#page` up to the first, the
  wrapping texts up to the second; a Settled row one line at 520 px. `docs/using/my-prs/README.md` needs no new
  picture: windows up to 1240 px draw as today.
- The closed card: title row and today's row words (part 2 makes them the status line).
- Tour: "Grouped by ticket." says "One PR, one card. A story keeps its subtasks' PRs together." "A ticket's chat."
  points at the bar's Chat button: "Opens the ticket's chat beside the card. A dot means new messages." (12 words).
  "Review." moves to the Review row's count: "How many criteria are
  met. Click for each, with its file." "Where it stands." moves with the bar. "More actions." names what moved.
- Docs: `docs/using/my-prs/README.md`, the ticket card part (its line 40's picture text: rail and rows PRs, Chat,
  Plan) and "A card" (the Review row with Settled at its bottom, the Chat button, the chat beside the card).
  `docs/using/phone/README.md`: the chat as a bottom sheet.

### Part 2: the fold
- The status line and its fold, as above.
- Gone from the card:
  - the Ready checklist (`ui/mineready/`);
  - the whose-move sentence (`ui/minemove/`);
  - the Open part's head and owner groups (`ui/mineopen/`, `ui/mineowners/`);
  - the Waits, Branch, Sessions and Merge parts (`ui/mineparts/`). Their non-green facts are rows now.
- The session's facts (told at, on it 3 min) sit in its name's menu.
- The owner column; the green line; the optional checks' fold.
- The closed row says the status line. The menu-bar panel keeps its words.
- Tour: "A PR of yours." says "Ready to merge, or how much is left. Click to open." "Ready or not." becomes
  "Not ready." on the fold's heading: "What is left before merge. Who acts is on the right."
  Gone: "Whose move.", "Open.", "Who has it.", "Settled.", "Its parts.", "Sessions." ("Review." stays, on the
  Review row, part 1).
  New: "All clear." on the green line: "Everything green, named once." "Optional checks." on its fold.
  Each new stop is at most 4 words of title and 15 of line.
- Docs: `docs/using/my-prs/README.md` "A card": the checklist, Open, Settled and the parts paragraphs become the
  fold's. `docs/using/how-do-i/README.md` ("rows in the card's Open part"). `docs/using/tour/README.md`, the My PRs
  chapter's list of stops.

### Part 3: findings and handed changes, pictures
- The severity shape and its tooltip; the handed change's `finding` and its place.
- The contrast pass: every text on the card 4.5:1 against its surface in every theme, muted grey included.
- Re-shoot with `docs/development/make-screenshots.sh` at their sizes, never by hand:
  - `docs/using/my-prs/my-prs.png`;
  - `docs/using/my-prs/my-prs-tickets.png` (its recipe: one ticket with one PR as one card, and a story with two);
  - `docs/using/phone/phone.png` if it shows My PRs;
  - `docs/using/tour/tour.png` if it shows a My PRs stop.
- Docs: `docs/using/my-prs/README.md` (the finding's mark, "Asked by"), `docs/using/phone/README.md` (the tooltip
  on a tap). `bin/handed/README.md`, and the pr-implement skill's hand step: it passes the finding's id.

### Part 4: Ask › on the rows you read (round 12)
- "Ask ›" on each criterion of the opened Review, always shown, muted, blue on the row's hover or focus; on the
  fold's finding, comment, You and session rows on hover or focus, and on touch once the row is opened.
- A click opens the side chat (part 1) with the row quoted at the top of the draft: its head, its words, a × that
  removes it; the focus in the box. The quote goes with the message as its first lines; the thread shows it as a
  quote over your words. The asked row gets a blue left edge while the quote is in the draft.
- Built after part 2: the fold's rows it asks from exist then.
- Tour: a new stop on the first criterion's Ask ›, in the Review dropdown's example: "Ask about it." (3 words),
  "Ask the ticket's session about this row. Your draft quotes it." (11 words).
- Docs: `docs/using/my-prs/README.md` "A card" (Ask › on a row, the quote); a new picture
  `docs/using/my-prs/my-prs-chat.png`: a 1600 px window, the Review opened, the chat beside the card with a quote in
  the draft, shot by `docs/development/make-screenshots.sh`, never by hand.

## Tests first, each seen failing (page tests, headless $CHROME, `tests/test_components.py`)
- Part 1:
  - a ticket with one PR draws one title and no `.tgrow` "PRs" label;
  - a story with two subtask PRs draws both cards under their subtask lines;
  - the opened card's step bar is the first thing under the title and reads Built, Review, Fix, Push, Merge;
  - a closed card has no step bar;
  - the step bar's computed background is transparent and it has no corners of its own;
  - no row on the card has a label column; the PR card has no Chat row and no Plan;
  - every link's font-weight is normal; Stop is not red at rest;
  - no "Open in Jira" in the ⋯ menu or anywhere on the card; the title row's key link opens the ticket in Jira;
  - each fold's chevron has the same x and y (±0.5 px) open and closed;
  - the Review row reads "Review", the count, "What it did ›"; a PR with AC 9 partly and one out of scope says
    "AC 8 of 10 met · 1 out of scope", no "partly"; at 520 px the count is one line;
  - a click on the count opens the summary and one entry per criterion: its words, then "<file name>:<line>" and the
    test's name on one line, the full path in the file's title; "What it did ›" opens the steps panel;
  - no "Chat, plan and settled" fold; the opened Review ends with "Settled · N", closed, holding today's Settled
    rows; with nothing settled, no such fold;
  - the bar reads Auto-fix, Auto-push, Chat, Review now, ⋯; at 520 px Chat is its icon only, with the aria-label and
    the tooltip "Chat";
  - the Chat button's dot shows when the chat's newest session message is after its seen mark, and goes once the
    chat is opened at its end; a reload keeps the mark (it is kept with the chat, not in the page);
  - at 1280 and 1600 px windows, Chat opens the pane in the side column's place: the pane's left is the side
    column's left less the grid's gap (±1 px), Review queue, Repos and Recent are hidden, the card's width and the
    top of its opened rows are as before the click (±0.5 px); closing brings the side column back;
  - at 520 px Chat opens a bottom sheet no taller than half the window;
  - Esc closes the chat and the focus is on the Chat button; Chat on another card switches the pane to that
    ticket's chat and the first chat's unsent draft is there when it comes back;
  - the page's width: at a 1400 px window `#page` is 1400 px wide; at 1800 px it is 1600 px and centred; at 1240 px
    and under, every card's box is as wide as before the change; the review's summary and a plan line are no wider
    than `--measure` at 1800 px; `#page`'s max-width is `var(--page-max)`;
  - at 520 px a Settled row's "done" or "pushed" has the same top as the row's words (one line).
- Part 2:
  - the closed card is two lines: the title row and the status line;
  - "Not ready · N left before merge" counts only the non-green points: a PR with one open critical finding, a
    required check running and no approval says 3, and the green line names Review, comments, waits, questions,
    your call;
  - a PR with every point green and the approval in says "Ready to merge · all clear", green, and opens nothing;
  - nothing appears twice: a finding on AC 9 draws no criteria row; a running required check draws one row and no
    Checks line; a failed optional check is in the optional fold only.
- Part 3:
  - a critical finding's row has no "critical" text and its mark's tooltip and aria-label say "Critical: the review
    found a real fault";
  - a handed change with `finding: f1` draws no row and shows "Asked by …, with this fix: …" in f1's details;
  - one with no finding draws its own row "asked by <session>";
  - every text class on the card has a computed contrast of at least 4.5:1 against its surface, in every theme.
- Part 4:
  - each criterion of the opened Review shows "Ask ›" at rest: visible, muted, its contrast at least 4.5:1, inside
    the criterion's right column (the row's height is the same with and without it); blue on hover and on focus;
  - a fold row's Ask › is hidden at rest and shows on its row's hover and focus;
  - Tab reaches Ask ›; Enter or a click on AC 9's opens the chat with the quote "AC 9 · RetentionJob.java:117" and
    AC 9's words over an empty box, the focus in the box; × removes the quote; AC 9's row has a blue left edge
    while the quote is there;
  - at 520 px AC 9's bottom is above the sheet's top after Ask ›;
  - a message sent with the quote has the quote as its first lines, and the thread draws it as a quote.
- The bug "test_components…test_an_opened_card_is_in_named_parts_on_its_own_surface_with_a_caret fails" tests the
  parts this removes: rewrite it to the new shape in part 2, or drop it if the bug is still queued then.

## DECISIONS (the build writes them in part 2, in the same commit)

New entry:

- **A My PRs card says "Not ready · N left before merge" and lists only what is not green (2026-10-22).** Closed,
  the card is its title row and that one line; opened: the title, the step bar (Built, Review, Fix, Push, Merge),
  then the fold. Its rows are the points not green, one each, with who acts in one right column (a session's name
  is its menu; GitHub; a teammate; You), then one muted line naming the green points, then a fold of the optional
  checks that failed. Each thing appears once. When no row is left: "Ready to merge · all clear", green, nothing to
  open. A ticket with one PR is one card, no "PRs" column; a story with several subtask PRs stays grouped. A finding
  shows its severity by its shape, the word in its tooltip. A handed change that rides with a finding shows only in
  that finding's details. Under the fold: the Review row ("Review", the count "AC 8 of 10 met · 1 out of scope" as
  the dropdown that opens the review, "What it did ›" at the right; "Settled · N" its last fold), then the bar
  (Auto-fix, Auto-push, Chat, Review now, ⋯). The chat opens beside the card, never in it (round 12). The count names only met and out of scope: a partly or missed criterion is already a row. Why: a
  colleague who saw the app for the first time said the cards feel crowded, and the maintainer saw a wide unused
  left gutter; the maintainer: "Not ready" followed by one thing it waits for wrongly suggests it'll be ready after
  that one thing; "yes, queue it" (~/.pr-watch-dev/mockups/specs/card-redesign-accepted.png); the Review row: "I like it btw, compare.png 3"
  (specs/review-row-accepted-*.png).

Changed:
- "A My PRs card opens with "Ready" or "Not ready" and a checklist of its points…": add "Then (2026-10-22) the
  checklist is gone: the card's fold lists only the points not green (the entry above). ready.py still decides."
- "My PRs: a colour and a word per state…": add "Then (2026-10-22) no sentence and no named parts: the step bar
  and one fold (the entry above). The Open part, the whose-move sentence and the Waits, Branch, Sessions and Merge
  parts are gone." Its Then lines on the Review row (round 10), on the wide window (round 11) and on the side chat
  (round 12) are in DECISIONS already, written when they were chosen: keep them, do not add them twice.
- "One caret for every fold…" ("Before a fold's words it takes their colour, blue in a card"): add "One
  exception: the Not ready fold's caret is amber, green when ready."
- "My PRs groups PRs by ticket…": add "Then (2026-10-22) a ticket with one PR is that PR's card; no PRs row."

Memory, for the dev session (not the build): `dev/memory/card-structure.md` still says "one sentence first". Its
line becomes: "My PRs card (2026-10-22): no sentence; the title, the step bar, then one 'Not ready · N left before
merge' fold of what is not green, each with who acts; specs/card-redesign.md."

## Fits with what is queued
- Bug "Your scroll stays yours: redraws update cards in place." (Bugs): part 1 first; this builds on its module.
  Its part 2 (the page holds still) does not touch the card's shape and may build before or after.
- "A My PRs card's steps have a Map link…" (Queue): "Map ›" sits on the step bar; whichever builds second puts it at
  the top right of the bar under the title.
- "An opened card in the review bands is calmer…" (Queue): others' cards put "What it did ›" in their row of links;
  this card puts it at the Review row's right, same words, same panel. Both touch `ui/cardsteps/`: whichever builds
  second keeps both.
- "The light themes get values of their own…" (Queue): the opened card's edge stays; whichever builds second keeps
  both.
- "Docs sweep: … My PRs, cards, how do I, tour…" (Queue): its lines on docs/using/my-prs and the tour's My PRs
  chapter are made moot by part 2. The groom drops those lines once part 2 ships.
- "Every font size on the page comes from a shared token…" (inbox): both add tokens to `ui/tokens.css`; whichever
  builds second keeps both.
- "My tickets is calmer…" (Queue): its rows and card widen with the page (round 11); its wrapping texts take
  `--measure`. Whichever builds second keeps both. No item in the queue is about the page's width: nothing to fold.
- The side chat (round 12): no queued item puts a chat on a card or a pane beside it (checked 2026-10-22): nothing
  to fold. It reuses the one chat part as is (`ui/chat/`, `ui/ticketchat/`; DECISIONS "You talk to a part of the
  app through its chat…"); only its seen mark moves from the page to the chat's folder.
- Shipped, nothing to wait for: "Animated active step, option B" (`ui/minestrip/`): its breathing step
  stays on the bar. "One row per PR in the Review queue" (the side column: untouched, hidden only while the chat is open, round 12). "My PRs groups PRs by ticket"
  (parts 1 to 4): this changes its card.
