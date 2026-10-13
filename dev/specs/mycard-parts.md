# My PRs' opened card in named parts, on its own surface, with a › (2026-10-09)

Accepted look: specs/mycard-parts-accepted.png, the right column ("C2 + ›"). Mockup source: mockups/cardparts
(gen.py writes body.html; extra.css: `.k-well`, `.k-g2`, `.k-gl2`, `.k-say2`, `.k-car`).
The maintainer, on an opened #194 card (v1.132.10): "it is unclear where what starts, a bit of a jumble"; picked A of
three, asked for improvements, then for closed cards, then "your pick" to C2 + ›.

## What is wrong today

An opened card is seven blocks one after another with no names: the check line, a bare "waits for 1 open finding"
(it is Merge's, nothing says so), the review's summary as plain text, Open, the AC fold, a line, Reviewed, a grey
status line, the buttons. Lines sit between some blocks and not others. Two opened cards run into each other. Nothing
shows that a row opens and closes.

## What you will see

- **A › before each title** (the page's caret icon, muted): pointing right on a closed card, down on an opened one.
  The repo line under the title starts under the title's text. A click on the row opens or closes it, as today.
- **An opened card sits on its own surface**: a slightly darker flat fill than the band (about 78 % panel, 22 %
  black; every theme from its tokens), radius 10 px, a faint 1 px edge, no shadow. Closed rows stay on the band,
  with the band's line between them. The 10 px gap between two opened cards is the band.
- Inside it, top to bottom:
  1. the row (title, state mark and words, time), as today;
  2. the muted sentence (ui/minesay/), then one line under it, the only line inside the card;
  3. the parts, each with its **name in a left column** (64 px, muted, 12.5 px, semibold, on the first line of its
     text), split by space, no lines:
     - **Open N**: each finding as "severity · where" on its first line, then its text, its state line
       (amber: "Fixed in API-018's checkout · not pushed yet", "Told API-018 at 13:58 · no answer yet"), then its blue
       › fold. 12 px between findings.
     - **Session** (only when a session is on it): "API-018-api is on it", Tell another session… at the right.
     - **Checks**: the check line; **the check's name is its Details link** (blue), so "Details on GitHub" goes. All
       green: "all 9 checks passed" in green.
     - **Merge** (only while Merge is on): what merge waits for, muted.
     - **Review**: the review's summary (muted), then the AC fold, then the steps fold with the facts after it
       ("› 3 steps done, 3 skipped · at dd9b9e8 · Opus · questions until 14:23"). The grey status line under the
       folds goes: its facts move onto the steps fold's line; "review done" and "The next private review starts
       after an edit of the PR" go to the steps fold's inside.
  4. the buttons last, as today.
- Unchanged: what each part says, the order of the findings, the colours of the states, every fold a blue › with
  words, a `#my-prs/<repo>/<n>` link opens its card, the phone layout's order (the left column becomes a heading
  above its part below 560 px).

## With "A finished review is one line on its card" (queued next, inbox/02-what-it-did.item)

That item turns the steps fold into one line, "✓ Reviewed in 6 min · 6 steps · 61 actions" with "What it did" at its
right. Here the steps fold is the Review part's last line; that item's line takes its place there, above the buttons.
Build this so the Review part ends with one line the next item can replace.

## Where

dashboard/ui/minerow/ (the surface, the ›, the parts' grid), ui/minesay/, ui/findings/, ui/sessionline/,
ui/ci/ and ui/cirunning/ (the check's name as the link, no "Details on GitHub"), ui/mergeline/, the Reviewed fold and
the status line (`.csfold`, `.mstatus` in minerow.css and the code that fills them). DECISIONS.md, "My PRs: a colour
and a word per state, what needs you first, every card folds": the opened card's order and look as above (the
maintainer, 2026-10-09: "it is unclear where what starts, a bit of a jumble", then "your pick" to C2 + ›).
Tour: the My PRs card stops name the parts and the › (≤4-word title, ≤15-word line, writing-std).
docs/using/my-prs/README.md: the card's picture and words.

## Tests

- An opened card has a surface whose background differs from the band's; a closed row has none.
- Each opened card shows, in order, the names Open, (Session), Checks, (Merge), Review in its left column, each on
  the same line as its part's first line.
- No line inside an opened card but the one under the sentence.
- The check's name links to its Details; no "Details on GitHub" on the card.
- The › points right on a closed card, down on an opened one, and turns on a click on the row.
- No grey status line under the folds; its facts are on the steps fold's line.
- At 320 px each part's name sits above its part and nothing runs past the card.
