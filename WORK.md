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

Next: A My PRs card is calmer, part 3: the Not ready fold
Next bug: none

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- Questions for others: a question leaves the list once the session read its answer, or stays until its ticket is Done?
- New ticket on a phone: a full-height sheet with a × (picture dev/mockups/new-ticket-phone/phone-sheet.png). Yes?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **Start with no clue looks at the linked tickets' merged PRs and the code names the ticket uses before taking the first repo.** *(S · bug)*
   The session "API-4822 · Implementing", 2026-10-23: API-4822 has no [tag], no component and no parent PRs, so Start took the first watched repo. Its text names the table `order_legs` and its columns `event_name`, `selection_name`, `market_type_code`; only orders holds `order_legs` (a migration, `OrderLegsJpaEntity`). Its epic API-4688 links API-3838, merged as orders #155.
   Where: bin/tickets/pick.py:97-100 (`pick()`: after `by_file` it falls back to `watched[0]`, FIRST); callers start.py:187, mysession.py:134, subtasks.py:122. The row (bin/tickets/search.py:143 `row()`) keeps only blockedBy and dependsOn of the links.
   Fix: two clues after `by_file`, before FIRST, only with two or more watched repos; a search that fails is no clue.
   1. Merged PRs of the parent and the linked tickets: the row keeps every linked key; `gh search prs <KEY> --merged` over the watched repos; the repo with the most picks it ("API-3838 merged in orders").
   2. Code names in the title and description (snake_case, CamelCase, a path such as /orders/{id}; plain text shapes, no language parsing: dev/memory/tech-agnostic.md): `gh search code` in each watched repo (the clones are blobless, so `git grep` would fetch every file); the repo with the most names found picks it ("orders holds order_legs"); a tie is no clue.
   Both reach pick() as functions, as `files` does, so the tests stay offline.
   Test first, seen failing (bin/tickets/tests/test_start.py, class Pick): watched ["billing", "orders"]; a ticket with no tag, no component, no parent PRs, its description naming `order_legs` and the three columns; a fake search where only orders holds `order_legs`: pick gives orders, not (billing, FIRST). Then a link to a ticket merged in orders, no code hits: orders again.
   Docs: pick.py's docstring and docs/using/README.md:131 name the two clues.
   Queued: 2026-10-23 12:14

2. **A running review's step title shows once: its light sweep sits on the words, not above them.** *(S · bug)*
   The maintainer, 2026-10-23 ~11:55, v1.244.2/v1.245.0: "something is not right here" (a screenshot: "Reading the code" drawn twice, a faded blue copy a few px above the white one, overlapping; under it the bar, "Next check · seen 11:53", "Queue · waited 0 s", "Get c… 78b6…").
   Where: an opened others' card in Reviewing now (`.card.revcard`, dashboard/index.html:1084 `lockHtml`).
   Cause: dashboard/ui/reviewline/reviewline.css:18 `.card.revcard .lockbox > .prow + *` gives the first part after the row, the `.bigstep`, `padding-top: 12px`; the sweep (dashboard/ui/reviewrail/reviewrail.css:19 `.sweep`, :24 its `::before` copy of the words) is `position: absolute; inset: 0`, so it starts at the padding edge, 12 px above the text (22 px font: they overlap).
   Not the redraw: ui/inplace/ patches the text and `data-words` of the one `.bigstep`.
   Fix: reviewrail.css, the general way: the sweep follows the step's own padding (`.bigstep .sweep { padding: inherit }`, its `::before` in flow: `position: relative; display: block`), so any padding moves the copy with the words.
   Check in a shot (dev/pictures/mock.py): an opened revcard and a My PRs row (ui/minerow/) mid-sweep, the copy exactly on the words, every theme. No page test (page tests parked).
   Queued: 2026-10-23 12:14

3. **A background review may grep its own folder: its folders include it, as a short pass's do.** A public background review is refused a grep of a file in its own folder (~/.pr-watch/background/<name>/), because only the checkout, tickets_dir, the skills and its Claude project folder are its folders. *(S · bug)*
   Error 494230d15a15 (2026-10-23 09:02:20Z, v1.245.0, warning, background reviews): "Background review of team-repo #134: a step was refused: grep -n -i -A3 "24 hours\|24h\|fires\|Given\|alert" ~/.pr-watch/background/pr-watch-team-repo-134/API-4100.xml" (https://github.….com/team-repo-team-repo/team-repo-team-repo/pull/134). The session went on without it.
   Cause: bin/reviews/launch.py start() gives a public review `projectfolder.flags(where)` + `top.review_flags(config)` (bin/reviewtools.py launch_flags(): records_folder() adds tickets_dir and ~/.claude/skills only). The own folder (`records.home(config, name)`) is written to (Edit and rm rules in allowed_tools()) but never added with --add-dir, so don't-ask mode refuses a Bash grep there. Short passes add it (bin/shortpasses/shortpass.py folder_flags()).
   Fix: add `["--add-dir", own]` for the public review too (launch.py, next to projectfolder.flags(where)), read only as now. Test: in bin/reviews tests, a public review's launch flags hold `--add-dir <own>`.
   Queued: 2026-10-23 12:14

4. **A session PR Watch starts again never stops at "Do you trust this folder?", and a fix session that ended says so on its card.** *(S · bug)*
   The maintainer, 2026-10-23, v1.245.0 (screenshot of team-repo #121, API-4951): the card said "API-4951 · Fixing #121 is fixing "Retry count is off by one" › Open terminal", Fix "0 of 1 · on it 19 h", while that session had not run since 22:22Z; f2's new PR description was never posted.
   What happened: the state folder moved to ~/.pr-watch on 2026-10-22 ~21:58Z; Claude Code's trust in ~/.claude.json stayed under the old paths. At 22:22Z bin/claudeupdate.py restarted the fix session of #121 and the ticket sessions of API-4951 and API-4664 on Claude Code 2.1.309 in their new folders: each window stopped at "Is this a project you trust?". At 22:25Z bin/ticketsession.py saw #121's session gone ("ended; its PRs' cards ask which session is told next"), but the card kept "is fixing … on it".
   Cause 1: bin/devhands.py:246 launch() never calls background.trust(config, where); only worktree() and at_main() do. So a resume (claudeupdate.py:58 and :82, ticketstart.py:330) in a folder not yet trusted waits for an answer nobody gives.
   Cause 2: bin/devstart.py:368 turns the "ended" line (LOST_LINE, :354) back into "started" while the tmux window is up (tmux.alive()). A window stuck at a prompt is up, so the card hides the ended question and its "Start a new fix session" (dashboard/ui/telling/telling.js moves()).
   Fix 1: launch() calls background.trust(config, where) before tmux new-session, for every start and resume.
   Fix 2: devstart.card() keeps "ended" when the session that ended is the fix session itself (the ticket's record in ticketsessions.json has kept["session"]). The story's session ending still keeps the fix session's line (the #108 case of 2026-10-20).
   Tests first, each seen failing: tests/test_devstart.py: a launch with resume=True marks `where` trusted (a temp CLAUDE_CONFIG_DIR); card() with "ended" for its own session while its window lives says "ended"; the existing test_a_fix_session_that_lives_stays_on_the_card_whatever_the_ticket_session_line_says still passes.
   Workaround used 2026-10-23 09:12Z: "Start a new fix session" for #121 (the card's move, posted as thread-tell do=start, since the card hid it). API-4951 · Implementing and API-4664's session still wait at the trust question in their windows.
   Queued: 2026-10-23 12:14

5. **A ticket's session restarted on a new Claude Code keeps its story's subtasks in its guard.** *(S · bug)*
   actions.log, 2026-10-22 22:22:57Z and 22:22:58Z, v1.244.1: "API-4664: its session's guard holds API-4664 only: Jira did not list its subtasks ('Hands' object has no attribute 'subtasks')", the same for API-4951. Jira was fine: it is a code error.
   Cause: bin/claudeupdate.py:105 `hands = hands or devhands.Hands()`. ticket_turn() → restart_ticket() → ticketstart.limits_of() (claudeupdate.py:79) → story_subtasks() calls hands.subtasks(), which only ticketstart.Hands has (bin/ticketstart.py:87-93). The AttributeError is caught at ticketstart.py:197-202 and logged as Jira's.
   What it means: the restarted session's guard holds the ticket's own key only, so it may not push a subtask's branch or comment on a subtask.
   Fix: claudeupdate.py:105 `hands = hands or ticketstart.Hands()` (a devhands.Hands: the fix sessions' restart works as before).
   Test first, seen failing: tests/test_claudeupdate.py: turn() with no hands given restarts a ticket session whose limits hold the story's subtasks (tickets.subtasks_of patched), and actions.log has no "did not list its subtasks" line.
   Queued: 2026-10-23 12:14

6. **A plan card in a ticket's chat offers Build it only while its plan waits for it.** *(S · bug)*
   The maintainer's screenshot, 2026-10-23, v1.245.0: API-4951's Chat row (its draft PR #121 open since 2026-10-22) shows in red "Its plan is not waiting for Build it".
   Cause: the plan card keeps its Build it button for good: bin/ticketchat/spec.py:66 gives every "plan" message the button, and dashboard/ui/chat/chatmessage.js:60 draws it on each card, old or new. The thread (chats/862d71df) is plan 08:57, status "Building: the plan is approved." 09:00, pr-ready 09:37. A press now gets the 409 of bin/tickets/start.py:247, shown as the red note (dashboard/ui/ticketchat/ticketchat.js:31), which stays until the page reloads.
   Fix: the chat part draws a card's buttons only while the card waits, by the rule the closed row already uses (bin/ticketchat/summary.py:16 line_of(): no message of yours and no "status" or "pr-ready" after it). The spec names those kinds next to its buttons, so ui/chat/ stays general.
   Check in a shot (dev/pictures/mock.py): a ticket chat with plan, status and pr-ready shows the plan card with no Build it; one with only the plan shows it. No page test (page tests parked).
   Queued: 2026-10-23 12:14

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **My tickets' flow gets a third switch, Fully automatic, after Build: every ticket's default, and a ticket's own switch wins.** *(M · feature)*
   The maintainer, 2026-10-23, on the strip "Plan ── Build ── then My PRs: Review, Fix, Push, Merge": "add a global fully automatic toggle here, after build connected to it". Look: dev/mockups/fullauto-strip/fullauto-strip.png (copy it there on the yes).
   Where: ui/mineflow/mineflow.js:18 TICKETS gets {key "full", action "ticket-full", name "Fully automatic", help "ticket_full"}; Build's line runs to it (green when both on, else dashed). Never greyed: it also acts on tickets you Start and plans you Build it by hand. The tail's "stops at" chain counts it: Plan, Build, Fully automatic, then Review to Merge.
   Rule (DECISIONS "Settings resolve per repo and author": a switch is the lowest rule of its kind): `tickets.auto_full` (bin/tickets/flow.py DEFAULTS, off) is every ticket's default. A ticket follows it until you set it otherwise: a pick in Start's dialog unlike the switch, or its card's Flow switch. Then its own wins, on or off. A flip of the top switch flips the tickets that follow it, and their open PRs, as bin/tickets/autoswitch.py flip() does.
   It replaces startmode.json (bin/tickets/automode.py last(), remember()): Start's dialog opens on the switch, Plan's starts take it. On update the switch takes startmode.json's last pick, then the file goes; records started before keep their `full` as their own.
   Same switch in Settings › Automation, Your tickets (ui/automation/automation.js FIELDS), `pr-watch-ctl.sh set-ticket-full` and ticket-full (bin/settings/switches.py, a settings.log line), its "?" words (bin/settings/switchhelp.py, as in the mockup). The card's line (bin/tickets/card.py PRS_LINE): "Follows the switch at the top of My tickets until you set it here."
   CSS, ui/mineflow/mineflow.css:44: the words span two step columns whatever the count (`.tkflow > .flowtail { grid-column: span 2 }`); from 268 to 559 px they go under the steps, padding-top var(--space-m). No new tokens.
   Tour: the stop "#prs .tkflow" (ui/tourchapters/tourchapters.js:139): "Plan and Build run by themselves while on; Fully automatic fixes and pushes their PRs." Its example draws three steps.
   Docs: docs/using/README.md (the flow, ~line 158; Start's dialog, ~line 126) and docs/configuration/automation/README.md ("### Fully automatic", key `tickets.auto_full`, default false); picture docs/using/my-tickets.png retaken.
   Check: a shot (dev/pictures/mock.py) at 1180 and 390 px, every theme. Tests as plain functions: the default, follow versus own, the flip reaching only followers. No page test (page tests parked).
   Confirmed: the maintainer, 2026-10-23, "ok" to the mockup and to Start opening on the switch.
   Queued: 2026-10-23 12:46
2. **A My PRs card is calmer: one card per one-PR ticket, the steps under the title, and one "Not ready · N left before merge" fold that lists only what is not green.** *(L · feature)* Why: a colleague who saw the app for the first time said the PR cards feel crowded; the maintainer saw a wide unused left gutter (the ticket card's 96 px "PRs" column). Spec: dev/specs/card-redesign.md (every round the maintainer settled, the rows' table, the DECISIONS text). Pictures: dev/specs/card-redesign-now.png (today), dev/specs/card-redesign-accepted.png (build to it; CSS values in dev/mockups/card-redesign/a6.html), dev/specs/review-row-accepted-1100.png, -1100-open.png, -520.png and -520-open.png (the Review row, round 10), dev/specs/side-chat-accepted.png (the side chat, round 12). Where the spec's words and the picture differ, the words win: no step bar on a closed card, the fold's chevron amber, the Review row in place of A6's "Review, chat and plan", no "Chat, plan and settled" fold (round 12), no "· 1 partly" in the Review row's count, and "Ask ›" always shown, muted, in the opened Review (side-chat-accepted.png hides it at rest).
   Expected: closed, a card is its title row and one status line, "Not ready · 3 left before merge" ("Not ready" amber, the chevron amber: the one exception to blue folds) or "Ready to merge · all clear" in green with nothing to open. Opened: the title, one step bar (Built, Review, Fix, Push, Merge), the fold, then the Review row, then the bar (Auto-fix, Auto-push, Chat, Review now, ⋯). The Review row: "Review", the criteria count as the dropdown that opens the review ("AC 8 of 10 met · 1 out of scope ⌄"), "What it did ›" at the right (the steps panel, as today). The count says only met and out of scope, never partly or missed (each is already a row in the fold), and stays one line: at 520 px it fits; narrower, "What it did ›" moves into the opened review. Opened: the summary, then two lines per criterion (its words; the file name:line in blue and the test name, muted, cut at the line's end; the full path and test name on hover), its verdict at the right, then the out-of-scope and source lines, then "Settled · N" as its last closed fold (round 12). The fold lists only what is not green, one row each, who acts in one right column (a session's name is its menu: Switch to / Tell again / Stop telling / Start a new fix session; GitHub; a teammate; You), then one muted line naming the green points ("Review, comments, waits, questions, your call: clear"), then "2 optional checks failed · 7 passed" as a fold. Gone: the state sentence, the 8-row checklist, "Open · N that block", the named parts, the "PRs" column. Each thing once. A finding shows its severity by its shape; the tooltip says "Critical: the review found a real fault". A change handed with a finding shows only in its details: "Asked by <session>, with this fix: <text>"; one with no finding is its own row, "asked by <session>". A story with several subtask PRs stays grouped. My PRs only: other bands' cards, My tickets and the menu-bar panel stay.
   The maintainer: "Not ready" followed by one thing it waits for wrongly suggests it'll be ready after that one thing.
   Also settled, 2026-10-22 (the ticket card round; a delivered story's card on My PRs): one rounded surface, no inner box, no inset; the title row and the parts share it. The step bar has no darker rounded box inside the card (today .mstrip's 3 % background and 10 px corners, ui/minestrip/minestrip.css:11-12): it sits on the card's own surface, set apart by spacing only. No label column anywhere on the card: today's "Chat" and "Plan" rows (a label at the left, the content to its right) become small headings over full-width content, or fold rows, as on the ticket card (round 12 then drops both rows from the PR card). Links in normal weight, never bold; Open terminal and Stop, wherever the card shows them as links (a ticket with no PR keeps its bar), are quiet links: Stop not pink at rest, red only on hover, and it still asks first. Every text on the card passes WCAG 4.5:1 against its surface in every theme, muted grey too (today "Ask its session", "done" under the steps and the Chat and Plan labels read as disabled). Every fold's chevron keeps its exact x and y open and closed (the bug "A fold's chevron stays where it is when the fold opens."; if it ships first, this keeps it).
   Settled 2026-10-22: no Open in Jira on the card, not in the ⋯ menu and not on a no-PR ticket's bar: the ticket key link already opens Jira (the ticket card's round 4: none anywhere). The ⋯ menu takes Copy all as prompt, today's ⋯ items and the ticket card's Open terminal and Stop.
   Settled 2026-10-22, the page uses a wide window (spec "The page's width", round 11): #page takes the window's width up to a new token `--page-max: 1600px` in dashboard/ui/tokens.css (today a fixed 1240 px, dashboard/ui/shell/shell.css:5), so cards get up to about 1,100 px, room for the title row on one line; text that wraps (the review's summary, a criterion's words, a finding's details and replies, the plan, the chat's thread, today 600 px in ui/chat/) stops at a second token `--measure: 75ch`; one-line rows keep the full width, their right column at the card's right edge. Up to 1240 px nothing changes; every tab widens (My tickets gives it to its rows' title column), the sheets do not. A Settled row stays one line at every width: its words cut with "…", "done" or "pushed" and › on the row's line (dev/mockups/review-row/fold-open.png wraps them at 520 px).
   Settled 2026-10-22, the side chat (spec "The side chat", round 12): the ticket's chat (ui/ticketchat/ on ui/chat/) opens beside the card, never in it. A Chat button in the bar before Review now, a blue dot for session messages you have not seen (the seen mark kept with the chat in <state_dir>/chats/<id>/, not only in the page), the icon alone under 620 px with "Chat" as tooltip and aria-label. "Ask ›" on each row you read (each criterion of the opened Review, always shown muted and blue on hover or focus; the fold's finding, comment, You and session rows on hover or focus, on touch once opened) opens it with the row quoted at the top of the draft (head, words, ×), the focus in the box; the quote goes with the message. From 820 px up the chat takes the side column's place (Review queue, Repos, Recent hide while open), sticks under the header, and the card keeps its width and place; narrower, a bottom sheet over the lower half with the asked row just above it. ×, Esc or Chat again closes it, the focus back where it came from; one chat at a time, each draft kept. The "Chat, plan and settled" fold is gone: Settled is the opened Review's last fold "Settled · N"; Plan leaves the PR card ("What it did ›" and the ticket card show it).
   Built in 5 parts: 1 the layout without the side chat, 2 the side chat (spec round 12 and part 1's side-chat lines, its seen mark kept in the chat's folder), 3 the fold (spec part 2, writes the DECISIONS entry), 4 findings and pictures (spec part 3), 5 Ask › (spec part 4). Part 1, the layout: no "PRs" column (dashboard/ui/groupcard/), one card for a one-PR ticket, the step bar under the title (opened only, Built heads it) with no box of its own, no label column and no Chat or Plan row, links in normal weight and the quiet Stop, every fold's chevron in place open and closed, the Review row with "Settled · N" at the opened review's bottom, the bar with Chat and its ⋯ (no Open in Jira), the side chat without Ask › (the button, its dot, the pane, the sheet), the page's width and the one-line Settled row. Part 2, the fold: rows from bin/myprs/ready.py's points not green, owners, the green line, the optional checks' fold; out go ui/mineready/'s checklist, ui/minemove/'s sentence, ui/mineopen/'s head and groups, ui/mineparts/' Waits, Branch, Sessions and Merge; the DECISIONS entries (written in the spec). Part 3: the severity shape and tooltip, a handed change's finding (bin/handed/store.py gets an optional finding id), the contrast pass (every text 4.5:1 on its surface, every theme), the pictures re-shot. Part 4, after part 2: Ask › on the rows and the quote in the draft.
   Part 1 built 2026-10-23: the layout (one card per one-PR ticket, Built first, the Review row with Settled, the page's width; no side chat). Left for later parts: the closed card's status line, the fold, the contrast pass, new pictures.
   Part 2 built 2026-10-23: the side chat (a Chat button in the bar with a dot for new messages, the chat beside the card or as a bottom sheet under 820 px, the seen mark kept in the chat's folder). Left for later parts: the fold, findings and pictures, Ask ›.
   Order: builds after part 1 of the bug "Your scroll stays yours: redraws update cards in place.", which moves the card render out of dashboard/index.html into a module under dashboard/ui/ and updates cards in place: this builds on that module, so the render is rebuilt once. Not on main when this comes up: move this one place down, say so in queue.log, never rebuild the render in index.html. "A My PRs card's steps have a Map link…": "Map ›" goes on the moved step bar, whichever builds second. "The light themes get values of their own…": whichever builds second keeps both. The Docs sweep item's My PRs and tour lines are moot after part 2. Shipped and kept: the breathing active step (ui/minestrip/), One row per PR in the Review queue, My PRs grouped by ticket. The bug "test_components…test_an_opened_card_is_in_named_parts_on_its_own_surface_with_a_caret" tests the parts this removes: part 2 rewrites it to the new shape.
   Tests first per part, each seen failing (tests/test_components.py, headless $CHROME): a one-PR ticket draws one title and no "PRs" label; the closed card is two lines; "Not ready · N left before merge" counts only non-green points (a critical finding, a running required check, no approval: 3); a green PR with its approval shows "Ready to merge · all clear" and opens nothing; nothing appears twice (a finding on AC 9 draws no criteria row, a running required check no Checks line, a failed optional check only in its fold); a critical finding's row has no "critical" word and its mark's tooltip and aria-label say it; a change handed with finding f1 shows only in f1's details; the step bar's computed background is transparent and has no corners of its own; no row on the card has a label column, and the PR card has no Chat row and no Plan; every link's font-weight is normal and Stop is not red at rest; no "Open in Jira" in the ⋯ menu or anywhere on the card, and the key link opens the ticket in Jira; the Review row reads "Review", the count, "What it did ›", and a PR with AC 9 partly and one out of scope says "AC 8 of 10 met · 1 out of scope" on one line at 520 px; a click on the count opens the summary and each criterion in two lines, the file's name:line with its full path in the title; no "Chat, plan and settled" fold, the opened Review ends with a closed "Settled · N"; the bar reads Auto-fix, Auto-push, Chat, Review now, ⋯, Chat icon only at 520 px with aria-label "Chat"; the dot shows for a newer session message and goes when the chat is opened at its end, a reload keeps it; at 1280 and 1600 px Chat opens the pane in the side column's place (its left the side column's left less the gap, ±1 px), the side column hidden, the card's width and its rows' tops unchanged (±0.5 px); at 520 px a bottom sheet at most half the window; Esc closes it with the focus on Chat; another card's Chat switches the pane and the first draft comes back; part 4: each criterion shows "Ask ›" at rest, muted, contrast at least 4.5:1, the row's height unchanged, blue on hover and focus; a fold row's Ask › only on hover or focus; Enter on AC 9's opens the chat with the quote "AC 9 · RetentionJob.java:117" and its words, focus in the box, × removes it; at 520 px AC 9's bottom above the sheet's top; a sent message carries the quote as its first lines; each fold's chevron has the same x and y (±0.5 px) open and closed; at a 1400 px window #page is 1400 px wide, at 1800 px 1600 px and centred, at 1240 px and under every card as wide as before, the summary and a plan line no wider than --measure; at 520 px a Settled row's "done" on its words' line; every text class on the card has a computed contrast of at least 4.5:1 against its surface in every theme.
   Tour (dashboard/ui/tourchapters/, each stop ≤4-word title, ≤15-word line, writing-std): "Grouped by ticket.", "A ticket's chat." (on the bar's Chat button: "Opens the ticket's chat beside the card. A dot means new messages."), "Review." (on the Review row's count: "How many criteria are met. Click for each, with its file."), "A PR of yours.", "Where it stands.", "Ready or not." becomes "Not ready.", "More actions." change; "Whose move.", "Open.", "Who has it.", "Settled.", "Its parts.", "Sessions." go; "All clear." and "Optional checks." are new, and in part 4 "Ask about it." on a criterion's Ask ›: "Ask the ticket's session about this row. Your draft quotes it." Docs: docs/using/my-prs/README.md (the ticket card and "A card"), docs/using/how-do-i/README.md, docs/using/tour/README.md, docs/using/phone/README.md (the chat as a bottom sheet), bin/handed/README.md; pictures re-shot with docs/development/make-screenshots.sh at their sizes: docs/using/my-prs/my-prs.png, docs/using/my-prs/my-prs-tickets.png, docs/using/phone/phone.png and docs/using/tour/tour.png where they show a My PRs card, and in part 4 a new docs/using/my-prs/my-prs-chat.png (1600 px, the chat beside the card with a quote in the draft).
   For the dev session, not the build: dev/memory/card-structure.md's "one sentence first" line gets the new shape once part 2 ships (its words in the spec).
   Confirmed: the maintainer, 2026-10-22: "yes, queue it", after choosing each round on dev/specs/card-redesign-accepted.png (mockup A6); and 2026-10-22, the maintainer's approval of the "Also settled" line (no inner box, no label column, quiet links, the contrast pass, the chevron in place); and 2026-10-22, "yes" to dropping Open in Jira from the ⋯ menu (the ticket key link already opens Jira); and 2026-10-22, the Review row: "I like it btw, compare.png 3" (panel 3 of dev/mockups/review-row/compare.png); and 2026-10-22, "wide window: yes"; and 2026-10-22, "I want a beautiful chat button on the PR card not hidden in a spoiler", then "yes" to dev/specs/side-chat-accepted.png with Ask always shown faint.
   Queued: 2026-10-22 01:49
3. **The check interval dropdown holds only the value; "between checks" sits beside it.** *(S · polish)*
   The maintainer, 2026-10-23: the header's picker reads "1m between checks ⌄" inside the button. It becomes `[ 1m ⌄ ]  between checks`: the button holds only the value, and "between checks" is plain text next to it that never changes with the pick.
   - Where: dashboard/index.html renderPresets() (~945, `words` puts gapText() + CHEVRON in #everyBtn): the button gets the bare value ("1m", "30s", "2h", "manual", the menu's short() form, ui/pickmenu/pickmenu.js:7). Add a plain span after the button in .every (dashboard/ui/shell/shell.js:43), muted text, not clickable.
   - CSS index.html ~24-34: #everyBtn drops its fixed 180 px for a width that fits the widest value ("manual"), so the words beside it never jump; chevron stays at its right edge.
   - Manual: the words beside it hide ("manual between checks" reads wrong). The night tint stays on the button.
   - Hover and aria-label stay as they are ("Checks PRs, 1m between checks; click to change").
   - The menu's options already read bare values (manual 1m 5m 15m 30m 1h): no change.
   - The menu-bar panel stays as it is: frozen (specs/panel-combined-accepted.png), its picker joined to Check now.
   - No plugin holds this setting: the code stays in the dashboard. No page test (DECISIONS: page tests parked). tests/test_docs.py:90 pins "1m between checks" for everyBtn: keep those words in the docs line.
   - Docs: docs/using/header/README.md:60 ("The **1m between checks** in the header": say the button holds the value, the words sit beside it); re-shoot docs/using/header/header.png with docs/development/make-screenshots.sh. TOUR stops at #everyBtn (ui/tourchapters/tourchapters.js:124, ui/tourmenubar/tourmenubar.js:43) still fit: no change.
   Overlap: none queued (checked origin/main WORK.md, dev/inbox, dev/queue). Follows "The check interval reads '1m between checks'" (shipped).
   Confirmed: the maintainer, 2026-10-23: "yes".
   Queued: 2026-10-23 12:14
4. **Steampunk's brass line under the header keeps the tabs clear of it, as Ocean's band does.** *(S · polish)*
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
5. **My tickets: a sprint heading has room under it, and Map › sits right after On My PRs ›.** *(S · polish)*
   The maintainer, 2026-10-23, v1.245.0 (a screenshot: "Sportsbo Sprint 21 · ends Tue 27 Oct · 6" with API-4822's opened card right under it; "On My PRs ›" at the left, "Map ›" alone at the far right of the same row).
   Where: My tickets, an opened ticket card (ui/ticketcard/), a story's Subtasks line (ui/ticketsubs/), a subtask's detail.
   Cause 1: dashboard/ui/mytickets/mytickets.css:62 `.tgroup` has 4 px under the heading; an opened row (.tkrow.open, :31) starts the card's surface at its top edge, so the surface touches the heading.
   Cause 2: dashboard/ui/ticketcard/ticketcard.css:16 `.tkmap { margin-left: auto }` pushes Map › to the far right; Map › is a button.linkbtn, bolder (550) than the link beside it. A story shows Map › alone on that row (ticketcard.js:70), and On My PRs › in the Subtasks line (ticketsubs.js:62). In a subtask's detail (ticketsubs.js:53) Map › is glued to "PR #201 on My PRs ›".
   Fix, tokens only: mytickets.css `.band.tickets > .tgroup:not(.fold) { padding-bottom: var(--space-s) }` (8 px, the surface's own side inset; scoped: My PRs' groups share .tgroup). ticketcard.css `.tkhead` gets `gap: var(--space-m)`; `.tkmap` loses `margin-left: auto`, takes `font-weight: inherit`. ticketsubs.css `.s2d .tkonprs + .tkmap { margin-left: var(--space-m) }`. A story: the card's head row only when it has no subtasks; Map › goes in the Subtasks line, "… · On My PRs › · Map ›".
   Not changed: a My PRs card's Map › stays at the top right of its steps (its own decision).
   Picture: /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/e704f093-ed7e-40f5-b596-2dc08e8d62e4/scratchpad/tkfix/mytickets-map-spacing-before-after.png. Check it on the running app in Dark and GitHub Light; no page test (page tests parked).
   Docs: docs/using/README.md:46 "**Map ›** at the top right" becomes "next to **On My PRs ›**, in a story's Subtasks line". my-tickets.png needs no new shot (its sample has no Map and no heading). Tour stop "Ticket map." (tourchapters.js:163) keeps working. DECISIONS: one line on the ticket map's decision: Map › sits right after On My PRs ›.
   Confirmed: the maintainer, 2026-10-23, "ok" to the before/after picture.
   Queued: 2026-10-23 12:14
6. **"Where it is" for a teammate's PR you review: Map › on its card and its Quiet row, the review's own states, its way lit.** *(L · feature)*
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
