# The state map: "Map ›" on a My PRs card opens "Where it is"

The maintainer, 2026-10-21: yes to ~/.pr-watch-dev/mockups/statemap/statemap.png, with one change from the same night: a waiting
"now" and the Merge step are amber while the card is Not ready (amber = Not ready), never blue. The picture was
re-rendered with that change and the debate's (below). Shaped by a critic and a rival designer (memory
adversarial-debate); what they changed is at the end.

## What you see

- **The popup** fills the window with the same gap on every side; the diagram is drawn at its own size.
- **The link.** "Map ›" in blue at the top right of the card's steps (Review, Fix, Push, Merge,
  `dashboard/ui/minestrip/`). It opens the panel; `#my-prs/<repo>/<n>/map` opens it too (a notification, the phone).
  Esc, a click outside or Close shuts it, as the check's steps panel does (`dashboard/ui/checksteps/`).
- **The head.** "Where it is"; under it in grey the ticket key · repo, and "PR #109 ⌄", a plain dropdown in the text's
  style (no border, no pill), only when the ticket has more than one PR. A subtask's PR names it: "PRJ-1665 · subtask
  of PRJ-1664".
- **The line under the head.** "9 done · now **Waits for GitHub**: checks run, then an approval · 4 to go". The now
  words are the open points of the pinned bug "A My PRs card names its open points in order" (one function, so the
  card's header, checklist, Merge step and this line never disagree).
- **Left: the list.**
  - Done: one row per state the PR and its ticket went through, in the order first reached: a green ✓, the state's
    name, its owner or what it did in grey ("3 rounds · 1 finding", "pushed a03f047"), its latest time at the right.
    A state reached again is one row with a count ("In review · 3 rounds", "Behind main · rebased 7 times"). Two app
    states in a row are one row ("Staged, Pushing"). A state that comes back leaves Done and is Now: no ✓ on a state
    the PR is in again.
  - Now: one row with its dot, words and "since 22:43".
  - To go: a grey ring, the state, and who does it by the switches: "Merging · Auto-merge" when Auto-merge is on,
    "Merging · you" when it is off; the same for Auto-push, Auto-rebase, Auto-fix.
  - A tap or click on a row opens its "when · by · why" in place, under it.
- **Right: the diagram.** The ticket's one diagram, the same picture as `docs/how-it-works/ticket-states/` (drawn by
  `bin/core/statedraw.py` from the tables), lit for this PR:
  - done boxes and the arrows the PR took: green, solid, a ✓ in the corner;
  - the now box: amber with "now" while it waits, blue only while a session or the app works on it;
  - to-go boxes and arrows: grey, dashed;
  - every other box and arrow faint (about 25 %, its words still readable).
  - Hover a box: "<when> · <by> · <why>" from its kept move, plus "3 times" when reached again. A faint box: its owner
    and notes. A to-go box: "next, after <state>". A click on a box picks its row on the left.
  - "› The story's session · running since Oct 16" folds the session's own part above it.
- **The legend** under the diagram: ✓ done · amber dot now, waits · blue dot now, running · ring to go · faint: not on
  its way · hover a box or tap a row: when, and why it moved.

## The colour rule (amber)

One function says the now state's colour, and the card's Merge step reads it too:
- **amber** while it waits: its owner kind is GitHub, you or stopped (`statemachine.Table.owners`), or the card is
  Not ready (`bin/myprs/ready.py`) and nothing works on it;
- **blue** only while something runs on it: a review pass, a fix or build session, the app pushing, rebasing or merging;
- blue elsewhere only for links and folds ("Map ›", "› The story's session", Close).
The amber is the "Not ready" word's (`dashboard/ui/mineready/`). Every theme, from its nine tokens (look A).

## Where the data comes from

- **The ticket's part** (the story's session, each subtask's step): already kept by the shipped state machine steps 1
  and 2: `<state_dir>/tickets/states.json` and `state-machine.log` (`bin/tickets/states.py`).
- **The PR's part is new.** Today `bin/tickets/prstates.py`'s table PR is drawn only: no file keeps a PR's states, and
  the facts (actions.log, settle records, handed changes, review passes, Activity) never say when a state began.
  So the first item keeps them, from now on:
  - At each check, one function turns the card's facts (ready.py's points, staged and pushed fixes, behind main,
    conflict, a failing required check, merge) into one state of the PR table, and sends it through
    `statemachine.move()`: table "pr", key `<repo>#<n>`, sender CHECK, log-only, with a why ("1 finding from the 22:30
    review"). It sets only the states the facts tell today; Reworking, Chat and Merge refused stay unlit until their
    owners exist (state machine step 5). A move the table has no row for is logged "would refuse", which step 6 reads.
  - Kept in `<state_dir>/myprs/states.json`.
  - Each kept entry gets its last 20 moves (from, to, by, at, why) beside its state, written by the door under the
    same lock (`core/statemachine.py`, every table): the map reads one entry, never the whole log (the log is shared
    and never trimmed).
  - Times: a fact's own time when it has one (a push, a review's end); else the check that saw it, shown as "seen
    22:43".
- **One read for the panel:** `GET /api/map/<repo>/<n>`: the ticket and subtask, the ticket's PRs (for the dropdown),
  done rows (state, label, first and last time, count, by, why), now (state, since, words, running or waiting), to go
  (state, who), and the day its history starts.
- **To go** is worked out, not kept: the shortest way over the tables' rows from now to Merged, then Finishing and
  Done for a PR with a ticket; ties go by row order, so it is the same every time.
- **Never a lit state the app did not go through.** When a PR's kept history starts after the PR opened, its list
  shows one grey line at its top, "Kept from Oct 22", and nothing before it. Settled: the maintainer, 2026-10-21, "yes,
  Kept from is fine".

## Cases

- **Several PRs on one ticket:** the dropdown picks which PR is lit; the ticket's part lights that PR's own subtask
  (the key in its branch).
- **No ticket, or no PR Watch session** (a PR you opened yourself, a ticket you hold by hand): the diagram is the PR
  frame only, the list has no ticket rows, and one grey line says "No PR Watch session: its steps are not kept".
- **Stacked PR:** "Waits for #109 to merge" is Waits for GitHub with that line, not a new state.
- **Merged:** the map stays on the merged card for its day (violet), all Done.

## Phone width (below 560 px)

The list alone, full width; tap a row for its when and why. Under it, "› The diagram", a fold whose picture scrolls
sideways inside its own frame, never the page. No hover anywhere on a phone. The PR dropdown stays a select.

## The picture

`statedraw.svg()` gets one flag: draw without its embedded `<style>` (it would leak into the page), keeping each box's
`data-state="pr:Fixing"` and each arrow's `data-moves`. The page inlines that copy and only adds classes (done, now,
next, faint); one CSS file maps them to the theme. No second drawing: statecheck's tests keep one source.

## Tour and docs

- **Tour** (`dashboard/ui/tourchapters/`, My PRs' chapter, on the Map link, after "Where it stands."):
  title "Where it is", line "Map shows each state this PR passed, where it waits, and what comes next." (14 words).
- **Docs:** a section "Where it is" in `docs/using/my-prs/README.md` with a new picture of the panel (Spring Night, the
  README-pictures tooling); one line in `docs/how-it-works/ticket-states/README.md`: "A card's Map lights one PR's way
  through this picture." `docs/using/phone/` names the list-only view.

## Items (each ships alone)

1. **A PR's states are kept at each check** (M · behaviour, no visible change): the facts-to-state function, the PR
   table kept log-only, the last 20 moves in each entry for every table, `/api/map`. Needs only state machine steps 1
   and 2 (shipped).
2. **"Map ›" opens "Where it is": the list** (M · feature): the link, the panel, the head and dropdown, the line, Done /
   Now / To go, tap for why, the colour rule, the phone view, deep link, tour stop, docs. Needs item 1, the pinned bug
   "A My PRs card names its open points in order", and "A My PRs card opens in four calm parts" (its steps).
3. **The lit diagram beside the list** (S · feature): the SVG flag, the classes, hover, click a box to pick its row,
   "› The diagram" on a phone. Needs item 2.

Queue order: item 1 pinned right after "A My PRs card opens in four calm parts", item 2 right after item 1, item 3
right after item 2. (State machine steps 1 and 2 have shipped and left WORK.md, so a pin after step 1 would hold
nothing: groom.py keeps an item pinned after a missing title where it is.)

## What the debate changed

- The critic and the rival both found that the PR's way has no source: the PR table is drawn, never kept. Added item 1,
  which keeps it from now on, and the "Kept from <day>" line for older PRs (settled).
- Loops: one row per state with a count; a state the PR is in again is Now, never ✓.
- Amber: also the summary's now word, the Now heading and row, the now box and its tag, the legend; dashed to-go arrows
  grey, not blue. Blue means running, links and folds only.
- To go names who by the switches ("you" when Auto-merge is off).
- The PR control is a plain dropdown, shown only with more than one PR (no pills).
- Phone: list only plus a fold for the diagram; tap a row instead of hover.
- The history sits in each kept entry (last 20 moves), so the map never parses the shared log.
- Split into three items; pinned after "four calm parts", since steps 1 and 2 of the state machine have shipped.
