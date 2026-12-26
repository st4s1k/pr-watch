# The app's look: one page of rules

Read this page before any mockup, ux-check or build of the page. It gathers the look rules of `DECISIONS.md`.
A double-quoted text here is the title of a DECISIONS entry. The entry stays the source. Read it in full before
you decide by it. `crates/codeguard/tests/rules.rs` checks raw colours, raw sizes, raw `Margin` literals outside `theme.rs`, and hand-built tables outside `theme.rs` and `tables.rs`.

## The index

Values

- "Sizes, colours and spacing come only from shared tokens": every size, colour and gap.
- "Corners come in three sizes, 8 / 6 / 4 px, or round": a corner's radius.
- The fonts have no entry: `crates/ui/src/fonts.rs` takes the system's own font and adds two Noto fonts for symbols.
- "Themes come in families": the themes.

Surfaces

- "Settings and the dialogs are look A's surface": Settings and the dialogs.
- "The app's look has one page of rules": cards and sections are flat, with no lift, bevel or top light, and colour is only for state.
- "The other panels and the menus are look A too": panels and menus.
- "No pill rows": no row of pills.
- "PR Watch feels like a Mac app": the window and the keys.

Parts

- "The window and the devboard share one egui toolkit": one part, drawn once for every place.
- "Every visual component has a style sheet in every theme": each part's picture and its contrast.
- The components' pictures are in the UI kit pane of the developer edition.
- "Every close mark is one SVG X": the close mark. See the sheet `close-mark`.
- "A tooltip sits at the end of the page": the hover text.

Cards and rows

- "Cards are calm": each thing once on a card.
- "A PR card's controls are in one bar": a card's controls.
- "Others' PRs are two-line rows like GitHub's": a teammate's PR row. See the sheet `row-states`.
- "Each PR band folds at its heading": a band's fold.
- "Every row of a list is shown": no hidden rows.
- "A folded row lights up a little under the mouse": a row's hover. See the sheet `row-states`.

Folds

- "One caret for every fold": the fold's mark. See the sheet `caret`.
- "A fold's content starts after its chevron": a fold's indent. See the sheet `widget-draft-row`.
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
  See the sheets `main-button`, `link`, `plain-button`, `box-button`, `danger-button` and `dialog-foot`.
  My tickets keeps Start as its green box. In the window a row's one green box is Start, Resume, Move or Write the
  note; its lesser buttons are blue words, and Stop is the red word that asks first.
- **Chip, status and switch rules.** `Stages` and action chips use neutral raised outlines with `text` words, separate from blue links. A Jira status paints its kind-coloured dot (`STATUS_DOT_BOX`) beside `text` (or `muted` when done), never bare link blue. Switches draw a 1 px 3:1 outline on all tracks and a `muted` off knob. Tooltips avoid any recorded pane header via `widgets::tooltip` and close on Escape. A disabled button (main, box, plain or danger), chip, switch or link, a web link too, uses `dim` words on a transparent ground with an `edge` outline, never raised or faded; a link has the words only. A theme may set its own chip and switch shape.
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
- **Devboard table alignment.** Fixed-list columns (`Priority`, `Size`, `Model`, `Effort`, `Kind`) sit centered. Free text sits left, and numbers (`#`, `Est.`, `Used`) sit right. Headers follow their cells.
- **A tree draws faint lines.** On My tickets and My PRs, a tree's levels are joined by 1 px lines in the faint
  colour, with a 5 px round corner at the last child. A story head is `STORY_HEAD` (28 px) tall on `story_band`,
  with 1 px hair lines between stories and no gap above them. Rows pad 2 px (`ROW_PAD`) at top and bottom. A theme may set its own section and story band line shape. The UX
  sweep, part 6, 2026-12-03.
- **Four-role spacing and calm prose.** Panes use `PANE_PAD` (12 px) outer padding. Cards, bubbles, code blocks, and swatches use `CARD_PAD` (12 by 10 px) inner padding in one flat frame, never a card inside a card. Vertical rhythm uses `ROW_GAP` (4 px) inside a group, `SECTION_GAP` / `BAR_GAP` (8 to 10 px) between items, and `SECTION_BREAK` (14 px) between sections. `TableParts` uses `TABLE_INSET` (8 px) left and right space clear of the row accent bar. Inline code uses a soft tinted fill with no border. Inline chat links underline on hover only. Surface footers place `Chat about this` or `Dismiss` as quiet muted text on the right. Settled 2026-12-24.
- **Light-theme marks and soft edges.** Usage charts, legends, and status dots use `*_mark` graphic colours, and reference lines like Calendar use the soft guide colour. `Week used` and its dotted estimate share one colour (`green_mark` on or behind calendar, `amber_mark` ahead within gate, `red_mark` over gate or full). Light-theme picked tabs use `panel` with a hairline `edge`, and form controls derive their 3:1 edge against `panel` and `bg` only. Settled 2026-12-24.

## Components

Each line is one component with a style sheet: one picture with a cell per theme, dark first, each state at its real size.
`crates/window/tests/sheets.rs` reads this list and fails when a component here has no sheet. A component the UI kit
draws keeps its kit id; one only a screen draws is cut out of that screen's window. Draw them all with
`PRW_PICTURES=<folder> cargo nextest run -p prw-window sheets`.

Buttons and links

- `main-button`: the one filled green box of a view.
- `plain-button`: an icon and words, red for danger.
- `row-button`: a borderless icon and words button for table rows and menus.
- `quiet-button`: a compact 22 by 22 icon button with a hover frame.
- `box-button`: the framed neutral box.
- `danger-button`: the Power look, red words on the soft red fill with a red border.
- `dialog-foot`: boxes at the right, Cancel first, the main or red press at the far right. Cancel holds the focus on a danger ask, a question and the update dialog.
- `walk-button`: a borderless page step.
- `icon-button`: an icon alone, lit when on or hovered.
- `close-mark`: the one X, `controls::close_mark`.
- `chat-button`: the button that opens a chat.
- `stripe-button`: a side bar's tool button, plain and the violet Dev chat.
- `chip`: the small boxed press, such as Stages.
- `link`: blue words that act.
- `web-link`: blue words that open a page.

Controls

- `switch`: the window's on and off switch.
- `board-switch`: the switch with a hover outline.
- `checkbox`: the tick box.
- `dropdown`: the flat combo face.
- `menu`: an open menu or combo list.
- `text-field`: a one-line field with its hint.
- `tooltip`: the hover text.
- `scroll-bar`: a list taller than its pane. One look app-wide, built once in theme.rs: a fixed lane (8 px bar + 4 inner + 2 outer margin) that controls never enter, thin at rest and wide on hover, a quiet text-tinted handle whose edge holds 3:1 against the pane in every theme at rest, hover and drag.

Folds and rows

- `fold-header`: a section's fold.
- `group-fold`: the fold of a group inside a section.
- `summary-fold`: a section summary fold with title, count and hint; the count is never cut, and the open fold's body starts after its chevron, beside a thin line.
- `story-head`: a story's fold on its band.
- `caret`: the fold's mark.
- `tree-lines`: the faint lines that join a tree's levels.
- `row-states`: a selected, a hovered and an open row, and the amber and red row edges.
- `table-parts`: a table's head, rows and hover bar.

State

- `status`: a Jira status as a dot and a word, in each kind's colour.
- `status-dot`: a filled or ringed dot.
- `dot`: a small dot in a tone.
- `row-mark`: a row's ring, diamond or hollow mark.
- `badge`: a count on an icon.
- `pill`: a check's or state's pill.
- `spinner`: the busy mark.
- `working-step`: a step whose session works.
- `step-bar`: a run's steps.
- `callout`: a note with an icon.
- `load-meter`: top-bar Mac load average, core count and 10-cell meter.

Text

- `icon`: each icon.
- `cut-text`: words cut to their room.
- `quiet-text`: muted words.
- `selectable-text`: words you can copy.
- `inline-pieces`: words with code and links inline.
- `code-block`: a block of code.
- `log-box`: a scrollable monospace log area with a drag handle below it.
- `facts`: a row of facts.
- `facts-grid`: a grid of names and values.

Charts

- `figures`: the usage numbers.
- `chart-pick`: the Week, Day and 5h chart switcher.
- `week-chart`: the week's chart.
- `day-chart`: one day's hourly bars and cumulative usage chart.
- `five-hour-chart`: the 5-hour window usage chart.
- `gate-controls`: the pace-gate numeric inputs and corner slider.
- `usage-panel`: the shared usage pace panel with figures, view switcher, mode picker, chart, legend, other sources, and gate controls.
- `legend`: a chart's legend.
- `swatch`: a legend's mark.
- `area-under`: the area under a line.

Chat

- `chat-tab`: a chat's tab.
- `chat-bubble`: a message bubble.
- `chat-box`: the box you write in.

Surfaces and panels

- `surfaces`: every ground of the theme side by side.
- `question`: a question with its answers.
- `widget-buttons`: a session's button set.
- `widget-dialog`: a session's dialog.
- `widget-switch`: a session's switch line.
- `widget-jira-comment`: a Jira comment.
- `widget-draft-row`: a draft's row.
- `sessions-row`: a Sessions row with its presses, and an ended one.
- `card-bar`: an open PR card's bar of controls.
- `detail-panel`: the Detail pane of a picked ticket.
- `load-panel`: popup breakdown of Mac load, running processes, memory pressure and free disk space.
- `tooltip-over-detail`: a top bar icon's tooltip beside the Detail pane.

## The devboard

The dev panes draw with `prw-ui` widgets and the active app theme tokens. A dangerous press asks first.
A vague button has a hover text. Every row is shown. Amber is yours, blue runs, red is broken, green is done.
