# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`claude` in the clone), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-work/dev` on a branch named after the item; `../pr-watch-work/test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, in `dev/` (the maintainer, 2026-10-13: "I want to be able to continue development from any github host
   or machine, so pr-watch-tools has to become part of the repo"), each one in `dev/README.md`: the queue runner
   (`dev/run-queue.sh`), the dev board, the build workflow for one queue item (build, one reviewer (Opus), fix),
   `ship.py` (an item's docs at push time), `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour
   window and of the week), `specs/` (the written-up specs of queued items) and Claude's memory notes (`dev/memory/`).
   On another Mac: clone, `./install.sh`, `dev/setup.sh`. The app never ships `dev/`.
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 % ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Next: While an update installs, the header shows no Update button
Next bug: My tickets' side column shows a ticket's description and each comment whole, with no Show all

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- Questions for others: a question leaves the list once the session read its answer, or stays until its ticket is Done?
- New ticket on a phone: a full-height sheet with a × (picture dev/mockups/new-ticket-phone/phone-sheet.png). Yes?
- **test_harness fails on v1.236.1: 3 tests.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-harness-fails-on-v1-236-1-3-tests` (4b5132d). Its text: `dev/parked/test-harness-fails-on-v1-236-1-3-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-implementready-opensready-test-the-skill-cr` (fd6af22). Its text: `dev/parked/test-implementready-opensready-test-the-skill-cr.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_kit fails on v1.236.1: 2 tests.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-kit-fails-on-v1-236-1-2-tests` (79783ce). Its text: `dev/parked/test-kit-fails-on-v1-236-1-2-tests.item` (into `dev/inbox/tests/` with a position puts it back).

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **My tickets' side column shows a ticket's description and each comment whole, with no Show all: the column scrolls inside when it is longer than the window.** *(S · bug)*
   The maintainer, 2026-10-24, with a screenshot of the column's Description cut after three lines, fading, and Show all under it: "don't need hiding ticket content under Show more, add an inner scroll for the sidebar if needed, same for comments in that sidebar".
   Cause: dashboard/ui/ticketside/ticketside.js Description() clamps the text (.cmx.long, ticketside.css `.tsdesc .cmx.long { max-height: calc(6 * 1.5em) }`) and adds Show all; the column already scrolls inside (`.grid > .ticketside { position: sticky; height: …; overflow: auto }`).
   Fix:
   - Description: no clamp, no fade, no Show all; the whole text, the column's own scroll as today.
   - Comments in the column (the queued item "The comments and the details move to the side column…" puts them there): each shown whole, never jiracomment's clamp or Show all inside .ticketside; one rule in ticketside.css, so it holds whatever builds first.
   - Outside the column (the cards, the PR side) the clamps stay as they are.
   Tests first, seen failing: in the component tests' way: a ticket whose description is 30 lines: the column shows every line, no Show all, and the column scrolls (scrollHeight > clientHeight) at a short window; a long comment in the column has no Show all.
   Docs: none (docs/using/ names no Show all for the column; check).
   Confirmed: the maintainer's words above, 2026-10-24.
   Queued: 2026-10-24 23:03

2. **My tickets' side column names the assignee as Jira does: your own name, never "You".** *(S · bug)*
   The maintainer, 2026-10-24, with a screenshot of the column's "Assignee · You": "just write the name not You as in jira".
   Cause: bin/tickets/view.py side(): your own rows carry no assignee (bin/tickets/search.py adds it only to others' rows), so it writes "You".
   Fix: your own rows show your Jira display name: read once from /rest/api/3/myself (bin/tickets/left.py and bin/myprs/ticketchange.py already call it; reuse their read, no new call per check), kept with the tickets' read. Nobody and a story not read stay as today. If the name cannot be read, the field is empty, never "You".
   Tests first, seen failing: bin/tickets/tests/: side() of your own row gives the display name /myself returned; the dashboard's sample data in ticketside.js (assignee "You") takes a name.
   Docs: docs/using/ if a My tickets picture or line shows "Assignee You".
   Confirmed: the maintainer's words above, 2026-10-24.
   Queued: 2026-10-24 23:03

3. **An opened PR row in a narrow card puts its state under the title, as on a phone: the title keeps the card's width and never breaks letter by letter.** *(S · bug)*
   The maintainer, 2026-10-24, two screenshots of Author's turn at a window of about 960 px (two panes, the card about 390 px wide): "this doesn't look good": the opened rows' titles break mid-word ("complian / ce"), then one letter a line ("s / b / k / - / 4 …") while "Author's turn: your 2 comments are open" keeps its column. Picked "Queue it" (the phone layout, switched by the card's width).
   Cause: ui/prrow/prrow.css `.prow { grid-template-columns: minmax(0, 1fr) 236px 58px; gap: 18px }`, and inside the title cell `.pwhat` keeps 62 px for the number; at a card under about 560 px the title gets 0 to 50 px. The phone layout (`@media (max-width: 620px)`: the title and the time on one line, the state under them) looks at the window, never the card.
   Fix:
   - The same two rules (`.prow { grid-template-columns: minmax(0, 1fr) auto; gap: 6px 12px }`, `.prow .pstate { grid-column: 1 / -1; grid-row: 2 }`) also apply when the row's card is under 560 px wide: a container (container-type: inline-size) on the band's card, as ui/jiracomment/ and ui/ticketsubs/ already use, and `@container (max-width: 560px)`. The @media rule stays or becomes the same container rule.
   - Every row that uses .prow alike (teammates' bands, the quiet list); My PRs' rows if they share it.
   Tests first, seen failing: in the component tests' way: a band 390 px wide with an opened row whose title is 60 characters: the title's box is at least 250 px wide and the state's top is below the title's bottom; at 900 px the three columns stay as today.
   Docs: none (the pictures in docs/using/ are at full width).
   Confirmed: the maintainer, 2026-10-24.
   Queued: 2026-10-24 23:22

4. **A one-line PR row's hover box leaves the same room before its chevron as after its age, and its full title shows in the app's own tooltip, never the browser's.** *(S · bug)*
   The maintainer, 2026-10-24, with a screenshot of Author's turn's folded rows hovered: "hover looks bad" (the grey box's left edge about 2 px from the chevron, 12 px free after "1 d"; the browser's grey tooltip "api-4864 cover compliance audit event outcomes · 187 lines" over the next row; earlier "Fold this card" drawn at the screen's top-left corner). Picked both: "Even hover box", "Our own tooltip".
   Cause: ui/rowhover/rowhover.css `.onerow::after { inset: 1px var(--wash-in) }` was set for rows with --pad at their left; the fold grid (ui/foldpiece/foldindent.css, an open band's rows `padding-left: 0`) put the chevron at the row's edge, so the box's 6 px inset leaves it 2 px. The tooltips: ui/prrow/prrow.js `title="${tip(pr)}"` on the one-line row and the opened row's title, and button() `title="Fold/Open this card"`: the WebKit tooltip, unstyled, placed by the system.
   Fix:
   - The box: as much room before the chevron as after the age (measure both in the gallery; 12 px today on the right), so the box reaches a little left of the row's own edge, never to the fold's line. Opened, lit and My PRs rows keep their look.
   - The tooltip: no title attribute on the row, its title or its button (the aria-labels stay). After 500 ms on the row's title the app's tooltip (.swtip, ui/tipplace/ placement, under it, above when no room) shows "<full title> · N lines"; it hides 100 ms after the pointer leaves, at once on a click or Esc, as the Stages boxes (ui/statemap/mapdiagram.js useBoxTip). A row whose title is not cut shows it too (the lines count). One helper in ui/tipplace/ for the delay if it fits both; no second copy of the timings.
   - Phones (no hover): nothing new.
   Tests first, seen failing: in the component tests' way: a one-line row's hover box's left gap to the chevron equals its right gap to the age (±1 px); no element of a row has a title attribute; hovering a row's title 500 ms shows a .swtip with the title and lines, placed under it.
   Docs: the tour stop on a band's row if it says "hover" for the title.
   Confirmed: the maintainer, 2026-10-24.
   Queued: 2026-10-24 23:22

5. **"Ask ›" turns blue only under the pointer or on its own keyboard focus, never because the pointer or a click is elsewhere on its row.** *(S · bug)*
   The maintainer, 2026-10-24, with a screenshot of an opened Review's criteria (the pointer on row 2's test name, far left of Ask; rows 2 and 3's Ask blue): "why does ask get highlighted on hover from so far away, not when right above it". Picked "Only on Ask itself". DECISIONS ("…in the opened Review it always shows, muted, blue on hover or focus"): Then 2026-10-24, the hover and focus are Ask's own.
   Cause: ui/askrow/askrow.css `.acrow:is(:hover, :focus-within) .askrow { color: var(--blue) }`: any point of the criterion row lights it, and a clicked file link in the row (focus-within) keeps it blue; the same for Not ready's rows (`.rfold .morow:hover … .askrow { visibility: visible; color: var(--blue) }`).
   Fix:
   - Criteria rows: `.askrow:hover, .askrow:focus-visible { color: var(--blue) }`; the .acrow :hover / :focus-within rule goes. Muted otherwise, as today.
   - Not ready rows: Ask still appears on the row's hover, focus-within and when the row is opened (visibility, as today), muted; blue only on itself.
   - An asked row's blue edge (.asked) stays.
   Tests first, seen failing: in the component tests' way: hovering a criterion's test name leaves its Ask muted; hovering Ask turns it blue; after a click on the row's file link, Ask stays muted.
   Docs: none.
   Confirmed: the maintainer, 2026-10-24.
   Queued: 2026-10-24 23:22

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **Add a decision moves to the story: a "Decisions · N" part in the side column; Questions for others shows only when it holds a question.** *(M · behaviour)*
   The maintainer, 2026-10-24, on the two bare lines under "My tickets 7": "this is confusing"; picked option C. Picture: dev/mockups/mytickets-head/mytickets-head.png (Light), mytickets-head-cosmic.png (Cosmic); panel C.
   Needs first: item 31 (the side column). The read time on the heading line is its own item, 34a-mytickets-read-time.
   Not in this change: "New ticket" stays where it is today (the big button at the heading's right). The mockup drew it small by the count; that is not part of this.
   Where: dashboard/ui/questions/questions.js (`AddDecision`, lines 76-103; `List` with no question draws only it), dashboard/ui/mytickets/mytickets.js (the `questionsUi.List` call), the new ui/ticketside/ part from item 31, bin/tickets/decisions.py (the decisions to list).
   Fix:
   1. Questions for others draws nothing when it holds no question: no heading, no lone "Add a decision".
   2. The side column gets "Decisions · N" under the attributes (date, the agreement, its link; newest first, as the review reads them) and, under the list, "Add a decision" (blue link). The story is the open ticket, so no Story field. Its box is `AddDecision`'s, opening in the column. A ticket with none shows only "Add a decision".
   3. Not added: no row ⋯ menu entry, no always-shown "Questions for others · none".
   Test first, seen failing: a list with no question has no "Add a decision" in the band; a ticket with two decisions lists both in the column, and Add a decision there keeps one on that ticket.
   Docs: docs/using/README.md (the My tickets picture and the words on adding a decision), the TOUR stop from item 31 names Decisions.
   Confirmed: the maintainer's "C", 2026-10-24, on dev/mockups/mytickets-head/mytickets-head.png.
   Queued: 2026-10-24 02:54

2. **The comments and the details move to the side column: the card has no Comments fold, the row has no status · points · priority line.** *(M · behaviour)*
   The maintainer, 2026-10-24: "showing the ticket and the comments could move there, below the ticket with it's attributes, title, description, like in jira"; "Yes" (an opened subtask shows in the column too). Picture: dev/mockups/mytickets-side/mytickets-side.png (panel 5; the column's comments in panel 1). My defaults, not objected to: the row's muted line goes, the Comments fold leaves.
   Needs first: item 31 (the column).
   Where: dashboard/ui/ticketcard/ticketcard.js (`spoilpart` with jiraComments.Spoiler, line 80), ui/ticketsubs/ (each subtask's Comments spoiler), ui/jiracomments/, ui/mytickets/mytickets.js and bin/tickets/own.py (the row's status line, "<status> in Jira · points · priority"; the owner line stays).
   Fix: the column ends with Comments · N, open, the chosen ticket's own, newest last, as the card draws them today (ui/jiracomment/); the thread scrolls with the column. The story card and each opened subtask lose their Comments fold; a subtask's comments show when it is the chosen one. The row keeps "· N comments" on the subtask line. The card keeps Subtasks, Repo, Acceptance, Question, Steps, Start, Resume, Build it and the jump buttons. The decision "Comments · N, a spoiler" (My tickets: one click opens one card) is replaced.
   Test first, seen failing: a ticket with three comments: its card has no Comments fold, its column lists the three in order; the row has no status line.
   Docs: docs/using/README.md (the My tickets picture and its words), the TOUR stop from item 31 names the comments.
   Confirmed: the maintainer's words above, 2026-10-24.
   Queued: 2026-10-24 02:54

3. **The side column's five links sit together at its left edge, not spread over its width.** *(S · polish)*
   The maintainer, 2026-10-24, with a screenshot of a wide window (side column dragged to half the page): "this layout looks weird". Logs, Check for updates, Activity, Sessions and Errors were spread over the whole column with big gaps. Not a build's break: `justify-content: space-between` on `.grid > .links` dates from 2026-10-08 (124b30914) and looked fine at 400 px; the resize handle (43dffff6, 2026-10-24) only made the column wide enough to show it. "Check for updates" is not a different control: all five are the same `.linkbtn`. It reads darker only because the pointer rested on it after the click (hover colour is --text, the rest --muted).
   Where: dashboard/ui/shell/shell.css line 64 (`.grid > .links`).
   Fix: `justify-content: flex-start` in place of `space-between`; the gap stays `var(--space-xs) var(--space-m)`. The five links sit left, under the column's left edge, as the tabs sit at the left of theirs. The two underlines already line up (same row, same padding); unchanged. At 320 px "Errors" wraps to a second line, as today.
   Test: none (page tests parked); the maintainer checks it in the app, side column wide and narrow.
   Docs: the docs pictures that show the links row, if any; re-shoot those.
   Confirmed: the maintainer's "C" (the split row stays on both tabs, links grouped at the column's left edge), 2026-10-24, on dev/mockups/tab-row/tab-row-options.png. My tickets' own side column is a separate design (ticket details and comments, the New ticket chat), not this item.
   Queued: 2026-10-24 02:54

4. **The column gap is 16 px at every width, and the resize handle's line shows only on hover.** *(S · polish)*
   The maintainer, 2026-10-24, with a screenshot (Cosmic): "gap is a kinda big". Shown the options on dev/mockups/column-gap/column-gap.png: "16 px, line on hover". In the screenshot the line stayed lit at rest.
   Where: dashboard/ui/shell/shell.css:61 (`--cols-gap: 28px`) and :69 (the 1100 px rule's `--cols-gap: 20px`), dashboard/ui/sidechat/sidechat.js:36 (the `|| 28` fallback), dashboard/ui/sidegrip/sidegrip.css and sidegrip.js.
   Fix:
   1. `--cols-gap` is 16 px (--space-l) at every width: one value in shell.css, the 20 px in the 1100 px rule goes; the fallback in sidechat.js is 16.
   2. The handle stays 12 px wide, centred in the gap. Its line is hidden at rest, 2 px --focus on hover, focus-visible and drag (as now; nothing else changes). The col-resize cursor area is the 12 px.
   3. The stuck line: the line stayed lit at rest, most likely the `.drag` class never cleared when the release happened outside the window. Clear it on pointerup, pointercancel, lostpointercapture and window blur (sidegrip.js `end`).
   Test: one, where a break hurts: a drag whose pointerup lands outside the handle leaves no `.drag`. The rest: the maintainer checks the gap in the app, Cosmic and Light.
   Docs: pictures that show the gap between the cards and the side column, if any (grep docs for the side chat and side column pictures; re-shoot).
   Overlap checked: WORK.md and dev/inbox/: no item on the gap. Items 12 and 23 shipped. Item 31 (My tickets side column) uses the same handle and gap: build this first.
   Confirmed: the maintainer's pick, 2026-10-24, on dev/mockups/column-gap/column-gap.png.
   Queued: 2026-10-24 02:54
5. **Others' PRs are rows like GitHub's: the title, then one grey line under it; the bands where you wait show a line per PR at any length.** *(M · behaviour)*
   The maintainer, 2026-10-24, on Author's turn (3 PRs): "it's unclear what the separator separates ... are the findings row with buttons a separate PR ... or does it belong to the row above?", "also there's no way to hide the content, it doesn't collapse", "why should the content be visible by default, do I need to think about all of them at once?", then "everything is so far right, for example github, simple, structured, easy to comprehend" (GitHub's PR list); picked "Lines, except needs-you" and A of dev/mockups/review-rows-github/ (springnight.png, light.png; body.html and extra.css beside them). A running review never waits for you (every review session runs in dontAsk, bin/background.py), so the needs-you exception is empty: lines always.
   Look (A, two lines everywhere): line 1: the state mark (today's dot or diamond in its colour), the title, the checks mark right after it (× red, ✓ green, only when there are checks). Line 2, muted: repo #number · by author · age · the state words in the state colour, without the band's own name ("your 2 comments are open", not "Author's turn: your 2 comments are open"). At the right only the … menu. Nothing in columns at the far right.
   Where: dashboard/ui/prrow/ (the card's row and prRow.line), dashboard/ui/bandfold/bandfold.js (lines = oneLine && (list.length > MANY || drawnNarrow) becomes lines = oneLine; MANY goes; the narrow rule stays only if the two-line row needs it), dashboard/ui/reviewline/ (the body: under the title's left edge).
   Fix:
   - Author's turn, Reviewing now, Queued, Quiet and Not reviewed show each PR as its two-line row with the caret, at any length; a click opens it as today (prRow.opened: its own surface, the divider inside, the body under the title). Your turn and Ready keep their cards open.
   - In an always-open card (Your turn, Ready) no line between the head and the review line: about 8 px; a line and a bigger gap only between PRs.
   - The opened card's head is the same two lines.
   - My PRs' cards are not in this item.
   After: "One fold component for every fold" (queue 1), whose fold piece the caret and the opened card use.
   Tests first, seen failing: a band of 2 PRs in Author's turn draws 2 lines, none opened; Your turn's card has no divider between head and body; a row's second line holds repo #number, author, age and the state words without the band's name; nothing but the menu is right of the title's column (measured in the component tests' way).
   Docs: docs/using/cards/README.md (line 19, "one line per PR when they ..."; line 62, the opened card) and its pictures (docs/development/make-screenshots.sh); the tour: dashboard/ui/tourchapters/tourchapters.js:209 ("A long band shows one line each; click to open." becomes every PR one line, click to open).
   Confirmed: the maintainer, 2026-10-24.
   Queued: 2026-10-24 19:36
6. **Stages: the diagram fills its pane, the legend is one line at the bottom, and it zooms.** *(M · feature)*
   The maintainer, 2026-10-23, v1.253.4: "a lot of unused space, no way to zoom, the legent could be at the bottom, or top" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/189.png: the diagram takes the pane's top third, its words tiny, the lower half empty); 2026-10-24: "A" on dev/mockups/stages-space/stages-space.png (A, and "A zoomed"). Copy its values from that folder's extra.css (.mk-a, .mk-zoom, .mk-pct).
   Where: dashboard/ui/statemap/mapdiagram.js (Diagram, Legend) and mapdiagram.css (.sm-dframe, .smap svg, .sm-legend). One Diagram draws the PR's, the ticket's and the reviewed PR's maps: all three change.
   Fix:
   1. The diagram fills its pane, fit to the width and the height, centred (the svg 100 % wide and high, its own ratio kept): larger than its own size when the pane is larger. .sm-dframe grows to the pane (flex 1 1 auto, overflow hidden, padding 12 px 16 px).
   2. The legend is one line at the pane's bottom, as today but never wrapping: nowrap, gap 0 16 px, padding 10 px 16 px, --size-small; the hover tip at its end cut with an ellipsis when it does not fit.
   3. Zoom controls at the pane's top right (top 8 px, right 12 px), over the diagram: −, the percent, +, Fit, in one small box (--panel, 1 px --line, --radius-m, padding 4 px, gap 6 px); the buttons small (30 px wide, 26 px high), the percent 44 px wide, centred, --muted, --size-small, tabular figures. 100 % is the fitted size.
   4. A pinch or ⌘ + scroll zooms around the pointer, smoothly as macOS does: the zoom follows the fingers at every event, any percent from 100 % to 400 %, no steps, no animation lag. − and + step by 25 %. Zoomed in, a two-finger scroll or the mouse wheel pans, with the Mac's own momentum (apply each wheel event's delta at once, nothing throttled or eased); Shift + the wheel pans sideways (macOS sends it as a sideways scroll); a drag pans too (the grab cursor while zoomed). A mouse wheel's ⌘ + notch zooms one small step around the pointer. At Fit a scroll does nothing. Fit goes back to 100 %, centred. A drag is never a click on a box; hover and click on a box work as today at any zoom.
   5. Opening Stages, picking another PR or going ‹ back starts at Fit.
   6. Under 560 px (the phone's "› The diagram" fold) stays as it is.
   Test: tests/test_components.py:4097 pins the old size ("the diagram is drawn at its own size, smaller only to fit"): it becomes "the diagram fills its pane" (the svg's box is the frame's, less its padding, on one side); + shows 125 %, Fit 100 %.
   Docs: docs/using/my-prs/README.md "Stages": the legend at the bottom and the zoom (⌘ + scroll, pinch, drag, Fit); re-shoot my-prs-map.png, docs/using/my-tickets-map.png and docs/using/cards/cards-map.png.
   Confirmed: the maintainer's "A", 2026-10-24. Two rows: dropped (the maintainer, 2026-10-24, "Drop it"). Scroll pans when zoomed: "Yes"; "touchpad smoothly, like mac does".
   Queued: 2026-10-24 01:18
7. **The chat is bubbles, Telegram style: mine at the right, the time inside, Copy · Quote on hover and right-click.** *(M · polish)*
   The maintainer, 2026-10-23, v1.253.4: "there's too much empty space in chat, can it be more compact style?" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/184.png); "yes" to dev/mockups/chat-compact/chat-compact.png panel 2; "there's that empty space again on the left, I'd like left-right alignment"; "also time can be inside the message like in telegram, bottom right corner"; 2026-10-24: "B4" (dev/mockups/chat-compact/panel5-spacing.png, B4, with 4 px in a run and 14 px between senders). Copy its values from that folder's extra.css (the mk5f, mk6-* and mk7-* rules).
   Where: dashboard/ui/chat/chat.css (.cht-list, .cht-m, .cht-b, .cht-n, .cht-card, .cht-under, the phone rules), chatmessage.js (Message, Head, Under, Mark), and a right-click menu in the chat (the app's ⋯ menu look, ui/cardbar's cbmenu). The message box is 22-chat-composer-docked's (.cht-in, .cht-bar): this item leaves it alone.
   Fix:
   1. No avatar column and no name line: the chat's head already says who the session is. Your messages sit at the right edge, the session's at the left; each at most 80 % wide.
   2. Each say, ask and card is a bubble: --radius-m 6 px, no border, padding 8 px (--space-s) / 12 px, line height 1.4, the text's size kept. The session's on --wash, yours on the primary ink at 15 % (color-mix(in srgb, var(--primary-ink) 15%, transparent)). The ask keeps its amber edge inside the bubble; a card keeps its label, title and buttons inside.
   3. The time sits inside the bubble at its bottom right (right 12 px, bottom 8 px, --size-small, --muted): on the last line when it fits, else one line lower (a spacer as wide as the time ends the last line). The ask's "Waits for you" sits before the time, amber. "Read in <sources>" is the bubble's last line. "Show all ›" stays inside the bubble. Nothing under a bubble.
   4. Spacing: 4 px (--space-xs) between one sender's messages less than 5 minutes apart; 14 px (--space-m) between senders, or after a longer pause. The list's padding 8 px top and bottom, 16 px sides; the chat's head 10 px / 16 px (panel 2). Status lines and changed lines stay full width, centred, 14 px from their neighbours.
   5. Copy · Quote: on a session message, hover shows them in a small box on the bubble's top right edge (right 8 px, top -10 px, --panel, a 1 px --hair ring, --radius-m, padding 2 px 8 px, --size-small); "Copied" for 2 s as today. Not shown at rest.
   6. Right-click (panel 7): on a message with nothing selected, the app's menu at the cursor: Copy message, Quote message, Select message (your own: Copy message, Select message). On selected words inside a message: Copy (⌘C) and Quote, which quotes only the selection. Message text selects like any text; ⌘C copies. Escape or a click outside closes the menu.
   7. A phone (no hover): a long press on a bubble opens the same menu.
   8. The working line (typing dots, what it does now, Stop) is a session bubble at the left, no avatar.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot docs pictures that show the chat.
   Confirmed: the maintainer's "yes", 2026-10-23 (compact); "B4", 2026-10-24.
   Queued: 2026-10-24 01:18

8. **Every close mark is one SVG X, 14 px, thick, in a 28 px button.** *(M · polish)*
   The maintainer, 2026-10-23, v1.253.4: "those x symbols are always so small, can't you use a nice thick big X svg?" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/185.png: the chat's ×, about 8 px); "3 close mark B 14px" on dev/mockups/chat-compact/chat-compact.png panel 3. Copy its values from that folder's extra.css.
   Where: a shared piece ui/closemark/ (like ui/caret/: html() and its CSS), used by the 30 text × in instructions, rulebuiltin, chat/chatbox, chat/chat, tourchapters, sidechat, didpanel, mergedlist, ticketchat, newticket, rulegroups, cardsteps, merged (grep '×' dashboard/ui).
   Fix: an inline SVG X, 14 px, 2 px stroke, round caps, the muted tone, centred in a 28 px square button; on hover the X turns the title tone over a soft round wash. Each × that closes or removes takes it, with its aria-label kept; a × inside text (a size like 2×) stays.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot docs pictures that show a ×.
   Confirmed: the maintainer's pick, 2026-10-23.
   Queued: 2026-10-24 01:18

9. **Every corner takes one of three sizes, 8 / 6 / 4 px, or is round; nothing else.** *(M · polish)*
   The maintainer, 2026-10-24, v1.253.4: "can you also reduce the radius used in the app? and make it consistent"; "I like A your pick in radius.png, but I don't like that it affects this: those should be round and pretty" (dev/mockups/radius/radius.png, A; /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/190.png: the review's step rail, its segments' ends less round in A).
   Where: dashboard/ui/tokens.css:20 and :33 (--radius-s/m/l, --r-surface) and every border-radius under dashboard/ (about 64 files: 18 values today).
   Fix:
   1. Three tokens: --radius-l 8 px (surfaces: a card, the side chat, dialogs, Settings sections, popups, a menu's box), --radius-m 6 px (controls and boxes in a surface: buttons, fields, dropdowns and their items, the chat's cards, the quote box, menu items), --radius-s 4 px (small marks in text: code, kbd, small badges). --r-surface becomes --radius-l. Every border-radius uses one of them; the mockup's map: 18/16/14/12 → l, 10/9/8/7 → m, 6/5/4/3 → s; the dropdown's --dd-r → m; the non-switch 999px buttons → m, the small badges (.pill, .badge, .rtag) → s.
   2. Round stays round: avatars and dots (50%), switches, and every bar: the review's step rail (ui/reviewrail/: .rail .bar, its segments), the check steps' bars (ui/checksteps/: .cs-slot, .cs-bar, .cs-bar.thin) and any other progress or step bar: ends fully round (half the bar's height, or 999px).
   3. 0, 1.5 px and 2 px hairline cases stay; border-radius: inherit stays. Radii written in JS strings take the tokens too.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot docs pictures only if a page's look changed in them.
   Confirmed: the maintainer's pick, 2026-10-24.
   Queued: 2026-10-24 01:18







## Later (parked, not in the queue)

- **The move-outs (26 items, no visible change).** Parked 2026-10-06 until builders run tests again: restructuring
  code with no test run is the likeliest way to break things silently (the maintainer: "yes"). Their texts:
  `dev/parked/move-outs/`; moving them into `inbox/` with their numbers puts them back, in their
  order (parents first). The map (ARCHITECTURE.md, "The parked move-outs", 2026-10-13) found each one built or
  covered by a queued item: none went back, all stay here.

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.
  Donations (the maintainer, 2026-10-15: "make buy me a coffee a commonly used way to donate, instead of writing my
  personal phone number"): the public copy asks for support through a Buy Me a Coffee link, never a phone number.
  A private copy with the full history is on github.com/st4s1k/pr-watch since 2026-10-15, kept in step by a second
  push address on origin; the public one is still made from a filtered export.
  Then also: the tests job runs there on GitHub (free for a public repo, Mac machines too), and this Mac only reads
  each run's failures and queues them as bugs (the maintainer, 2026-10-13: not possible on the company GitHub, where
  Actions is off and no machine is free).
  Pictures (the maintainer, 2026-10-13: "yes"): the export drops every picture from the history and adds today's in
  its last commit; old commits show none. Old versions do show real names (ticket keys, a service name, a ticket
  session's name, found in 5 files by a scan of 1,517 of 4,534 versions, stopped there), so neither scanning them
  all nor drawing them again. Today's 90 app pictures read clean (mock repos "web" and "api"); the tools' spec
  pictures show real names and stay out, or are drawn again with mock data.
  And Windows (the maintainer's own machine, 2026-10-13: "a compatibility patch ... a release workflow for windows
  as well"): PR Watch runs there and each release has a Windows build from its own GitHub job. To settle at unpark:
  inside WSL (Linux, tmux and Claude Code as on the Mac; the page in the Windows browser; smaller) or native (a tray
  app, Task Scheduler for launchd, no tmux, the bash scripts rewritten; much bigger). About 26 files use Mac-only parts
  (launchctl, osascript, the Swift app).

- **PR Watch in Rust, someday.** The maintainer, 2026-10-13: "how about migrating the app to rust someday?", then
  WASM. Not for speed: the slow parts are GitHub, Claude sessions and the test suite, and the page does little work.
  The gain would be one program for the Mac and Windows (the item above). Once the plugins exist, one plugin at a
  time. It reopens "PR Watch stays Python" (DECISIONS, the plugin architecture): only on the maintainer's word.
  The stack (the maintainer, 2026-10-13: "y"): the core in Rust; Tauri for the app (the system's own web view, the
  menu bar on the Mac and the tray on Windows); the page stays Preact, its components in TypeScript (.tsx), built by
  Vite and type-checked by tsgo (TypeScript 7). That ends "no build step ships" for the page. Not WASM: it draws
  nothing and the page does little computing. Not Blitz or Sciter: each covers only part of the page's HTML and CSS.

## Rules for building

- Build in a worktree on a branch, directly in a session opened here. No build workflow from a service-repo session.
- Items that touch different files may build side by side, each in its own folder `../pr-watch-<item>` on a branch
  named after it. Builders leave WORK.md and CHANGELOG.md alone; the session applies both when it pushes.
- One feature per commit, pushed to `main` as soon as its tests pass; a queue item with several features becomes
  several commits. Each pushed change adds its "### <title>" under "## Unreleased" in CHANGELOG.md. When a few are on `main`,
  cut a release: `bin/release.sh vX.Y.Z` (its notes are that section). Keep each job to
  minutes, not hours.
- The full `tests/run.sh` runs the tests side by side (about 13 min at `TEST_JOBS=4`: five tests job runs in a row,
  2026-10-06; `TEST_JOBS=1` for one at a time). Each test class may be split into parts that each set up again (an
  install is copied, one Chrome per part): a test never relies on what an earlier test changed.
- Before each push, only a parse check of the changed scripts; then push and release. The full `tests/run.sh` runs
  on each release tag in `../pr-watch-work/test` by the runner's tests job, beside the builds, never in the build folder;
  what fails comes back as an S · bug item. Builders write each test first, run only it, see it fail, then pass (2026-10-13, "TDD"); never a full suite or a
  whole module, except a move-out, which runs the test modules of the code it moves.
  Two runs at once slow each other down: a server test can drop a connection under load; rerun that module before
  calling it a failure.
- Do not push this file while a build is running in `../pr-watch-work/dev`: it forces the build to rebase.
- Tests only with the fake gh (`tests/fake-gh`) in temporary HOMEs; nothing may reach real GitHub or the real
  LaunchAgent. Time-based features use the injectable clock, no long sleeps.
- Headless Chrome runs with `--use-mock-keychain --password-store=basic` and its own `--user-data-dir` (otherwise macOS
  asks for a keychain on the user's screen).
- Before calling a feature done, check: can the user do this without leaving the dashboard?
- No personal or company strings in tracked files, except `support.json` and `presets/default-presets.json`.
- Commit messages plain; no tool attribution.
- A running build agent must not be messaged directly (that starts a second copy editing the same files).

## Decisions

In `DECISIONS.md`. Add a new one there the moment the maintainer settles it, with its reason.
