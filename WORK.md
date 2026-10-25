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
- **test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-implementready-opensready-test-the-skill-cr` (fd6af22). Its text: `dev/parked/test-implementready-opensready-test-the-skill-cr.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_mytickets fails on v1.244.0: 4 tests.** Parked by the queue runner on 2026-10-25 01:44: a page test: page tests are parked as a whole until the app is in maintenance (DECISIONS, 2026-10-23); nothing was built. Its text: `dev/parked/test-mytickets-fails-on-v1-244-0-4-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_searchrules.EverySession.test_a_full_review_has_its_record_folder_as_one_of_its_folders fails on v1.236.4.** Parked by the queue runner on 2026-10-25 03:40: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-searchrules-everysession-test-a-full-review` (973e910). Its text: `dev/parked/test-searchrules-everysession-test-a-full-review.item` (into `dev/inbox/tests/` with a position puts it back).
- **tickets.test_api.Contract.test_pyright_finds_no_fault_in_its_modules fails on v1.236.4.** Parked by the queue runner on 2026-10-25 03:41: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/tickets-test-api-contract-test-pyright-finds-no` (6ec9618). Its text: `dev/parked/tickets-test-api-contract-test-pyright-finds-no.item` (into `dev/inbox/tests/` with a position puts it back).
- **check.temp-folders fails on v1.236.4.** Parked by the queue runner on 2026-10-25 03:41: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/check-temp-folders-fails-on-v1-236-4` (4eeb351). Its text: `dev/parked/check-temp-folders-fails-on-v1-236-4.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_architecture fails on v1.237.2: 2 tests.** Parked by the queue runner on 2026-10-25 03:42: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-architecture-fails-on-v1-237-2-2-tests` (73d9158). Its text: `dev/parked/test-architecture-fails-on-v1-237-2-2-tests.item` (into `dev/inbox/tests/` with a position puts it back).

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **Stages opens, and stays open, from a My tickets row's "…" menu: a click on its entry works in the Mac app as it does on the row's own button.** *(S · bug)*
   The maintainer, 2026-10-25, after v1.257.12 fixed the server side: "stages still don't open from popup" (My tickets, API-4822's "…" menu).
   Where: dashboard/ui/ticketmenu/ticketmenu.js, `away` (the menu's onFocusOut: closes it when the new focus is outside the menu). The Mac app is a WebKit view, where a press on a button does not focus the button: focus goes to the nearest focusable parent, the row (`.tkrow`, tabIndex 0, ui/mytickets/mytickets.js rowLine). So the press on the entry fires pointerdown, focusout (relatedTarget = the row), `away` shuts the menu, the entry is removed, and no click ever reaches it. Evidence, real mouse events in a WebKit view on the page with API-4822's kept states: pointerdown:tknarrow, focusout:tknarrow, focusin:tkrow, no click, Stages stays shut. With the row's tabindex taken away, the same press gives click:tknarrow, the Stages popup opens and stays. By keyboard (Enter on "…", Enter on the entry) it opens and stays, in WebKit and in headless Chrome. In headless Chrome a real mouse click opens it too (Chrome focuses the pressed button, so `away` sees a target inside the menu): that is why the first look found nothing. mytickets.js menu() onPick (clicking the hidden Stages button) and statemap.js are fine. Any entry of this menu (Start in my session, Open terminal) is shut the same way.
   Fix: whatever the cause, Stages opens and stays open from the "…" menu by mouse and keyboard, as from its own button on a wide row; every other "…" menu entry that forwards to a hidden button keeps working. No second copy of the logic.
   Tests first, seen failing: a component test on a My tickets row narrow enough to fold Stages into "…" (ui/mytickets, the way tests/test_ticketrows.py draws it): real CDP Input.dispatchMouseEvent press+release on "…", then on "Stages", with a page script that does what WebKit does on a press (a mousedown listener on `.cbmenu button` that calls the row's focus() before the default); the Stages popup (#stateMap) must be open and stay open. Fails today: the menu closes on the press and no click lands. Same with Enter on the entry (passes today, keep it).
   Docs: none.
   Confirmed: the maintainer's report, 2026-10-25; a defect of the shipped item, no new behaviour.
   Pinned: first
   Queued: 2026-10-25 03:49

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **A teammate's PR row has Stages at the right end of its title line in every band, and a row with nothing else in its card has no chevron and never opens.** *(S · behaviour)*
   The maintainer, 2026-10-25, a screenshot of Quiet where API-5080's opened card held only a Stages button: "should stages be hidden in quiet? or in title"; picked "Title line, no chevron", then "Queue as drawn" on dev/mockups/others-stages/others-stages-springnight.png (and -spring.png; source and CSS in dev/mockups/others-stages/). DECISIONS "The state map's button is called "Stages" everywhere", its Then of 2026-10-25 (b763e2b5).
   Where: the two-line rows of others' PRs (192d8a633, "Others' PRs are two-line rows like GitHub's…": `.onerow`, `.grow`, `.gl1`, `.title`, `.chk`, `.byline`) in dashboard/index.html and dashboard/ui/bandfold/; Stages' button from dashboard/ui/statemap/statemap.js (stagesButton); the card's parts (ui/reviewline/, `.revcard`, `.cardbar`); the mockup's extra.css has the three rules the picture needed.
   Fix:
   1. Stages (the existing small button, unchanged) sits at the right end of a teammate's row's title line, after the title and its ✓, one right edge for every row in the band; a long title is cut with … before them. It leaves the card.
   2. A row whose card would hold nothing but Stages has no chevron: the chevron's column stays (titles line up with rows that have one), a click on the row does nothing, the row is not focusable as a fold. A row whose card holds something (the review line, Review now / Approve, What it did, a running review's steps, a lock, a hand-over) keeps its chevron and opens as today.
   3. When a card gains something (a review starts, a comment opens), its row gets its chevron at the next draw; when it empties, the chevron goes and an open card folds.
   Tests first, seen failing: in the component tests' way: a band with a teammate's PR whose card holds only Stages: no chevron, a click does not open, Stages is in the title line and opens the map; a PR with a review line: chevron, opens, Stages still on the title line, not in the card.
   Docs: docs/using/ (All: a teammate's PR row, its picture), the TOUR stop that shows Stages on a card if it says the card.
   Confirmed: the maintainer, 2026-10-25.
   Queued: 2026-10-25 03:22
2. **Every button is one shared component: ui/button/ sets each variant (plain, primary, danger, link) and size (small, normal) from tokens, a part only picks one, and a test refuses button styling anywhere else.** *(M · behaviour)*
   The maintainer, 2026-10-25, after Move's outline went through five drawings on dev/mockups/subtask-rows/noexpand2-*.png (dark outline, lighter green, glow, no glow, fill 1 px in): "make sure that button is a common shared component with different styles configurable". DECISIONS "Sizes, colours and spacing come only from shared tokens", its Then about buttons (230ce20f).
   Needs first: the queued "Every corner takes one of three sizes, 8 / 6 / 4 px, or is round; nothing else." (it sets --radius-l/m/s).
   Where: dashboard/common.css (today's `button`, `button.primary`, `.danger`, `.linkbtn` rules and each theme's primary hover); dashboard/ui/tokens.css; a new dashboard/ui/button/button.css; the ~35 part CSS files that restyle buttons (`button.small` padding in mytickets.css, statemap.css, ticketsubs.css…; ddbox, cht-*, presets, toast…); tests/test_architecture.py; the component gallery.
   Fix:
   1. ui/button/button.css is the only place a button's look is set. Variants by class: plain (today's default, 1 px `--line` outline on `--panel`), primary, danger (as Power today, DECISIONS), link. Sizes: small and normal. Each variant's fill, ink, border and hover and each size's height, padding, font size and corner are tokens (`--btn-*`) in tokens.css, so a theme or a new variant is set there, never in a part. The themes' primary hover rules move here.
   2. Primary has no outline and no glow, only its fill: a transparent 1 px border, so its box matches the others, and `background-clip: padding-box`, so the fill stops 1 px inside where the others' line is (as drawn on noexpand2-*.png; today `border-color: var(--primary-ink)` shows as a dark edge).
   3. Small: one height, padding and corner for every small button (Move and Not now alike, 26 px, 6 px corners on the picture); the parts' own `button.small` copies go.
   4. A part's own button look (dropdown box, chat send, icon buttons, presets, toast) becomes a named variant in ui/button/ when it is a real kind, or goes when it only repeats a variant.
   5. tests/test_architecture.py: fails on any rule that sets a button's colour, background, border, padding, height or corner outside ui/button/ and tokens.css; the files still holding one sit on an allow-list that may only shrink. Not dashboard/vendor/.
   6. The component gallery gets one panel: every variant in both sizes, at rest, hovered and disabled, in spring and springnight.
   Visible result: today's looks for every button, except primary as on the picture.
   Tests first, seen failing: the architecture check fails on a planted `button.small { padding: … }` in a part file and passes on main with the allow-list; the gallery panel renders every variant.
   Docs: none for users; dev/README.md's "How the page is built" (or the dashboard README): ui/button/, its tokens, how to add a variant.
   Confirmed: the maintainer, 2026-10-25.
   Queued: 2026-10-25 03:26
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
