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

Next: Steampunk's brass line under the header keeps the tabs clear of it, as Ocean's band does.
Next bug: A PR's state map has a row back to In review when a new head comes in while it waits for GitHub.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- Questions for others: a question leaves the list once the session read its answer, or stays until its ticket is Done?
- New ticket on a phone: a full-height sheet with a × (picture dev/mockups/new-ticket-phone/phone-sheet.png). Yes?
- **A running review's big step title: its light sweep's copy sits on the words again, not a few pixels up and left.** Parked by the queue runner on 2026-10-23 17:23: not reproducible in headless Chrome: two builds measured the light copy on the words at 1× and 2×, paused and running, on both surfaces; the drift shows only in the app's own view (Safari's engine, WebKit), which the runners cannot run. Choose: a WebKit check by hand, or drop it; nothing was built. Its text: `dev/parked/a-running-review-s-big-step-title-its-light-swee.item` (into `dev/inbox/` with a position puts it back).

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A PR's state map has a row back to In review when a new head comes in while it waits for GitHub.** *(S · bug)*
   Seen 2026-10-23 by the flow watch: "Flow: team-repo#118 Waits for GitHub → In review by check: no row from Waits for GitHub to In review · No private review of this head (pr)". The check moved it rightly (a new head with no private review: bin/myprs/ready.py:43), but the PR table has no such row, so the move is logged as refused.
   Cause: bin/tickets/prstates.py:30-60 (PR = Table(...)): In review → Waits for GitHub ("nothing open") has no way back; only Fixing and Pushing go to In review.
   Fix: add Row(("Waits for GitHub",), "In review", words="a new head to read"). Check which other open states the check can move to In review for the same reason (a new head with no private review: Your call, Staged) and add those rows too, with the same words; none that the check never makes.
   Test first, seen failing: bin/tickets/tests/test_states.py: the move Waits for GitHub → In review by check is allowed, not "no row from".
   Docs: the state map's page is drawn from this table (statepage.py): it shows the new row by itself; no new picture.
   Confirmed: found by the dev session from the flow watch's line, 2026-10-23.
   Queued: 2026-10-23 15:58

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **Steampunk's brass line under the header keeps the tabs clear of it, as Ocean's band does.** *(S · polish)*
   The maintainer, 2026-10-23, v1.245.0, Steampunk: the brass line under the header sits right on the repo tabs ("All team-repo orders trading ..."); they touch it and need room below it.
   Where: the dashboard's header (dashboard/ui/shell/shell.js header()), Steampunk only.
   Cause: dashboard/common.css:69 draws the line at the header's bottom edge (`header::after`, `bottom: 0`, no room taken), and the tabs start right at that edge. Ocean, the only other theme with an edge under the header, keeps 16 px under its band (dashboard/ui/shell/shell.css:47, `margin-bottom: 16px`); Steampunk got no such rule.
   Fix: one rule for both themes: shell.css:47 becomes `:root:is([data-theme="ocean"], [data-theme="steampunk"]) body:not(.panel) header { margin-bottom: var(--space-l); }`, and dashboard/ui/tokens.css:18 adds `--space-l: 16px` to the spacing scale. Ocean stays as it is (the raw 16 px goes into the token); the line itself does not change.
   Phone width (620 px and under): the same gap, nothing else moves (checked in a shot at 400 px).
   Picture: before, after and Ocean today, shot 2026-10-23 at 1000 px with the maintainer's ten repo tabs (the tab bar on two rows).
   No page test (page tests parked); the size guard (tests/test_architecture.py) is not touched, no raw size added.
   Docs: docs/using/themes/themes.png, the Steampunk slice moves down 16 px: re-shoot with docs/development/make-theme-preview.sh. docs/using/header/ shows the default theme: no change.
   Overlap: none in WORK.md Bugs or Queue, dev/inbox or dev/queue. dev/inbox/02-interval-value-only.item changes the same header row (the picker), not the line or the tabs: no fold-in.
   Confirmed: the maintainer, 2026-10-23, "ok" to the before/after picture.
   Queued: 2026-10-23 12:14
2. **My PRs keeps a gap under its last row, as at its sides, also when it is grouped by ticket.** *(S · polish)*
   The maintainer, 2026-10-23, v1.246.0 (a screenshot: the last row, a one-PR ticket's card, folded and under the mouse; its hover wash ends 1 px above the bottom of My PRs, 6 px from its side): "missing padding here".
   Cause: dashboard/ui/minerow/minerow.css:15 gives the last row its 5 px only when it is a direct child of the band (`.band.mine > .minecard:last-child`). Grouped by ticket, every card sits in a `section.tgroup` (dashboard/ui/ticketgroups/ticketgroups.js:79 wraps a one-PR ticket's card too), so the rule never matches. The same at the end of a running ticket's card (ui/groupcard/): dashboard/ui/groupcard/groupcard.css:7 `.tgcard { margin: 6px var(--pad) 0 }` gives it 18 px at its sides and 0 under it when it is the band's last.
   Fix, tokens only: a new token in dashboard/ui/tokens.css, `--wash-in: 6px` ("a row's hover wash: in from its surface's sides, and under its last row"). dashboard/ui/rowhover/rowhover.css:12 and :20 `inset: 1px 6px` become `inset: 1px var(--wash-in)`. minerow.css:15 becomes `:is(.band.mine, .band.mine > .tgroup:last-child) > .minecard:last-child:not(.open) { margin-bottom: calc(var(--wash-in) - 1px); }` (the wash is 1 px in from the row). groupcard.css gets `.band.mine > .tgcard:last-child { margin-bottom: var(--pad); }`.
   Not changed: the wash's 6 px at the sides (its own look, ui/rowhover/); an opened last card's 10 px.
   Checked in a scratch copy of v1.246.0, 1300 px, dark: the last row's wash 6 px at its side and 6 px under it (was 1); a running ticket's card last, 18 px at its sides and under it (was 0).
   Tests: no new page test (page tests parked, DECISIONS 2026-10-23). The existing check in tests/test_pages.py (an ungrouped last row: margin-bottom 5px, its wash's gap under it equal to its side) still holds. tests/architecture.json's dashboard_bytes is already over on v1.246.0 (1,223,769 > 1,223,519); this adds about 230 bytes.
   No docs page, no tour stop: no words change.
   Fits with: "My tickets: a sprint heading has room under it…" (My tickets' groups only, scoped to .band.tickets; no shared lines). "A My PRs card is calmer" parts 3 to 5 do not touch this spot.
   Confirmed: the maintainer, 2026-10-23: "missing padding here".
   Queued: 2026-10-23 13:40
3. **An opened PR card has room above its title row, as at its sides.** *(S · polish)*
   The maintainer, 2026-10-23, v1.246.0: "some padding inside the card on top would be nice" (screenshot /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/e704f093-ed7e-40f5-b596-2dc08e8d62e4/images/163.png: #121 opened, its title row and the "secrets / scanning failed" status sit close to the card's top edge).
   Fix: an opened card's surface keeps the same room above its title row as at its sides (a spacing token, e.g. var(--pad); no raw size), so the title row moves down inside the surface. A closed row keeps its height; the chevron keeps its x and y open and closed relative to the title.
   Find first: where part 1 of "A My PRs card is calmer" draws the opened card's surface (dashboard/ui/minerow/, minecard/, groupcard/).
   Fits with Queue item "My PRs keeps a gap under its last row…" (same files, its new --wash-in token): whichever builds second keeps both.
   No page test (page tests parked); no docs change.
   Confirmed: the maintainer, 2026-10-23.
   Queued: 2026-10-23 14:16
4. **A story's state moves to done from what GitHub and Jira say now, and its card reads only that state.** *(M · bug, two parts)*
   Seen on v1.245.0, API-4664's card on My PRs (the maintainer's screenshot, 2026-10-23): "team-repo · No PR yet · fully automatic", "Nothing for you now: the delivery is done.", the step bar Read to PR all "done". The truth: its 6 PRs merged (#107 to #111, #113), none open; all 7 subtasks Closed in Jira, the story Ready to Test. Yet tickets/states.json keeps the story at step "pr" (v1) and its session "running", so the card stays on My PRs, and its three texts read three other things: the count reads the merge list (own.py:187-188, prstand.py:19-23, finish.merges() finish.py:42-46, empty here: API-4815 to API-4818 said `step done` on 2026-10-21, before the list shipped in v1.238.0), the sentence and the bar read the newest subtask's step in session.json (storywork.py:34-39: API-4818 "done"; card.py:104, :115, situation.py:15).
   Why the story never moves on:
   1. API-4814's merge is never seen. Its steps ran under the story's key, so finish.owe() (finish.py:70-73) gives its entry the story's stepAt as "since". The story said `step pr` again at 2026-10-16T13:14Z, after #107 opened (2026-10-15T18:18Z), and prs.newest() (prs.py:47) skips PRs opened before "since". The entry waits for ever, with no "merged" and no "over".
   2. API-4819 never finishes. left.py stopped it on 2026-10-16T09:50Z ("reassigned to NicuDadu"): step "left". Its PR #113 merged that night, but owe() only gives an entry to a ticket at step "pr" and not stopped (finish.py:72, starts.drafted()), and "left" leads only back to work (states.py:60-61).
   3. API-4820 never finishes. It was closed in Jira as covered by API-4659, with no PR, and its step stays "plan": left.check() runs only before a push (api.py:343), and derive_step() (states.py:84) never reads Jira.
   4. mergedend.story_merged() (mergedend.py:53-60) and finish._finish_stories() (finish.py:109) wait for every subtask to have a merge or step "done", so 2 and 3 hold the story for good. And only the session can move a story to "done" (states.py:56); this one sits at Claude Code's trust question.
   Part 1, the state moves on:
   - finish.owe(): a subtask with no step of its own gets "since" "" (its key in the branch name is the filter), and a subtask that left you or is Done in Jira gets an entry too, so its PR, if any, is read back. A merge older than a day stays "over" (finish.py:158) but keeps its number ("pr").
   - derive_step(): a ticket at a working step that the kept Jira read has Done (search.done()) and with no open PR is "left" (the row "reassigned, Done, …" exists, states.py:60).
   - _finish_stories(): a story built as itself whose every subtask is Done in Jira and whose every entry is merged or over gets "delivered" in its entry, with its PRs' numbers ({"merged": [...], "closed": [...]}). derive_step() then says "done", and shadow keeps the numbers in the story's states.json entry. A new STEP row lets the check send it: from "pr", "finishing" or "over" to "done", "every PR merged or closed, every subtask Done in Jira". Nobody is told: Jira already has the delivery.
   - mergedend.end() ends the session of a story whose step in states.json is "done", in place of story_merged()'s own count; its record says "delivered" as today, so the card leaves My PRs.
   Part 2, the card reads that one state:
   - The sentence (card.py:104) and the bar (card.py:115) take the story's own step from states.json once it is "finishing", "done" or "over". While it works, the newest step among the story and its subtasks also comes from states.json, not session.json.
   - The count (own.py:187-188) reads states.json: a done story's "merged" and "closed" numbers; while it works, each subtask's entry's "pr" (shadow.ticket() keeps it from the finish entry at "finishing", "over" or "done"). It no longer reads finish.merges().
   Tests first, each seen failing: bin/tickets/tests/test_finish.py: a subtask with no step of its own whose PR opened before the story's last `step pr` is found merged; a "left" subtask whose PR merged gets an entry. bin/tickets/tests/test_states.py: a working ticket Done in the kept read is "left"; a story with every subtask Done and every entry merged or over is "done", its PR numbers kept. bin/tickets/tests/test_mergedend.py: that story's session ends, "delivered". bin/tickets/tests/test_own.py beside test_a_delivered_story_row_says_its_prs_merged (~305): with an empty merge list and the story "done" in states.json with 6 merged, the card says "6 PRs merged", "the delivery is done", all steps done.
   Docs: docs/using/my-prs/README.md:38-41 (when a story leaves My PRs), docs/how-it-works/ticket-states/ (the new row: the diagram test fails until it has its arrow).
   Queued: 2026-10-23 12:57

5. **"Where it is" for a teammate's PR you review: Map › on its card and its Quiet row, the review's own states, its way lit.** *(L · feature)*
   The maintainer, 2026-10-22, on the mockups dev/mockups/review-map/ (review-map.png, width-ab.png; their choices at the bottom of states.md): "by state" (the Done list), "two boxes" (Queued and Your turn), "B but adaptive, not hard set" (the popup's width), "Map › on Quiet rows: yes".
   Today: only a My PRs card has Map › (dashboard/ui/minestrip/minestrip.js:105, stateMap.bind in dashboard/index.html ~1246; GET /api/map in bin/tickets/statemap.py). A teammate's PR you review has no map, and no table keeps its states: turn_of() (dashboard/server.py ~612-631) works the band out again at each read. The `review` table of bin/reviews/passstates.py is one pass only (running, ended, stopped), not the PR's way.
   What you'll see:
   1. "Map ›", a quiet link, on every opened card in the review bands, in its row of links after "What it did ›" (review-map.png panel 1), and on each one-line row in Quiet, after its state word (panel 1, and panel 3 at 520 px). A deep link opens it once through ui/cardfocus/, as `#my-prs/<repo>/<n>/map` does.
   2. It opens the map's popup (one frame, the bug's below), title "Where it is", "<repo> #<n> · by <author>" under it, then one line "3 done · now **Approved** since 11:37: the author merges · 1 to go".
   3. The list, by state, never by round: Done holds each state once, with its count and latest time ("Reviewing now · 5 rounds · nothing outstanding", "Author's turn · 4 times"), its rounds as grey lines under it ("Oct 21 15:58 · full · nothing outstanding", "16:07 · recheck"). Now: one row, amber while it waits, blue while a pass runs, "since <time>" and why ("approved at 10:29 · the author merges"). To go: the way from now to Merged. A tap on a row opens its when, by and why, as on the PR map.
   4. The diagram (width-ab.png, B): the review's own states only, drawn at its own size, its text as now (statedraw's 11.5 px). "Queued" (the app: a free worker, Auto review on) and "Your turn" (you: Review now, Auto review off) are two boxes inside one dashed frame, "Waits for a review" (statedraw Group). A Comments-only review that leaves nothing open sits in Quiet: its own box, "Reviewed, nothing open · comments only · in Quiet", with the moves into it (from Reviewing now) and out of it (as Approved's: a push or a comment, a teammate approves, a check fails or main moved, merged). Lit as the PR map (mapLit.light): done and the way taken green, now amber or blue, to go grey dashed, the rest faint.
   5. The popup is the wider one (B), adaptive: the sheet takes the window's width less the same margin on every side, no fixed 1100 px; list left, diagram right, each scrolling on its own. On a phone (≤560 px) the list alone and "› The diagram" in its fold (review-map.png panels 4 and 5).
   Expected:
   - The table: a new statemachine Table of a reviewed PR in bin/reviews/ (named apart from passstates' `review`), its states and every move that is not "stays" in dev/specs/review-states.md's tables (Draft, Queued, Your turn, Reviewing now, Ready for your approval, Author's turn, Approved, Reviewed with nothing open (Comments only), Not reviewed, Merged, Closed), each row with its sender and words. Its Layout and Group from width_ab.py's B layout plus the Comments-only box. One drawing: core/statedraw.py draws it; core/statecheck.py checks it clean (no overlaps, every row an arrow, every state a box). The mockup's table (width_ab.py, reviewstates.py) is the start, not the source.
   - The history from what is kept already, nothing new stored: events.log and actions.log (opened, pushes, replies, comments, approvals, merged), runs/<repo>/<n>/ (each pass: start, end, full or recheck, its result), background/queue.json (queued now), the review passes' moves in state-machine.log, and GitHub's reviews read at the check. One function turns them, in time order, into moves of the new table (same "When two land together" order as turn_of). A pass whose outcome is not kept (before runs/ shipped) is a round with "outcome not kept". Never a lit state the facts do not show: when history starts after the PR opened, "Kept from <day>" as the PR map.
   - Now equals the card's band (turn_of): a test reads both for the same facts and they agree, so the map and the card never disagree.
   - GET /api/map?review=<repo>#<n> beside answer() in bin/tickets/statemap.py, the rows in the PR map's shape (done, now, toGo, taken, keptFrom, by), so ui/statemap/maprows.js draws them; GET /api/map/diagram?part=review (the bug's part=).
   - The links: the review card's row of links (ui/cardbar/) and prRow.line's Quiet row (dashboard/ui/prrow/prrow.js) get Map ›, data-map="<repo>#<n>" with the kind review; stateMap.bind opens the review map for them.
   Tests first, each seen failing. bin/reviews/tests/: statecheck finds no fault in the table and its layout; every move of review-states.md that is not "stays" has a row (a test lists them); the history of the mockup's case (#127: opened, reviewed 15:58-16:04 comments only, 3 rechecks, approved 10:29, a comment 11:35, recheck 11:36-11:37) gives Done Queued 5 times, Reviewing now 5 rounds, Author's turn 4 times, Now Approved since 11:37, To go Merged; a Comments-only pass with nothing open gives Now "Reviewed, nothing open"; Now equals turn_of's band for 8 sets of facts, one per open state. tests/test_components.py (headless $CHROME, gallery states "a reviewed PR at Approved" and "a Quiet row"): Map › is on an opened review card and on a Quiet one-line row; it opens the sheet; at 1440×900 and at 1920×1080 the sheet's width differs and its margin is the same on all four sides; the diagram's text is 11.5 px; the Queued and Your turn boxes sit inside one frame; Esc closes it and the focus is on Map ›; at 520 px the list alone and the diagram in its fold.
   Order: builds after the bug ""Where it is" opens as a popup over the whole window, counts what the card shows done, and draws only the PR's states." (its frame, its list and the part= diagram) and after "Queued is its own band, and a Comments-only review with nothing open goes to Quiet." (the bands the map's states match). Either not on main when this comes up: move this one place down, say so in queue.log.
   Fits with: "A ticket's Map › opens its own map: the ticket's states only, Reading to Done, in the same popup as a PR's." (the same popup, maprows.js and part=; the adaptive width is the one frame's, so whichever builds second keeps both). "An opened card in the review bands is calmer: one surface, one review line, one row of links." (Map › joins that row after What it did ›; whichever builds second keeps both). "When Auto review comes back on, the PRs it now takes that wait in Your turn are queued at once." and Bugs "What a teammate writes while a review runs gets a recheck, never lost." (moves the table already has; no shared lines).
   Tour (dashboard/ui/tourchapters/tourchapters.js, after "A PR." ~139, writing-std, ≤4-word title, ≤15-word line): a new stop on a review card's Map link, title "Review map." (2 words), line "Map shows where this review stands, who moves it, and what comes next." (13 words); its example opens the gallery's "a reviewed PR at Approved".
   Docs: docs/using/cards/README.md, a new "## Where it is" (the link on cards and Quiet rows, by state, the two boxes, the Comments-only Quiet state, the phone fold); docs/reviews/README.md one line pointing there; a new picture docs/using/cards/cards-map.png, the gallery's "a reviewed PR at Approved" in the popup, by docs/development/make-screenshots.sh (Spring Night).
   DECISIONS: "A card's Map opens "Where it is"…" has its Then (2026-10-22) line already; add the table's file once built. CHANGELOG **Added**.
   Confirmed: the maintainer, 2026-10-22: "by state", "two boxes", "B but adaptive, not hard set", "Map › on Quiet rows: yes"; the Comments-only Quiet state from dev/specs/review-states.md "Settled" 1 ("yes").
   Queued: 2026-10-22 14:32

6. **A ticket's own card on My PRs has a soft wash in its theme's own colours; a PR card keeps the plain surface.** *(S · polish)*
   The maintainer, 2026-10-23: "can we have a special tint for stories that are not pure prs?"; on the first round "I don't like teal and the gradient is too short, light theme is almost invisible, also could be theme dependent colors"; then "yes" to dev/mockups/ticket-wash/ticket-card-wash-themes.png (every theme; each cell a no-PR card open, the same folded, then a folded PR card).
   Which cards: a ticket's own card, ui/groupcard/ (`.tgcard`: a ticket with no PR yet, or a story's card that groups its PRs). Never a PR card (ui/minecard/, a one-PR ticket's card too), never a plain group (`.tgroup` with no card), not My tickets' cards.
   Today: dashboard/ui/groupcard/groupcard.css:7-8, `.tgcard { … background: color-mix(in srgb, var(--text) 4%, transparent) }`.
   Fix, tokens only: a new token `--surface-ticket` in every colour block of dashboard/ui/tokens.css, built only from that theme's own tokens; `.tgcard` takes `background: var(--surface-ticket)`. Flat, no border, no shadow. The wash runs across the whole card: strongest at the top-left, a third of that at the right edge, over the plain --panel (the 4 % text lift goes). Each value is `linear-gradient(110deg, color-mix(in srgb, var(<first>) <n>%, var(--panel)), color-mix(in srgb, var(<second>) <m>%, var(--panel)))`, as drawn:
   - Light (`:root`): --blue 14% → --blue 4.7%
   - Dark (`:root[data-theme="dark"]` and Auto's dark copy, kept equal): --blue 12% → --blue 4%
   - GitHub Light: --blue 9% → --focus 3%
   - GitHub Dark: --blue 14% → --focus 4.7%
   - Ocean Breeze: --blue 14% → --focus 4.7%
   - Cosmic: --blue 16% → --merged 5.3%
   - Steampunk: --blue 9% (its brass) → --amber 3%
   - Spring: --hl 14% → --green 4.7%
   - Spring Night: --focus 14% → --green 4.7%
   Each strength is the strongest (up to 14 % light, 16 % dark) that keeps the card's title, text, muted text, links and owner words at 4.5:1 on the wash's strongest spot. The mockup's lowest: Light 5.09 (muted), Dark 4.61 (muted), GitHub Light 4.57 (link), GitHub Dark 4.57 (link), Ocean Breeze 4.83 (link), Cosmic 5.13 (muted), Steampunk 4.61 (link), Spring 4.81 (link), Spring Night 4.56 (muted).
   Test first, seen failing (tests/test_pages.py's token tests, no browser): test_every_theme_has_every_token_and_both_darks_match fails until every block has --surface-ticket; a new check per theme: the first stop (its hue mixed into --panel at its %, mixed from the hexes) keeps --title, --text, --muted, --blue and the owner words (--blue 62 % into --text) at 4.5:1 or more.
   Docs: docs/using/my-prs/README.md, "### A ticket in progress" (line 44): one sentence, "Its card has a soft wash of your theme's colour, so a ticket stands apart from its PRs' cards."; retake docs/using/my-prs/my-prs-tickets.png. docs/using/themes/themes.png shows no ticket card: no retake. Tour: no new stop.
   Fits with: Bugs "A ticket with no PR yet: its Read to PR steps sit on its card's surface…" (the same card: its .tgrail and its fold; whichever builds second keeps both, the steps then sit on the wash). Queue "My PRs keeps a gap under its last row…" and inbox "An opened PR card has room above its title row…" (other rules in the same files).
   Confirmed: the maintainer, 2026-10-23, "yes" to dev/mockups/ticket-wash/ticket-card-wash-themes.png, after "no teal", "the gradient is too short" and "theme dependent colors".
   Queued: 2026-10-23 14:16

7. **My tickets: a sprint heading has room under it.** *(S · polish)*
   The maintainer, 2026-10-23, v1.245.0 (a screenshot: "Sportsbo Sprint 21 · ends Tue 27 Oct · 6" with API-4822's opened card right under it). Was "…, and Map › sits right after On My PRs ›": its Map part moved into "My PRs and My tickets jump to each other with a button" (DECISIONS, 2026-10-23), which places the buttons anew.
   Where: My tickets, a sprint heading over an opened row.
   Cause: dashboard/ui/mytickets/mytickets.css:62 `.tgroup` has 4 px under the heading; an opened row (.tkrow.open, :31) starts the card's surface at its top edge, so the surface touches the heading.
   Fix, tokens only: mytickets.css `.band.tickets > .tgroup:not(.fold) { padding-bottom: var(--space-s) }` (8 px, the surface's own side inset; scoped: My PRs' groups share .tgroup).
   Check it on the running app in Dark and GitHub Light; no page test (page tests parked).
   Docs: none; my-tickets.png needs no new shot (its sample has no heading over an opened row).
   Confirmed: the maintainer, 2026-10-23, "ok" to the before/after picture.
   Queued: 2026-10-23 16:49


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
