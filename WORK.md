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

Next: A ticket's own card on My PRs has a soft wash in its theme's own colours; a PR card keeps the plain surface.
Next bug: none

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- Questions for others: a question leaves the list once the session read its answer, or stays until its ticket is Done?
- New ticket on a phone: a full-height sheet with a × (picture dev/mockups/new-ticket-phone/phone-sheet.png). Yes?
- **A running review's big step title: its light sweep's copy sits on the words again, not a few pixels up and left.** Parked by the queue runner on 2026-10-23 17:23: not reproducible in headless Chrome: two builds measured the light copy on the words at 1× and 2×, paused and running, on both surfaces; the drift shows only in the app's own view (Safari's engine, WebKit), which the runners cannot run. Choose: a WebKit check by hand, or drop it; nothing was built. Its text: `dev/parked/a-running-review-s-big-step-title-its-light-swee.item` (into `dev/inbox/` with a position puts it back).

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A review that reads a push made during its pass can end with a comment verdict at that new head**
   A push during a review pass makes end-pass skip the comment verdict and exit 1, even when the pass read the new head and pinned its comment to it.
   *(S · bug)*
   
   What the record says (error 8ac98c15ed47, warning, reported by pr-watch-auth-252, v1.251.6, 2026-10-23T16:51:13Z):
   "auth PR 252: end-pass skipped the comment verdict and exited 1 because the head moved mid-pass, though the pass read the new head (range-diff: only test imports) and pinned its comment to it; there is no way to pass the new head".
   Detail: "no verdict: its head moved to 183d831 since the pass read 946cdf1".
   Link: https://github.….com/team-repo-team-repo/team-repo-auth/pull/252
   
   Where to look:
   - bin/watch-prs.py end_pass, the `verdict == "comment"` branch: it fails when `pr["headRefOid"] != head`, where `head` is the head end-pass was given.
   - bin/reviews/launch.py: the prompt tells the pass to end with "the head start-pass printed", so a pass that read the push has no allowed way to name the head it read. end-pass's own <head> argument would take the new head (full_head resolves it), but the prompt and skills/pr-review/SKILL.md (the end-pass line) say start-pass's head.
   - Expected: either the pass may name the head it last read (the prompt and skill say so, and the review's record moves to that head), or a push mid-pass ends the pass plainly (no verdict, no error record) and PR Watch starts the recheck at the new head. Not an error record for an ordinary push.
   Queued: 2026-10-23 19:56

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **A PR with only others left to act says "Ready for review", not "Not ready".** *(S · behaviour)*
   The maintainer, 2026-10-23, v1.248.x (screenshot /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/3eb57731-79cb-4dcb-81b6-693968251d6e/images/173.png: orders #162, trading #200, team-repo #121 and #118 each say "Not ready · 1 left before merge", the one row "an approval · a teammate"): "I wouldn't call waiting for an approval "Not ready", if we don't have anything else to review or fix, we are ready to be reviewed by a person"; "ok" to the three lines below. DECISIONS: "A PR with only others left to act says Ready for review".
   Where: the closed line and the fold's head, dashboard/ui/readyfold/readyfold.js (closed(), words(); WAITING at :14 lists the kinds nobody of yours acts on); the Merge step's word under the step bar (ui/minestrip/).
   1. Every row left is a teammate's approval: "Ready for review · waits for a teammate's approval" (two or more: "… for 2 approvals"), in the blue tone, not Not ready's amber; the Merge step's "an approval" takes the same quiet tone.
   2. Checks still running as well: "Ready for review · waits for checks and a teammate's approval".
   3. Any row of yours or PR Watch's left (a finding, a comment, a failing required check, a conflict, a push, a call): "Not ready · N left before merge", as today. "Ready to merge · all clear" stays.
   Opened, the fold's head says the same words; its rows do not change.
   Test first, seen failing: component tests for readyFold (no page test): approval only; approval and running checks; a finding and an approval (Not ready).
   Docs: docs/using/my-prs/README.md where "Not ready" is named: one sentence for Ready for review; the tour's "Not ready." stop (tourchapters.js:252) says both. No new picture.
   Confirmed: the maintainer, 2026-10-23.
   Queued: 2026-10-23 20:00

2. **A My PRs card's out-of-scope criteria are rows of their own, never a line cut short.** *(S · behaviour)*
   The maintainer, 2026-10-23, v1.247.6 (screenshot /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/3eb57731-79cb-4dcb-81b6-693968251d6e/images/166.png, API-4822's Review, "AC 4 of 6 met · 2 out of scope"): "it says 2 out of scope, how can I see them". The two sit in one grey line cut at "(API-476…", whole only on hover. Then "you're the boss" while away; the dev session settled it.
   Where: dashboard/ui/criteria/criteria.js:38-44 (html(): `.acout`, "Out of scope: …" joined by " · ") and criteria.css:17 (`.acout`: nowrap, ellipsis).
   Fix: each out-of-scope criterion is an .acrow like the others, under the met ones: its number, its words in full (wrapping), "out of scope" at the right in the muted tone, nothing under it unless it has a place or a test. No fold, no hover needed. The count on the Review row stays ("AC 4 of 6 met · 2 out of scope").
   Test: no page test (page tests are parked; tests/test_components.py is one): if criteria.js can be loaded in node without a browser, one unit test that html() gives one .acrow per out-of-scope criterion with its full words and no .acout; else none, and the builder checks it in a shot.
   Docs: docs/using/my-prs/ where the criteria are named: one sentence. No new picture.
   Confirmed: the dev session, 2026-10-23, under "you're the boss" (the maintainer away).
   Queued: 2026-10-23 20:00

3. **A ticket's own card on My PRs has a soft wash in its theme's own colours; a PR card keeps the plain surface.** *(S · polish)*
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

4. **My tickets: a sprint heading has room under it.** *(S · polish)*
   The maintainer, 2026-10-23, v1.245.0 (a screenshot: "Sportsbo Sprint 21 · ends Tue 27 Oct · 6" with API-4822's opened card right under it). Was "…, and Map › sits right after On My PRs ›": its Map part moved into "My PRs and My tickets jump to each other with a button" (DECISIONS, 2026-10-23), which places the buttons anew.
   Where: My tickets, a sprint heading over an opened row.
   Cause: dashboard/ui/mytickets/mytickets.css:62 `.tgroup` has 4 px under the heading; an opened row (.tkrow.open, :31) starts the card's surface at its top edge, so the surface touches the heading.
   Fix, tokens only: mytickets.css `.band.tickets > .tgroup:not(.fold) { padding-bottom: var(--space-s) }` (8 px, the surface's own side inset; scoped: My PRs' groups share .tgroup).
   Check it on the running app in Dark and GitHub Light; no page test (page tests parked).
   Docs: none; my-tickets.png needs no new shot (its sample has no heading over an opened row).
   Confirmed: the maintainer, 2026-10-23, "ok" to the before/after picture.
   Queued: 2026-10-23 16:49


5. **The state map's button is called "Stages" everywhere, a small button on My tickets and on My PRs cards.** *(S · polish)*
   The maintainer, 2026-10-23: the map is "not only steps its a whole state diagram"; "how about simply Stage, instead of Map, like "what stage is this PR"", then "or stages"; "ok" to Stages. DECISIONS: "The state map's button is called Stages".
   Where:
   - My tickets: the "Steps" button the item "My PRs and My tickets jump to each other with a button" put in the row's slot (build ecbd30ad; build after it ships) says "Stages", in the ⋯ menu at phone width too.
   - My PRs cards: "Map ›" at the top right of the step bar (dashboard/ui/minestrip/minestrip.js:101, mapLink, `button.linkbtn.mmap`) becomes the same small button as the row's, saying "Stages", no chevron (the popup opens in place).
   - The popup it opens (ui/statemap/statemap.js, ui/statemap/mapticket.js): its title says "Stages" too, so the button and what it opens share one name (writing-std: an action keeps its name through the flow).
   - The tour's "Ticket map." stop (dashboard/ui/tourchapters/tourchapters.js:163) and any other stop naming Map: "Stages".
   Not changed: what the popup shows; the address …/map.
   Test first, seen failing: component tests: the My PRs card's button says Stages and opens the popup; the row's button says Stages.
   Docs: docs/using/ pages naming "Map ›" or "Where it is": "Stages"; re-shoot only pictures that show the word.
   Note for the groom: the queued L item ""Where it is" for a teammate's PR you review: Map › on its card and its Quiet row" names Map ›: it takes "Stages" too.
   Confirmed: the maintainer, 2026-10-23.
   Queued: 2026-10-23 20:00

6. **My tickets starts the work, My PRs runs it: a running ticket's card has no session controls, delivered tickets sit in Done, and the row's buttons line up.** *(S · polish)*
   The maintainer, 2026-10-23, v1.251.5 (screenshots /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/3eb57731-79cb-4dcb-81b6-693968251d6e/images/175.png and 176.png): "why do we have that" (the ⋯ "Start in my session" on API-4664, delivered), "but isn't that ticket done", "it seems like the only session control in my tickets, all the other controls are in My PRs", "show me", "comparison"; then "you're the boss" while away. Picture: dev/mockups/tab-jumps/mytickets-cleanup.png (shots of the live page; 1-3 and a-c marked). DECISIONS: "My tickets starts the work, My PRs runs it".
   1. A running ticket's opened card on My tickets (dashboard/ui/ticketcard/ticketcard.js:48-57, the one line) loses the Fully automatic switch, Open terminal and Stop: its My PRs card has Auto-fix and Auto-push, and Open terminal and Stop (in its ⋯ for a one-PR card). The card keeps Comments. Start, Resume, Build it and Start in my session stay on My tickets (they start work on a ticket with no My PRs card).
   2. The row's slot (.tkact, dashboard/ui/mytickets/mytickets.js:134) has fixed columns: My PRs, then Stages (or Steps until "The state map's button is called Stages" ships), then ⋯, each always in the same place; a row without one keeps its column empty, so API-4664's Stages lines up with API-4822's.
   3. The owner line no longer repeats the button: "PR #162 is open · fully automatic.", not "PR #162 is open, on My PRs · fully automatic." (bin/tickets/card.py writes it).
   4. A ticket whose delivery is done (the owner line "the delivery is done") goes into its sprint's Done fold, as a Jira-done ticket does, its status still on its line ("Ready to Test in Jira"); no ⋯ on it.
   5. The Done fold's count says the rows it shows: today "Done · 7" over 3 rows, because API-3937's 4 done subtasks inside its row are counted too (~/.pr-watch/tickets/read.json, 2026-10-23).
   Not changed: My PRs.
   Test: unit tests in bin/tickets/tests/ for 3 to 5 (card.py's line; the grouping and count); no page test (page tests parked): the builder checks 1 and 2 in a shot of the live page, in Dark and GitHub Light.
   Docs: docs/using/README.md where the running ticket's card and the Done fold are named; my-tickets.png re-shot. Tour: a stop naming Open terminal or Stop on My tickets moves to My PRs' card.
   Confirmed: the dev session, 2026-10-23, under "you're the boss" (the maintainer away; picture sent to them).
   Queued: 2026-10-23 20:00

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
