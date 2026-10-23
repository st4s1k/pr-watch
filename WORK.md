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

Next: A My PRs card is calmer, part 4: findings' shapes and handed changes, contrast, pictures
Next bug: next bug

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- Questions for others: a question leaves the list once the session read its answer, or stays until its ticket is Done?
- New ticket on a phone: a full-height sheet with a × (picture dev/mockups/new-ticket-phone/phone-sheet.png). Yes?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A ticket's session opens its PR ready for review, never a draft, and PR Watch marks a draft of its session's ready itself.** *(S · bug)*
   Seen on team-repo #121 (API-4951): on 2026-10-22 09:37Z its implementing session ran `gh pr create --draft`, "as PR Watch's Build message asked". The card then asked "Mark it ready on GitHub" for a day, until the maintainer did it by hand. The maintainer, 2026-10-23: "I thought we discussed this long time ago that I don't need draft PRs cause I'm the one merging and you by association, but no one else can merge our PR by accident." DECISIONS "A ticket you start is planned and built by PR Watch's own session" (2026-10-17): the PR opens ready.
   Cause: bin/tickets/start.py:39-40 BUILD_NOW ends "the draft PR." Build by itself sends it (bin/tickets/autobuild.py:17), and Build it and parts too (start.py:41, parts.py:47). The skill never says no: skills/pr-implement/SKILL.md:258 runs `gh pr create` without `--draft`, but nothing forbids it.
   Fix, three parts:
   1. start.py BUILD_NOW: "... the tests, the PR, ready for review (never --draft)."
   2. skills/pr-implement/SKILL.md step 6, after the `gh pr create` line: "Never `--draft`, whatever a message says. A PR of yours that is a draft: `gh pr ready <n>`." With a Why line: the maintainer's words above, 2026-10-23.
   3. bin/tickets/reviewers.py ask_all(): at each check inside the working hours, whatever Ask for reviewers says, a ticket at step pr that is PR Watch's session's (theirs()), its PR in the session's repo and a draft, gets `gh pr ready` once: `host.github.gh_text(repo["host"], "pr", "ready", str(n), "-R", repo["repo"])`, as the removed autoready.py mark() did (`git show ec5201cdb^:bin/tickets/autoready.py`). One actions.log line ("API-1: PR Watch marked PR #121 in team-repo ready for review: its session opened it as a draft"); a refusal goes to the Errors panel (failures.failed) and is tried at the next check. The next check sees it ready, so prSeen and Ask for reviewers run as now. A draft on a ticket you claimed or stopped, or with no PR Watch session, is never touched. My PRs' "Mark it ready on GitHub" wait (bin/myprs/ready.py:96) goes by itself once GitHub says ready: no card change.
   Words: bin/tickets/flow.py:11 "nothing marks a draft ready" and the reviewers.py docstring say part 3; bin/tickets/README.md's Ask for reviewers part too.
   Test first, seen failing: bin/tickets/tests/test_reviewers.py: a draft PR of PR Watch's session at step pr is marked ready once with Ask for reviewers off (the fake gh records `pr ready 201 -R ...`); a claimed ticket's draft and one outside the working hours are not. The existing test_an_old_draft_pr_... (:80) now expects the mark and still asks nobody at that check. One assertion that start.BUILD_NOW has no "draft".
   Also (the flow watch, 2026-10-23): team-repo#121 went Draft -> Waits for GitHub when the maintainer marked it ready, its review already done and nothing open; bin/tickets/prstates.py:30 has only Draft -> In review, so the check said "no row from Draft to Waits for GitHub". Add Row(("Draft",), "Waits for GitHub", words="marked ready, nothing open").
   Queued: 2026-10-23 12:57

2. **buildwait.py says what it waits for while it waits, and gives up before a Bash call's 10 minutes end.** *(S · bug)*
   Seen on API-4822's orders session, 2026-10-23 09:15Z: one Bash call ran an edit, then `buildwait.py`, then `pgrep -fl plexus.classworlds.launcher.Launcher`. At 600 s Claude Code moved the call to the background with no output. A later pgrep found only that call's zsh (pid 85618; its command line holds the class name), so the session reported "buildwait matched its own shell". Run alone at 09:25:44Z, buildwait waited 51 s, then said "no build running".
   Cause: not a self-match. bin/guard/buildprocs.py:48-53 (`running()`) already skips the caller and its parents, and :27 matches a row only from the command line's start, so that zsh is never a build (tests/test_buildwait.py:45, :58 and :78 cover it; the report's zsh line checks False). buildwait waited on a real build or a busy Mac (the tests runner started PR Watch test runs at 12:14 local, a BUILDS row) but said nothing: it prints only at its end (bin/buildwait.py:82), and its limit is 1200 s (bin/buildwait.py:23), past a Bash call's most of 600 s. The skills ask for "a timeout of 25 min" (skills/pr-implement/SKILL.md:245, skills/pr-fix/SKILL.md:179), which a Bash call cannot have. So the session never sees what holds it, and guesses.
   Fix: bin/buildwait.py: LIMIT 540 (under a Bash call's 600 s). wait() takes `say` (default: print, flushed) and says one line each time what holds the Mac changes: "waits for: 4242 java … plexus.classworlds…" (the first build, as the end line names it) or "waits for: the Mac is busy: load 41". A call moved to the background then still shows it in its output. Both skills: "a timeout of 10 min (600000 ms, a Bash call's most); it gives up after 9 min with a line naming the build: run it again while it still names one".
   Test first, seen failing: tests/test_buildwait.py Wait: with a build running at the first poll, wait() says one "waits for: <pid> <command>" line before it sleeps, and nothing more while the same build runs; LIMIT is under 600. Add to Running, as a guard (passes today): the report's zsh line, the waiting process's parent, with `pgrep -fl plexus.classworlds.launcher.Launcher` in it, is not a build.
   Docs: the two skill lines above. CHANGELOG **Fixed**.
   Also (seen 12:42, 2026-10-23): API-4822 waited again since 12:33 on the dev runners' one-file test runs (`tests/run.sh test_ticketctl`, `tests/run.sh tickets.tests.test_start.Pick`), each a few seconds, back to back, so a job session waits its full 20 min whenever a runner builds or tests. buildprocs does not count PR Watch's own one-file runs (tests/run.sh with one module) as a build; a full tests/run.sh still counts.
   Queued: 2026-10-23 12:57

3. **Every "Where it is" map fills the window with the same gap on all four sides, and its diagram is drawn at its own size.** *(S · bug)*
   Seen on v1.245.0, API-4822's ticket map (the maintainer's screenshot, 2026-10-23): the popup is about half of a 1728 px window, and the ticket's diagram (its own size 1210 × 430) is shrunk to about 500 px, its text about 6 px, unreadable. The maintainer, 2026-10-23: "how about leaving left and right same gaps as below and above".
   Cause: every map (a PR's, a ticket's, later a teammate's PR's) opens in one sheet, `class="sheet didsheet mapsheet"` (dashboard/ui/statemap/statemap.js:85), so it takes What it did's fixed width: dashboard/ui/didpanel/didpanel.css:4 `.modal > .sheet.didsheet { max-width: 864px }`. dashboard/ui/statemap/statemap.css:7 resets only its padding. The page's `.modal` keeps 16 px at the sides and 40 px above and below (dashboard/index.html:143). The 2026-10-22 decision "grows with the window, no fixed width" was never built: it is point 5 of the queued feature ""Where it is" for a teammate's PR" (WORK.md:132). statemap.css:8 (`.statemap-frame`, 864 × 720) is only the gallery's and the docs shots' frame: it stays.
   Fix, tokens only:
   - dashboard/ui/tokens.css: `--sheet-gap: 40px`, a sheet's gap to the window. dashboard/index.html:143 `.modal` takes it above and below; didpanel.css:4 height `calc(100dvh - 2 * var(--sheet-gap))` (and the 100vh line).
   - statemap.css:7 `.modal > .sheet.didsheet.mapsheet { padding: 0; max-width: none; }`, and `@media (min-width: 561px) { #stateMap.modal { padding-inline: var(--sheet-gap); } }`: the same gap on all four sides. A phone (560 px and under) keeps the `.modal`'s 16 px, as today.
   - dashboard/ui/statemap/mapdiagram.css:11: the picture at its own size at most, smaller only to fit, centred: drop the rule's `width`/`height` (the svg's own width and height attributes, bin/core/statedraw.py:307, then apply), add `max-width: calc(100% - 32px); max-height: calc(100% - 12px); margin: auto`. So a big screen never draws the text larger than statedraw's.
   Test first, seen failing: tests/test_components.py, next to test_the_state_map_opens_over_the_page_in_the_what_it_did_frame (:4049), a ticket's map (the gallery's ticket at Building) and a PR's: at 1440×900 and at 1920×1080 the sheet's left, right, top and bottom gaps are each 40 px and its width differs between the two; at 1920×1080 the svg's width on screen is its viewBox width (1210 for the ticket); at 520 px the sides stay 16 px. Rewrite :4049's "the same rect as What it did" to this; What it did keeps 864 px.
   Fits with: the queued feature ""Where it is" for a teammate's PR" (WORK.md:124): this ships its point 5 and the width part of its test (:139) first, on the same frame; that build keeps them, groom drops them from it.
   Docs: docs/using/my-prs/README.md:219 "a popup over the page in the same frame as What the review did" becomes "a popup that fills the window, the same gap on every side"; docs/using/README.md:48 "a small picture of the steps" becomes "the picture of the steps". No new shots (they come from the gallery frame). dev/specs/state-map.md "What you see": one line, the popup fills the window with the same gap on every side.
   DECISIONS: in "A card's Map opens "Where it is"…", its Then (2026-10-22) sentence "The popup is the wider one and grows with the window, no fixed width; the diagram's text stays as it is." becomes "Every map's popup fills the window with the same gap on all four sides (40 px), no fixed width or height; the diagram is drawn at its own size, smaller only to fit." Why: the maintainer, 2026-10-23: "how about leaving left and right same gaps as below and above". CHANGELOG **Fixed**.
   Queued: 2026-10-23 12:57
4. **Every PR Watch session's Stop hook runs again: bin/nowhook.py is executable with a python3 first line.** *(S · bug)*
   Seen 2026-10-23 13:02 in API-4822 · Implementing: "Stop hook error: Failed with non-blocking status code: /bin/sh: /Applications/PR Watch.app/Contents/Resources/pr-watch/bin/nowhook.py: Permission denied".
   Cause: the move-outs commit ee0e6708 (01:55 today, in v1.244.2 on) turned bin/nowhook.py into a shim for bin/devsession/nowhook.py and changed its mode 100755 => 100644, with no `#!` line (it starts with its docstring). The Stop hook runs the path itself, and bin/guard/api.py:23 NOW_HOOK still names bin/nowhook.py, so every session's Stop hook fails since then, the new ones too, and a session's now line gets no Stop-time update.
   Fix: bin/nowhook.py gets `#!/usr/bin/env python3` as its first line and mode 100755 (git update-index --chmod=+x); the docstring stays under it. NOW_HOOK keeps the old path: running sessions' launch settings name it.
   Test first, seen failing: a test that every path a hook command names (HOOK, NOW_HOOK in bin/guard/api.py) is executable in git (mode 100755) and starts with `#!`.
   No visible change; no docs page.
   Confirmed: found by the dev session from the maintainer's screenshot, 2026-10-23.
   Queued: 2026-10-23 13:22
5. **The instructions file names the same Jira limit as pr-implement: a comment or a move on the session's own tickets.** *(S · bug)*
   Seen 2026-10-23 in API-4822 · Implementing: its instructions.md says "Jira is written by pr-watch only. A guard refuses those commands", while pr-implement (skills/pr-implement/SKILL.md:23, :38) says "in Jira only a comment or a move on your tickets", and the guard's grant lists the session's own keys. The session stopped and asked which rule wins before posting its story's status comment with Finish in Jira on.
   Cause: bin/tickets/extraprompt.py:31, the header written into every ticket's instructions.md, still has the old limit.
   Fix: that line says what the guard allows: "in Jira, only a comment or a move on your own tickets". bin/tickets/tests/test_instructions.py:195 checks the new words (test first, seen failing).
   No visible change; no docs page.
   Confirmed: found by the dev session from the API-4822 session's question, 2026-10-23 (DECISIONS "Your instructions": the guard's limits stand above them; pr-implement's Jira line is the guard's).
   Queued: 2026-10-23 13:44

6. **A ticket with no PR yet: its Read to PR steps sit on its card's surface, with no darker box, as a PR card's steps do.** *(S · bug)*
   The maintainer, 2026-10-23, v1.246.0 (a screenshot of My PRs: a no-PR ticket's card above a one-PR ticket's card): why two card styles? Its steps sit in a darker rounded box; the PR card's Built to Merge steps sit on the card's own surface.
   Cause: part 1 of "A My PRs card is calmer" took the box off the PR card's step bar (dashboard/ui/minestrip/minestrip.css) but not off the ticket card's rail: dashboard/ui/groupcard/groupcard.css:26-27, `.tgrail { … padding: 16px 8px 14px; border-radius: 12px; background: color-mix(in srgb, var(--text) 3.5%, transparent) }`. The rule it misses, settled 2026-10-22 in the ticket card round (specs/card-redesign.md round 8; WORK.md's item, "Also settled"): one rounded surface, no inner box; the step bar has no darker rounded box inside the card, set apart by spacing only.
   Fix, tokens only: `.tgrail` loses its background and corners; `margin: var(--space-m) 22px 0; padding: var(--space-s) 0` (22 px is the card's own side today). Nothing else on the card changes.
   Not a miss, left as the spec says: the no-PR card keeps its big title, its sentence, Plan and its own bar ("A ticket with no PR yet keeps its rail and rows as today", spec "The card, top to bottom"). The accepted picture (dev/specs/card-redesign-accepted.png) draws a no-PR ticket as a folded row like a PR's; that shape is not in any part: the maintainer's call.
   Checked in a scratch copy of v1.246.0, 1300 px, dark: the steps on the card's surface, their dots, names and words where they were, no box.
   Tests: no new page test (page tests parked, DECISIONS 2026-10-23).
   No docs change (docs/using/my-prs/README.md:55 names the five steps, not their box), no new picture, no tour stop.
   Fits with: "My PRs keeps a gap under its last row…" (groupcard.css too, another rule; whichever builds second keeps both).
   Confirmed: settled by the maintainer, 2026-10-22 (round 8, "no inner box"); seen again 2026-10-23 on the screenshot.
   Also (the maintainer, 2026-10-23: "allow folding but default unfolded"; DECISIONS "My PRs groups PRs by ticket", Then 2026-10-23): the no-PR ticket card folds like a PR card: a chevron on its title row at the PR card's x; open by default; folded it shows its title row and its state sentence ("Nothing for you now: ..."). The chevron stays at its x and y open and closed.
   Queued: 2026-10-23 13:44
7. **A ticket card's Fully automatic "?" shows its words in the page's own tip, once, with no browser tooltip.** *(S · bug)*
   Seen by the maintainer, 2026-10-23, v1.246.0 (screenshots /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/e704f093-ed7e-40f5-b596-2dc08e8d62e4/images/161.png and 162.png): hovering the "?" after a ticket card's Flow · Fully automatic switch shows an empty white tip, and the browser's own tooltip "Follows the switch at the top of My tickets until you set it here." under it.
   Cause: dashboard/ui/ticketcard/ticketcard.js:52 builds its own `<span class="swhelp" ... title=${prs.line}>?</span>`. The shared help (dashboard/ui/switchhelp/switchhelp.js:15, :45) catches every `.swhelp` and shows the words of its `data-help` id, which this span has none of: an empty tip; its `title` adds the browser's tooltip.
   Fix: the card draws `switchHelp.Circle` with a help id (e.g. "ticket_full") whose words are card.py's PRS_LINE, kept in bin/settings/switchhelp.py with the other switches' words; no `title` on it. Any other hand-built `.swhelp` (grep dashboard/ for `class="swhelp"`) goes the same way.
   Test first, seen failing: a check that no `.swhelp` in dashboard/ui/ is built outside switchhelp.js (grep in the architecture test), and the help id's words exist.
   No docs change; no new picture.
   Confirmed: the maintainer, 2026-10-23: "tooltip is empty but also has a browser tooltip".
   Queued: 2026-10-23 14:04
8. **My tickets' "Add a decision" form closes again: Cancel and Esc.** *(S · bug)*
   The maintainer, 2026-10-23, v1.246.0, after opening it: "what is this and how do I exit it" (screenshot /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/e704f093-ed7e-40f5-b596-2dc08e8d62e4/images/164.png).
   Cause: dashboard/ui/questions/questions.js:78-88: the "Add a decision" button sets open, and only a kept decision sets it back (:88); the form has no way out but a reload.
   Fix: a quiet "Cancel" link left of "Keep the decision" and Esc in any of its fields close it, back to the "Add a decision" button, nothing kept; what was typed is dropped. Its first line also says what it is for in plain words: "A decision made outside Jira (a Slack thread, a call): the story's PR reviews read it."
   Test first, seen failing: tests for questions.js (the component tests' way, no page test): Cancel and Esc close it with nothing posted.
   Docs: docs/using/README.md, where "Add a decision" is named, says Cancel closes it. No new picture.
   Confirmed: the maintainer, 2026-10-23.
   Queued: 2026-10-23 14:04

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **Docs sweep: docs/configuration/README.md, docs/troubleshooting/README.md.** *(S · docs)*
   The docs sweep of 2026-10-23 found these pages no longer matching the app.
   - docs/configuration/README.md
   - It still says state_dir listed as a setting under Advanced; it is state_dir is no setting; the state folder is ~/.pr-watch since v1.244.0.
   - Re-shoot docs/configuration/general/settings-general.png: with docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh), at its size (1240 × 940 px), never by hand.
   - docs/troubleshooting/README.md
   - It still says a new state_dir needs Save in Settings; it is state_dir is no setting; only a new label needs Save since v1.244.0.
   Change only what drifted; the page's other words stay.
   Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep everything up to date, images docs etc" (the daily docs sweep queues each page that drifted).
   Queued: 2026-10-23 13:40
2. **The check interval dropdown holds only the value; "between checks" sits beside it.** *(S · polish)*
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
3. **Steampunk's brass line under the header keeps the tabs clear of it, as Ocean's band does.** *(S · polish)*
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
4. **A My PRs card is calmer: one card per one-PR ticket, the steps under the title, and one "Not ready · N left before merge" fold that lists only what is not green.** *(L · feature)* Why: a colleague who saw the app for the first time said the PR cards feel crowded; the maintainer saw a wide unused left gutter (the ticket card's 96 px "PRs" column). Spec: dev/specs/card-redesign.md (every round the maintainer settled, the rows' table, the DECISIONS text). Pictures: dev/specs/card-redesign-now.png (today), dev/specs/card-redesign-accepted.png (build to it; CSS values in dev/mockups/card-redesign/a6.html), dev/specs/review-row-accepted-1100.png, -1100-open.png, -520.png and -520-open.png (the Review row, round 10), dev/specs/side-chat-accepted.png (the side chat, round 12). Where the spec's words and the picture differ, the words win: no step bar on a closed card, the fold's chevron amber, the Review row in place of A6's "Review, chat and plan", no "Chat, plan and settled" fold (round 12), no "· 1 partly" in the Review row's count, and "Ask ›" always shown, muted, in the opened Review (side-chat-accepted.png hides it at rest).
   Expected: closed, a card is its title row and one status line, "Not ready · 3 left before merge" ("Not ready" amber, the chevron amber: the one exception to blue folds) or "Ready to merge · all clear" in green with nothing to open. Opened: the title, one step bar (Built, Review, Fix, Push, Merge), the fold, then the Review row, then the bar (Auto-fix, Auto-push, Chat, Review now, ⋯). The Review row: "Review", the criteria count as the dropdown that opens the review ("AC 8 of 10 met · 1 out of scope ⌄"), "What it did ›" at the right (the steps panel, as today). The count says only met and out of scope, never partly or missed (each is already a row in the fold), and stays one line: at 520 px it fits; narrower, "What it did ›" moves into the opened review. Opened: the summary, then two lines per criterion (its words; the file name:line in blue and the test name, muted, cut at the line's end; the full path and test name on hover), its verdict at the right, then the out-of-scope and source lines, then "Settled · N" as its last closed fold (round 12). The fold lists only what is not green, one row each, who acts in one right column (a session's name is its menu: Switch to / Tell again / Stop telling / Start a new fix session; GitHub; a teammate; You), then one muted line naming the green points ("Review, comments, waits, questions, your call: clear"), then "2 optional checks failed · 7 passed" as a fold. Gone: the state sentence, the 8-row checklist, "Open · N that block", the named parts, the "PRs" column. Each thing once. A finding shows its severity by its shape; the tooltip says "Critical: the review found a real fault". A change handed with a finding shows only in its details: "Asked by <session>, with this fix: <text>"; one with no finding is its own row, "asked by <session>". A story with several subtask PRs stays grouped. My PRs only: other bands' cards, My tickets and the menu-bar panel stay.
   The maintainer: "Not ready" followed by one thing it waits for wrongly suggests it'll be ready after that one thing.
   Also settled, 2026-10-22 (the ticket card round; a delivered story's card on My PRs): one rounded surface, no inner box, no inset; the title row and the parts share it. The step bar has no darker rounded box inside the card (today .mstrip's 3 % background and 10 px corners, ui/minestrip/minestrip.css:11-12): it sits on the card's own surface, set apart by spacing only. No label column anywhere on the card: today's "Chat" and "Plan" rows (a label at the left, the content to its right) become small headings over full-width content, or fold rows, as on the ticket card (round 12 then drops both rows from the PR card). Links in normal weight, never bold; Open terminal and Stop, wherever the card shows them as links (a ticket with no PR keeps its bar), are quiet links: Stop not pink at rest, red only on hover, and it still asks first. Every text on the card passes WCAG 4.5:1 against its surface in every theme, muted grey too (today "Ask its session", "done" under the steps and the Chat and Plan labels read as disabled). Every fold's chevron keeps its exact x and y open and closed (the bug "A fold's chevron stays where it is when the fold opens."; if it ships first, this keeps it).
   Settled 2026-10-22: no Open in Jira on the card, not in the ⋯ menu and not on a no-PR ticket's bar: the ticket key link already opens Jira (the ticket card's round 4: none anywhere). The ⋯ menu takes Copy all as prompt, today's ⋯ items and the ticket card's Open terminal and Stop.
   Settled 2026-10-22, the page uses a wide window (spec "The page's width", round 11): #page takes the window's width up to a new token `--page-max: 1600px` in dashboard/ui/tokens.css (today a fixed 1240 px, dashboard/ui/shell/shell.css:5), so cards get up to about 1,100 px, room for the title row on one line; text that wraps (the review's summary, a criterion's words, a finding's details and replies, the plan, the chat's thread, today 600 px in ui/chat/) stops at a second token `--measure: 75ch`; one-line rows keep the full width, their right column at the card's right edge. Up to 1240 px nothing changes; every tab widens (My tickets gives it to its rows' title column), the sheets do not. A Settled row stays one line at every width: its words cut with "…", "done" or "pushed" and › on the row's line (dev/mockups/review-row/fold-open.png wraps them at 520 px).
   Settled 2026-10-22, the side chat (spec "The side chat", round 12): the ticket's chat (ui/ticketchat/ on ui/chat/) opens beside the card, never in it. A Chat button in the bar before Review now, a blue dot for session messages you have not seen (the seen mark kept with the chat in <state_dir>/chats/<id>/, not only in the page), the icon alone under 620 px with "Chat" as tooltip and aria-label. "Ask ›" on each row you read (each criterion of the opened Review, always shown muted and blue on hover or focus; the fold's finding, comment, You and session rows on hover or focus, on touch once opened) opens it with the row quoted at the top of the draft (head, words, ×), the focus in the box; the quote goes with the message. From 820 px up the chat takes the side column's place (Review queue, Repos, Recent hide while open), sticks under the header, and the card keeps its width and place; narrower, a bottom sheet over the lower half with the asked row just above it. ×, Esc or Chat again closes it, the focus back where it came from; one chat at a time, each draft kept. The "Chat, plan and settled" fold is gone: Settled is the opened Review's last fold "Settled · N"; Plan leaves the PR card ("What it did ›" and the ticket card show it).
   Built in 5 parts: 1 the layout without the side chat, 2 the side chat (spec round 12 and part 1's side-chat lines, its seen mark kept in the chat's folder), 3 the fold (spec part 2, writes the DECISIONS entry), 4 findings and pictures (spec part 3), 5 Ask › (spec part 4). Part 1, the layout: no "PRs" column (dashboard/ui/groupcard/), one card for a one-PR ticket, the step bar under the title (opened only, Built heads it) with no box of its own, no label column and no Chat or Plan row, links in normal weight and the quiet Stop, every fold's chevron in place open and closed, the Review row with "Settled · N" at the opened review's bottom, the bar with Chat and its ⋯ (no Open in Jira), the side chat without Ask › (the button, its dot, the pane, the sheet), the page's width and the one-line Settled row. Part 2, the fold: rows from bin/myprs/ready.py's points not green, owners, the green line, the optional checks' fold; out go ui/mineready/'s checklist, ui/minemove/'s sentence, ui/mineopen/'s head and groups, ui/mineparts/' Waits, Branch, Sessions and Merge; the DECISIONS entries (written in the spec). Part 3: the severity shape and tooltip, a handed change's finding (bin/handed/store.py gets an optional finding id), the contrast pass (every text 4.5:1 on its surface, every theme), the pictures re-shot. Part 4, after part 2: Ask › on the rows and the quote in the draft.
   Part 1 built 2026-10-23: the layout (one card per one-PR ticket, Built first, the Review row with Settled, the page's width; no side chat). Left for later parts: the closed card's status line, the fold, the contrast pass, new pictures.
   Part 2 built 2026-10-23: the side chat (a Chat button in the bar with a dot for new messages, the chat beside the card or as a bottom sheet under 820 px, the seen mark kept in the chat's folder). Left for later parts: the fold, findings and pictures, Ask ›.
   Part 3 built 2026-10-23: the fold ("Not ready · N left before merge" closed and opened, one row per thing not green with who acts, the green line, the optional checks' fold; the checklist, the whose-move sentence, the Open part and the Waits, Branch, Sessions and Merge parts gone). Left: findings' shapes and handed changes, contrast, pictures (part 4); Ask › (part 5). Found, queued: the dead sentence code in ui/minemove/ (Move, draw, picks, MOVES) leaves once foldKind and minestrip stop reading it; Open terminal for a session PR Watch started has no place on the card now.
   Order: builds after part 1 of the bug "Your scroll stays yours: redraws update cards in place.", which moves the card render out of dashboard/index.html into a module under dashboard/ui/ and updates cards in place: this builds on that module, so the render is rebuilt once. Not on main when this comes up: move this one place down, say so in queue.log, never rebuild the render in index.html. "A My PRs card's steps have a Map link…": "Map ›" goes on the moved step bar, whichever builds second. "The light themes get values of their own…": whichever builds second keeps both. The Docs sweep item's My PRs and tour lines are moot after part 2. Shipped and kept: the breathing active step (ui/minestrip/), One row per PR in the Review queue, My PRs grouped by ticket. The bug "test_components…test_an_opened_card_is_in_named_parts_on_its_own_surface_with_a_caret" tests the parts this removes: part 2 rewrites it to the new shape.
   Tests first per part, each seen failing (tests/test_components.py, headless $CHROME): a one-PR ticket draws one title and no "PRs" label; the closed card is two lines; "Not ready · N left before merge" counts only non-green points (a critical finding, a running required check, no approval: 3); a green PR with its approval shows "Ready to merge · all clear" and opens nothing; nothing appears twice (a finding on AC 9 draws no criteria row, a running required check no Checks line, a failed optional check only in its fold); a critical finding's row has no "critical" word and its mark's tooltip and aria-label say it; a change handed with finding f1 shows only in f1's details; the step bar's computed background is transparent and has no corners of its own; no row on the card has a label column, and the PR card has no Chat row and no Plan; every link's font-weight is normal and Stop is not red at rest; no "Open in Jira" in the ⋯ menu or anywhere on the card, and the key link opens the ticket in Jira; the Review row reads "Review", the count, "What it did ›", and a PR with AC 9 partly and one out of scope says "AC 8 of 10 met · 1 out of scope" on one line at 520 px; a click on the count opens the summary and each criterion in two lines, the file's name:line with its full path in the title; no "Chat, plan and settled" fold, the opened Review ends with a closed "Settled · N"; the bar reads Auto-fix, Auto-push, Chat, Review now, ⋯, Chat icon only at 520 px with aria-label "Chat"; the dot shows for a newer session message and goes when the chat is opened at its end, a reload keeps it; at 1280 and 1600 px Chat opens the pane in the side column's place (its left the side column's left less the gap, ±1 px), the side column hidden, the card's width and its rows' tops unchanged (±0.5 px); at 520 px a bottom sheet at most half the window; Esc closes it with the focus on Chat; another card's Chat switches the pane and the first draft comes back; part 4: each criterion shows "Ask ›" at rest, muted, contrast at least 4.5:1, the row's height unchanged, blue on hover and focus; a fold row's Ask › only on hover or focus; Enter on AC 9's opens the chat with the quote "AC 9 · RetentionJob.java:117" and its words, focus in the box, × removes it; at 520 px AC 9's bottom above the sheet's top; a sent message carries the quote as its first lines; each fold's chevron has the same x and y (±0.5 px) open and closed; at a 1400 px window #page is 1400 px wide, at 1800 px 1600 px and centred, at 1240 px and under every card as wide as before, the summary and a plan line no wider than --measure; at 520 px a Settled row's "done" on its words' line; every text class on the card has a computed contrast of at least 4.5:1 against its surface in every theme.
   Tour (dashboard/ui/tourchapters/, each stop ≤4-word title, ≤15-word line, writing-std): "Grouped by ticket.", "A ticket's chat." (on the bar's Chat button: "Opens the ticket's chat beside the card. A dot means new messages."), "Review." (on the Review row's count: "How many criteria are met. Click for each, with its file."), "A PR of yours.", "Where it stands.", "Ready or not." becomes "Not ready.", "More actions." change; "Whose move.", "Open.", "Who has it.", "Settled.", "Its parts.", "Sessions." go; "All clear." and "Optional checks." are new, and in part 4 "Ask about it." on a criterion's Ask ›: "Ask the ticket's session about this row. Your draft quotes it." Docs: docs/using/my-prs/README.md (the ticket card and "A card"), docs/using/how-do-i/README.md, docs/using/tour/README.md, docs/using/phone/README.md (the chat as a bottom sheet), bin/handed/README.md; pictures re-shot with docs/development/make-screenshots.sh at their sizes: docs/using/my-prs/my-prs.png, docs/using/my-prs/my-prs-tickets.png, docs/using/phone/phone.png and docs/using/tour/tour.png where they show a My PRs card, and in part 4 a new docs/using/my-prs/my-prs-chat.png (1600 px, the chat beside the card with a quote in the draft).
   For the dev session, not the build: dev/memory/card-structure.md's "one sentence first" line gets the new shape once part 2 ships (its words in the spec).
   Confirmed: the maintainer, 2026-10-22: "yes, queue it", after choosing each round on dev/specs/card-redesign-accepted.png (mockup A6); and 2026-10-22, the maintainer's approval of the "Also settled" line (no inner box, no label column, quiet links, the contrast pass, the chevron in place); and 2026-10-22, "yes" to dropping Open in Jira from the ⋯ menu (the ticket key link already opens Jira); and 2026-10-22, the Review row: "I like it btw, compare.png 3" (panel 3 of dev/mockups/review-row/compare.png); and 2026-10-22, "wide window: yes"; and 2026-10-22, "I want a beautiful chat button on the PR card not hidden in a spoiler", then "yes" to dev/specs/side-chat-accepted.png with Ask always shown faint.
   Queued: 2026-10-22 01:49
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

6. **My tickets: a sprint heading has room under it, and Map › sits right after On My PRs ›.** *(S · polish)*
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
7. **My PRs keeps a gap under its last row, as at its sides, also when it is grouped by ticket.** *(S · polish)*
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
8. **An opened PR card has room above its title row, as at its sides.** *(S · polish)*
   The maintainer, 2026-10-23, v1.246.0: "some padding inside the card on top would be nice" (screenshot /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/e704f093-ed7e-40f5-b596-2dc08e8d62e4/images/163.png: #121 opened, its title row and the "secrets / scanning failed" status sit close to the card's top edge).
   Fix: an opened card's surface keeps the same room above its title row as at its sides (a spacing token, e.g. var(--pad); no raw size), so the title row moves down inside the surface. A closed row keeps its height; the chevron keeps its x and y open and closed relative to the title.
   Find first: where part 1 of "A My PRs card is calmer" draws the opened card's surface (dashboard/ui/minerow/, minecard/, groupcard/).
   Fits with Queue item "My PRs keeps a gap under its last row…" (same files, its new --wash-in token): whichever builds second keeps both.
   No page test (page tests parked); no docs change.
   Confirmed: the maintainer, 2026-10-23.
   Queued: 2026-10-23 14:16
9. **A ticket's own card on My PRs has a soft wash in its theme's own colours; a PR card keeps the plain surface.** *(S · polish)*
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
10. **A story's state moves to done from what GitHub and Jira say now, and its card reads only that state.** *(M · bug, two parts)*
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
