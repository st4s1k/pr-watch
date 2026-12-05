# The app's look: one page of rules

Read this page before any mockup, ux-check or build of the page. It gathers the look rules of `DECISIONS.md`.
A double-quoted text here is the title of a DECISIONS entry. The entry stays the source. Read it in full before
you decide by it. `crates/prw/tests/testsuite/pages.rs` (block `page_rules`) holds each rule that code can check.

## The index

Values

- "Sizes, colours and spacing come only from shared tokens": every size, colour and gap.
- "Corners come in three sizes, 8 / 6 / 4 px, or round": a corner's radius.
- "The page's fonts are shipped and served without the token": the fonts.
- "Themes come in families": the themes.

Surfaces

- "Settings and the dialogs are look A's surface": Settings and the dialogs.
- "The other panels and the menus are look A too": panels and menus.
- "No pill rows": no row of pills.
- "PR Watch feels like a Mac app": the window and the keys.

Parts

- "The dashboard is built from components": one part, one folder.
- "CSS: plain modern CSS, no Sass": how the CSS is written.
- "A UI kit": where each part is shown in each state. It was the parts page at `/ui-kit`; it is now the UI kit pane of the developer edition.
- "Every close mark is one SVG X": the close mark. See `/ui-kit?only=button-close`.
- "A tooltip sits at the end of the page": the hover text.

Cards and rows

- "Cards are calm": each thing once on a card.
- "A PR card's controls are in one bar": a card's controls.
- "Others' PRs are two-line rows like GitHub's": a teammate's PR row. See `/ui-kit?only=rowstate`.
- "Each PR band folds at its heading": a band's fold.
- "Every row of a list is shown": no hidden rows.
- "A folded row lights up a little under the mouse": a row's hover. See `/ui-kit?only=rowstate`.

Folds

- "One caret for every fold": the fold's mark. See `/ui-kit?only=rowstate`.
- "A fold's content starts after its chevron": a fold's indent. See `/ui-kit?only=draftfold`.
- "A band has no line under its chevron": a band's edge.

State

- "My PRs: a colour and a word per state": a PR's state.
- "A My PRs card says Not ready": the Not ready state.
- "A step whose session works breathes": a working step.
- "My tickets colours a status by Jira's kind of status": a ticket's status colour.

Danger

- "Every destructive button looks like Power": a destructive button's look.
- "Every dangerous action asks first": a dangerous press.

Screens

- "My tickets starts the work, My PRs runs it": what each screen is for.
- "My tickets: one click opens one card": a ticket row's click.
- "My PRs and My tickets jump to each other with a button": the jump between the two.

Method

- "The maintainer checks the look; builds take no screenshots": who checks a look.

## The new rules

Their source is "The app's look has one page of rules".

- **The place of an action.** An action sits at the end of the thing it acts on. For a PR that is the opened
  card's bar. A folded PR row carries no action, its click opens the card. A ticket's row may have no card, so its
  actions sit on the row's bottom line. A rare action goes behind the menu. An action of one line inside an opened
  card stays on that line. A press that undoes another takes its slot, so Resume sits where Stop sat (3B).
- **What opens.** A card that waits for you opens by itself, a stopped PR's card too, and a fold you press holds.
- **A button's look follows its weight**, on every screen. A view has one main action, and it is a filled box.
  Lesser actions are plain blue words. Danger is red. A dialog's foot uses boxes, the main one at the right.
  See `/ui-kit?only=button-main`, `button-word`, `button-red` and `button-small`.
  My tickets keeps Start as its green box. In the window a row's one green box is Start, Resume, Move or Write the
  note; its lesser buttons are blue words, and Stop is the red word that asks first.
- **Who rules which area.** GitHub Primer's rules for PR rows and cards. Jira for a ticket's status colours.
  Apple HIG for the window, the keys and a dialog's button order. IntelliJ for the devboard and Settings'
  checkboxes. Material for nothing. A case the page has no rule for takes that area's system, and the mockup
  says so.
- **The status bar's left words.** A press that works says nothing there: its result shows where it was pressed.
  A refused press shows its words in red with a ×. They stay until the × or until the same press works. A press
  that still runs shows its marker at its own control, and "Checking…" at the left until the check answers (DECISIONS "The window never waits"). The UX sweep, part 4,
  2026-12-03.
- **Right-hand facts stand in columns.** A list's facts at the right, such as status, points and priority, stand
  in columns as wide as their widest shown word, so they line up on every row. The UX sweep, part 6, 2026-12-03.
- **A tree draws faint lines.** On My tickets and My PRs, a tree's levels are joined by 1 px lines in the faint
  colour, with a 5 px round corner at the last child. A story head is `STORY_HEAD` (28 px) tall on `story_band`,
  with 1 px hair lines between stories and no gap above them. Rows pad 2 px (`ROW_PAD`) at top and bottom. The UX
  sweep, part 6, 2026-12-03.

## The devboard

The page covers the app. The devboard shares only these behaviour rules. A dangerous press asks first. A vague
button has a hover text. Every row is shown. Amber is yours, blue runs, red is broken, green is done. The
devboard's values stay in `dev/board-window/src/theme.rs`.
