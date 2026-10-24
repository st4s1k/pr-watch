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

Next: The chat is bubbles, Telegram style: mine at the right, the time inside, Copy · Quote on hover and right-click.
Next bug: none

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- Questions for others: a question leaves the list once the session read its answer, or stays until its ticket is Done?
- New ticket on a phone: a full-height sheet with a × (picture dev/mockups/new-ticket-phone/phone-sheet.png). Yes?
- **test_harness fails on v1.236.1: 3 tests.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-harness-fails-on-v1-236-1-3-tests` (4b5132d). Its text: `dev/parked/test-harness-fails-on-v1-236-1-3-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-implementready-opensready-test-the-skill-cr` (fd6af22). Its text: `dev/parked/test-implementready-opensready-test-the-skill-cr.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_kit fails on v1.236.1: 2 tests.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-kit-fails-on-v1-236-1-2-tests` (79783ce). Its text: `dev/parked/test-kit-fails-on-v1-236-1-2-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_mytickets fails on v1.244.0: 4 tests.** Parked by the queue runner on 2026-10-25 01:44: a page test: page tests are parked as a whole until the app is in maintenance (DECISIONS, 2026-10-23); nothing was built. Its text: `dev/parked/test-mytickets-fails-on-v1-244-0-4-tests.item` (into `dev/inbox/tests/` with a position puts it back).

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **Stages opens from a ticket row's "…" menu and from its own button for every ticket that has Stages, whatever steps were kept for it.** *(S · bug)*
   The maintainer, 2026-10-25, a screenshot of a ticket row's "…" menu on My tickets: "clicking stages here doesn't open stages".
   Where: v1.253.5 (79eec6693, "A Stages map whose history starts late says so…"): bin/tickets/statemap.py ticket(), the "taken" line: `zip(chain, chain[1:] + [moves[0]["to"]])` is read even when `earlier` is empty, so a ticket kept with a state and no moves (7 of the 13 kept tickets on this Mac: API-4815..4819, 4900, 4953) raises IndexError and GET /api/map?ticket= fails. The page (ui/statemap/statemap.js show()) catches it and draws no map. The "…" menu is fine: ui/mytickets/mytickets.js menu() clicks the row's Stages button, ui/ticketmenu/ opens it, and the popup opens with a working answer (checked in the real tab at 640 and 1100 px). Not the 02:06 release (ea3f1a32d, ui/statemap/mapzoom.js): its popup opens and draws.
   Fix: whatever the cause, every ticket row that shows Stages (its own button wide, the "…" menu narrow) opens a map by mouse and keyboard, also when the ticket has no moves kept: it shows where it is now and what is to go, and says nothing was recorded before. A map that cannot be read says so in the popup. No second copy of the logic: the "taken" list is built in one place.
   Tests first, seen failing: in bin/tickets/tests/test_statemap.py, in its way: keep a step with a state and no moves (a done ticket), call statemap.ticket(state, "ABC-1") and the route (table["GET", statemap.MAP]): today IndexError, wanted (200, now = that state, toGo as for it). Then in the page tests: a row with a map, its "…" menu, click Stages: the popup is open and shows the map's line.
   Docs: none.
   Confirmed: the maintainer's report, 2026-10-25; a defect of the shipped item, no new behaviour.
   Queued: 2026-10-25 02:47

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **On My tickets nothing opens that has nothing in it: a subtask is picked for the side column with a click, never opened; a ticket opens its card only when the card holds something.** *(M · behaviour)*
   The maintainer, 2026-10-25: "inconsistency in UI", "API-4815 is hovered, this is strange", "hard to distinguish expanded and hovered", "do we need expandable subtasks? what could be their content?", "and if a ticket has no subtasks, does it need to be expandable?"; picked "No expand" on dev/mockups/subtask-rows/noexpand-springnight.png (and -spring.png; source and CSS in dev/mockups/subtask-rows/noexpand/), then "buttons should be next to the ask with a space between the ask and the buttons, makes more sense", "I dont like the selected line on the side, how about a tint", then "stronger tint" on dev/mockups/subtask-rows/noexpand2-springnight.png (drawn at 6 %; redrawn 2026-10-25 at 8 %, Move and Not now one small button with 6 px corners). DECISIONS "My tickets: one click opens one card…", Then 2026-10-25 (and its notes on the fold piece, the 8 px gap and the side column).
   Where: dashboard/ui/ticketsubs/ (ticketsubs.js: the foldPiece.Fold per subtask, sentence(), jumps(), moves(); ticketsubs.css .s2, .s2one, .s2d, .s2act), dashboard/ui/ticketside/ (ticketside.js/.css: the head .tshead, `.s2.chosen::after` the blue line, ticketSide.chosenKey()), dashboard/ui/mytickets/ (the ticket row and its chevron .tkc), dashboard/ui/ticketcard/ticketcard.js (what a card holds), ui/tabjump/ (My PRs), ui/statemap/ (Stages link).
   Fix:
   1. Subtask rows: no chevron, no opened state, no detail. Each row one box (radius-l, the mockup's insets), two lines: key ↗ (the one link, to Jira), title (ellipsis), status dot and word; then the session's sentence when a session holds it (sentence(s)), else its owner words, "· N comments" after. One 8 px gap (--space-s) under every row.
   2. A click anywhere on a subtask row but its key picks it for the side column: the picked row's box gets a blue tint, 8 % (`color-mix(in srgb, var(--blue) 8%, var(--panel))`, a token in ui/tokens.css, e.g. --picked; the maintainer: "stronger tint" over the lit card's 6 %), no edge, no side line (`.s2.chosen::after` goes); hovering the picked row keeps its tint; the keyboard picks it with Enter/Space; the picked one stays while the page stays loaded, as today.
   3. A Jira move asked of you: Move (primary) · Not now (small) right after the ask's words on the row's second line, one spacing token between the words and the buttons (not pushed to the row's end); on a narrow row they wrap under the words. Both buttons the same height, padding and corners (the app's small button; the maintainer saw Move as "a different size from not now" in the picture: Move had rounded-square corners, Not now a pill); only the fill differs. onMove(subtask, yes) as today.
   4. Side column top for the picked subtask or ticket: key ↗ at the left, "My PRs ›" (ui/tabjump/) and "Stages" (stateMap.link) at the right of that same line, each only when it applies; then the title, the attributes, the description, the comments as today.
   5. Ticket rows: a chevron and an opening card only when the card holds something: Subtasks · N, or PR Watch's session working it before handover (Question, In its window, Steps, Repo, Acceptance, the Flow switch, Stop / Resume / Build it / Open terminal). Otherwise no chevron (its column kept: `visibility: hidden`, so keys and titles line up) and a click picks it for the side column, the same blue tint. A row whose card fills or empties later gains or loses its chevron on the next draw.
   6. One hover look for every row on the tab: the 5 % wash (ui/rowhover/'s), no edge; nothing else changes colour on hover.
   7. Subtask rows leave ui/foldpiece/; the story row keeps it.
   Tests first, seen failing: in the component tests' way: a story with three subtasks opened: no subtask has a chevron or a detail; a click on subtask 2 puts its key in the side column's head and tints its row blue (no side line); a subtask with a move asked shows Move and Not now right after its words; a ticket with no subtasks and no session has no visible chevron, its key's left equals a chevroned row's key's left, and a click picks it.
   Docs: docs/using/ (My tickets: the pictures and the words on opening a subtask), the TOUR stops on My tickets that say a subtask opens.
   Confirmed: the maintainer, 2026-10-25.
   Queued: 2026-10-25 02:22

2. **Every look comes from one source: corners and tints are tokens by role, one shared style gives every list row its hover, picked, lit and opened look, buttons have one small size, and a test refuses anything else.** *(M · behaviour)*
   The maintainer, 2026-10-25, after a night of mismatches (the lit row square in one list, round in another; a subtask's hover box unlike its opened box; Move and Not now with different corners; each list's own hover insets): "how can we achieve consistency robustly with a shared source of truth?"; picked "Queue it". DECISIONS "Sizes, colours and spacing come only from shared tokens", Then 2026-10-25.
   Needs first: the queued "Every corner takes one of three sizes, 8 / 6 / 4 px, or is round; nothing else." (it sets --radius-l/m/s).
   Where: dashboard/ui/tokens.css; a new ui/rowstate/ (css, and js only if a state needs it); today's per-list rules: ui/rowhover/, ui/cardfocus/, ui/prrow/prrow.css, ui/minerow/, ui/ticketsubs/, ui/mytickets/, ui/queuerow/, ui/ticketside/ (.chosen); the button rules in dashboard/common.css and each part's `button.small` padding (mytickets.css, statemap.css, ticketsubs.css…); tests/test_architecture.py (it already refuses raw font sizes and text colours).
   Fix:
   1. Tokens by role in tokens.css: --tint-hover (the text at 5 %), --tint-picked (blue 8 % into the panel), --tint-lit (the lit wash and its edge), and the row's inset and corner; no component writes a color-mix tint or a px corner again.
   2. ui/rowstate/: one class set for a list row's states (hover, picked, lit, opened) and their box (inset, corner, gap); PR rows, My PRs, ticket rows, subtasks and the Review queue's rows take it; their own :hover / .lit / chosen rules go. Visible result: the same looks as today's best (the PR rows' hover, the 8 % picked tint, the lit wash), nothing new.
   3. One small button (padding, font size, corners, a visible 1 px outline) in common.css; the parts drop their own copies. Primary (Move, Build it…) has no outline and no glow, only its fill: a transparent 1 px border, so its box matches the others (today `border-color: var(--primary-ink)` shows as a dark edge); picture noexpand2-*.png; checked in every theme. The maintainer, 2026-10-25, on the drawn variants: dark outline, then lighter green outline, then "get rid of the outline but keep and fix the glow", then "remove glow".
   4. tests/test_architecture.py: fails on a raw border-radius, a raw color-mix tint or a raw button padding outside tokens.css and the shared styles, and on a row :hover / .lit / picked rule outside ui/rowstate/; the files with today's raw values (about 104 corners, 122 tints) sit on an allow-list in the test that may only shrink: an entry can be removed, never added. Not dashboard/vendor/.
   5. The component gallery gets one panel: every row kind in every state side by side, in spring and springnight.
   Tests first, seen failing: the new architecture checks fail on a planted raw tint and a planted row :hover in a part file, and pass on main with the allow-list; the gallery panel renders.
   Docs: none for users; the dashboard's README or dev/README.md's "How the page is built": the tokens, ui/rowstate/, the allow-list rule.
   Confirmed: the maintainer, 2026-10-25.
   Queued: 2026-10-25 02:22
3. **The chat is bubbles, Telegram style: mine at the right, the time inside, Copy · Quote on hover and right-click.** *(M · polish)*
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

4. **Every close mark is one SVG X, 14 px, thick, in a 28 px button.** *(M · polish)*
   The maintainer, 2026-10-23, v1.253.4: "those x symbols are always so small, can't you use a nice thick big X svg?" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/185.png: the chat's ×, about 8 px); "3 close mark B 14px" on dev/mockups/chat-compact/chat-compact.png panel 3. Copy its values from that folder's extra.css.
   Where: a shared piece ui/closemark/ (like ui/caret/: html() and its CSS), used by the 30 text × in instructions, rulebuiltin, chat/chatbox, chat/chat, tourchapters, sidechat, didpanel, mergedlist, ticketchat, newticket, rulegroups, cardsteps, merged (grep '×' dashboard/ui).
   Fix: an inline SVG X, 14 px, 2 px stroke, round caps, the muted tone, centred in a 28 px square button; on hover the X turns the title tone over a soft round wash. Each × that closes or removes takes it, with its aria-label kept; a × inside text (a size like 2×) stays.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot docs pictures that show a ×.
   Confirmed: the maintainer's pick, 2026-10-23.
   Queued: 2026-10-24 01:18

5. **Every corner takes one of three sizes, 8 / 6 / 4 px, or is round; nothing else.** *(M · polish)*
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
