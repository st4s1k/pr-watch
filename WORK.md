# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`cd ~/Workspace/pr-watch && claude`), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-dev` on a branch named after the item; `../pr-watch-test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, outside the repo (they name this Mac's paths): `~/Workspace/pr-watch-tools/`, each one in its README:
   the build workflow for one queue item (build, one reviewer (Opus), fix), `ship.py` (an item's docs at push time),
   `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour window and of the week), and `specs/` (the
   written-up specs of queued items).
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 % ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

A push of locally read work is carried over only when the read settled every open finding; else it is read again.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- **Up to 8 workers: the "% of a 5-hour window" in the question past 4.** Shipped without it: the app cannot read
  your plan's window (only Claude Code's keychain login can, at an unpublished address, as usage.py does). The line
  says only "about 410 MB on this Mac". Read the window that way, show usage in units instead, or leave it out?
- **The full suite takes 13 min now (it took 44).** Builders still run no tests ("until the suite is fast"), and
  move-outs stay parked until they do. Should builders run their own tests again, or keep testing later?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A push of locally read work is carried over only when the read settled every open finding; else it is read
   again.** *(S · bug)* Reported 2026-10-07 by the session on PR #74 (the maintainer: "yes" to reporting it). The
   review read the staged fix for f1 (bin/localreview.py read) but never marked f1 (it stopped on a question in its
   window: the queued "The review answers your session itself"); the fix was amended and force-pushed (e1536a5 →
   72ca6a9, range-diff "!": the patch changed); localreview.landed() found the push equal to the work read (same
   patch id), moved the record with no new pass ("carried": {"from": e1536a5, "local": true}) and kept f1 open at its
   old line though the fix sat at lines 102-103: "0 new, 0 fixed, 1 still open". The summary also said "No test run
   on this head (last green run d1adc04, same patch)" though the patch had changed. Fix: landed() carries over only
   when every finding open at the read has a verdict from it (fixed locally, not relevant, or still open said by the
   review after the read); else the push gets a normal pass that checks the open findings against the new code. "same
   patch" is said only when git range-diff gives "=" for that head. Tests: a push equal to the read with an unmarked
   open finding gets a pass; with every finding marked it is carried; a changed patch never says "same patch".
2. **After an update the dashboard server runs the new code, never a mix.** *(S · bug)* 2026-10-07: the dashboard
   server restarted at 21:58:58Z, nine seconds before the v1.91.4 files were in place (21:59:07Z): it kept the old
   background.py, whose lazy `import talkcarry` (renamed threadcarry in v1.91.4) failed two minutes later: "background
   failed: No module named 'talkcarry'", a red toast on the page. The queued "An update never swaps the files under a
   running watcher check" covers the watcher's check only. Fix: bin/update.py restarts the dashboard server (and any
   other long-running PR Watch process: the review timer) after the swap is complete, never before; a process that
   finds the installed version newer than the one it started with restarts itself at its next request. Tests: a
   restart begun before the swap waits for it; a server started on an older version restarts on its next request.

3. **test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core fails on v1.92.0.** *(S · bug)* Found by the tests job, the full suite on release v1.92.0 (2026-10-07 02:00), and it fails alone too. First error: AssertionError: Lists differ: ['tes[28 chars]lugin', …. Alone: `tests/run.sh test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

4. **test_native.Served.test_the_hand_is_for_links_only fails on v1.92.0.** *(S · bug)* Found by the tests job, the full suite on release v1.92.0 (2026-10-07 02:00), and it fails alone too. First error: AssertionError: Lists differ: ['.finding .thread .tmore summary { cursor: pointer; }'] != []. Alone: `tests/run.sh test_native.Served.test_the_hand_is_for_links_only`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

5. **test_pages.Pages.test_what_waits_for_a_review_is_the_queue_never_the_line fails on v1.92.0.** *(S · bug)* Found by the tests job, the full suite on release v1.92.0 (2026-10-07 02:00), and it fails alone too. First error: AssertionError: Lists differ: ['the line', 'the line'] != []. Alone: `tests/run.sh test_pages.Pages.test_what_waits_for_a_review_is_the_queue_never_the_line`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

6. **test_pages.Pages.test_each_findings_thread_shows_under_it_and_the_telling_line_where_the_channel_box_was fails on v1.92.0.** *(S · bug)* Found by the tests job, the full suite on release v1.92.0 (2026-10-07 02:00), and it fails alone too. First error: AssertionError: Lists differ: ['Cop[30 chars]ion…. Alone: `tests/run.sh test_pages.Pages.test_each_findings_thread_shows_under_it_and_the_telling_line_where_the_channel_box_was`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

7. **test_sessions.PassCommands.test_an_approval_the_lock_dropped_goes_up_again_and_the_note_stays_last fails on v1.92.0.** *(S · bug)* Found by the tests job, the full suite on release v1.92.0 (2026-10-07 02:00), and it fails alone too. First error: AssertionError: Lists differ: ['DISMISS', 'APPROVE', '…. Alone: `tests/run.sh test_sessions.PassCommands.test_an_approval_the_lock_dropped_goes_up_again_and_the_note_stays_last`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

8. **test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core fails on v1.92.1.** *(S · bug)* Found by the tests job, the full suite on release v1.92.1 (2026-10-07 02:30), and it fails alone too. First error: AssertionError: Lists differ: ['tes[28 chars]lugin', …. Alone: `tests/run.sh test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

9. **test_native.Served.test_the_hand_is_for_links_only fails on v1.92.1.** *(S · bug)* Found by the tests job, the full suite on release v1.92.1 (2026-10-07 02:30), and it fails alone too. First error: AssertionError: Lists differ: ['.finding .thread .tmore summary { cursor: pointer; }'] != []. Alone: `tests/run.sh test_native.Served.test_the_hand_is_for_links_only`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

10. **test_pages.Pages.test_what_waits_for_a_review_is_the_queue_never_the_line fails on v1.92.1.** *(S · bug)* Found by the tests job, the full suite on release v1.92.1 (2026-10-07 02:30), and it fails alone too. First error: AssertionError: Lists differ: ['the line', 'the line'] != []. Alone: `tests/run.sh test_pages.Pages.test_what_waits_for_a_review_is_the_queue_never_the_line`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

11. **test_pages.Pages.test_each_findings_thread_shows_under_it_and_the_telling_line_where_the_channel_box_was fails on v1.92.1.** *(S · bug)* Found by the tests job, the full suite on release v1.92.1 (2026-10-07 02:30), and it fails alone too. First error: AssertionError: Lists differ: ['Cop[30 chars]ion…. Alone: `tests/run.sh test_pages.Pages.test_each_findings_thread_shows_under_it_and_the_telling_line_where_the_channel_box_was`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

12. **test_sessions.PassCommands.test_an_approval_the_lock_dropped_goes_up_again_and_the_note_stays_last fails on v1.92.1.** *(S · bug)* Found by the tests job, the full suite on release v1.92.1 (2026-10-07 02:30), and it fails alone too. First error: AssertionError: Lists differ: ['DISMISS', 'APPROVE', '…. Alone: `tests/run.sh test_sessions.PassCommands.test_an_approval_the_lock_dropped_goes_up_again_and_the_note_stays_last`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Any session reports a PR Watch problem with one command: pr-watch-ctl.sh report.** *(S · feature)* The maintainer
   (2026-10-07), after a dev session asked "should I tell the pr-watch session that it took a push that changed code
   for a plain rebase?" and the review asked "Send it to API-018 and mark f1?": "how do I avoid session insecurity?",
   "is this a claude responsibility how autofix works and communicates?", then "ok" to: sessions bring the content,
   PR Watch owns how it travels. `pr-watch-ctl.sh report "<what went wrong>" [--pr <repo> <number>] [--detail <text>]`
   writes one error record (prwatch.report(): source "reported by <session>", the caller's session name from its
   environment when there is one, else "a terminal"), warning severity, never a notification by itself; it prints the
   record's id. A general command, for a terminal, a script or any session: nothing in PR Watch names who calls it.
   The pr-review and jira-ticket skills (shipped with PR Watch) and the private review's prompt say: a PR Watch
   problem you notice is reported this way, with no question to anyone. Tests: the command writes one record with
   its text, PR and source; the same text twice is one record counted twice; --pr links the PR.
   Confirmed: "ok" (2026-10-07).
2. **Plugin architecture, not lego: ARCHITECTURE.md and DECISIONS say what it is.** *(S · docs)* The maintainer
   (2026-10-06): "is there a better terminology than lego? a more proffessional one?", then "yes". ARCHITECTURE.md
   and the DECISIONS line "PR Watch is built as lego" say "plugin architecture": a small core (its adapters to
   GitHub, Claude, files and the clock: ports and adapters), its hook points, features as plugins. The changelog's
   v1.90.0 entry keeps its name. Spec: `~/Workspace/pr-watch-tools/specs/plugin-architecture.md` ("Words").
   Confirmed: "yes" (2026-10-06).

3. **Next to Auto-fix, the card says the finding waits for a session on the PR's branch.** *(S · polish)* The maintainer, on
   a repo's card (2026-10-06): "why is nothing happening". The line "No Claude session on
   <branch>: the next one you open there is told at its first prompt" read as if nothing was
   going on, beside "<repo>: busy" (sessions open in the folder, on another branch). TELL.none
   (dashboard/ui/channel/channel.js, and wherever the card draws who pr-watch tells) reads "The finding waits for a
   session on <branch>; the first one you open there gets it." ("The 2 findings wait" when several are open); when a
   session is open in the repo's folder on another branch, it adds "<names> on <their branch>". This replaces the
   queued "A channel's repo side says when its sessions are on another branch", cut down because channels retire.
   Where: next to the Auto-fix switch, as its note (in place of "The next private review starts after an edit of
   the PR." while something waits), and no longer in the channel box; with Auto-fix off, no such note. The
   maintainer: "autofix why did I toggle it? what's the point?" (it sat on with nothing on the branch), then
   "yes" to moving the line next to the switch.
   Tests: the note next to Auto-fix names the branch and what waits, and the channel box does not; a session on another branch is named with its branch.
   Confirmed: "yes" (2026-10-06, to the line "The finding waits for a session on <branch>; the
   first one you open there gets it."), then "yes queue it" to Channels retire, which cut the rest.

4. **Health's Check again says it is checking, then what came of it.** *(S · polish)* The maintainer (2026-10-06): "when
   I'm in errors view, I press check, get no visual feedback, that it's checking or what, mystery to me". Today
   `loadHealth(true)` (dashboard/index.html, Errors → Health, `#healthAgain`) shows nothing while it runs and redraws
   nothing when no check changed. Spec: pressed, the button is disabled and reads "<spinner>Checking…", the rows dim;
   on the answer, a line next to the Health heading says "Checked 15:12 · nothing changed", or "Checked 15:12 · 1
   changed: Review skills" (amber, the changed checks' names, compared by id with the list before) and each changed
   row is lit (amber-bg) for about 4 s; no answer: "Check failed: the dashboard did not answer" (red), the old rows
   kept. The same wherever Health's Check again is drawn (the menu-bar panel's errors view, if it has one). Look,
   accepted: `~/Workspace/pr-watch-tools/mockups/stageline/stageline.png`, column A, 2 to 4. The tour and docs (Errors
   → Health) follow if they show the button. Tests: a press disables the button with "Checking…" and dims the rows;
   an unchanged answer shows the time and "nothing changed"; a changed check is named and its row lit; a failed
   answer says so and keeps the rows.
   Confirmed: "yes" (2026-10-06, to the mockup's column A and its two lines).

5. **Buy me a coffee keeps its words while the header has room.** *(S · polish)* The maintainer: "why is buy me a
   coffee button small? doesn't it have enough space?" (a window about 1000 px wide, half the header row empty, the
   button a bare cup). index.html shrinks it to its icon at a fixed width (`@media (max-width: 1239px)`), and also
   whenever the Update button shows or in Manual, whatever room is left. Now it shrinks only when its words would not
   fit on the header's one row (measured: a ResizeObserver on the header, or a container query on the header's own
   width), with the same rule for the Update button's words; the hover keeps the full label. Tests: at 1000 px with
   the update button shown the words show when they fit; at 700 px the icon alone.

6. **One dev session per ticket: every PR of a ticket tells the same session, chosen once.** *(M · behaviour)* The
   maintainer (2026-10-07), on PR #74's card, where two sessions on the branch stood as round buttons and one click
   changed which got the findings: "this is error prone", then "one dev session per ticket". The PR's ticket
   is the story: the key in its branch, title or description (bin/ticketkey.py), a subtask's parent found with no
   Claude session (the maintainer: "can you determine the ticket automatically without token usage from the subtask
   in the PR title?"): first the tickets folder, which files each subtask under its story (<service>/<EPIC>/<ROOT>/),
   else the jira-ticket skill's jira-root.sh (Jira's own export, two small requests), kept per key; no Jira login:
   the subtask's own key. The story has one dev session: the first that works on it
   (on a branch of that ticket, or whose name or title carries the key) becomes the ticket's session for all its PRs
   and keeps it. The card shows one line, "Telling API-018 · API-3896 · told 00:22 · Stop telling"; another
   session on the ticket gets "API-013 is on this ticket too: it gets nothing", never a radio list. Changing the
   ticket's session is a deliberate step ("Tell another session…", a menu of the candidates), and when it ends
   PR Watch says so once and asks. A session's last prompt moves into its hover. A PR with no ticket key: one session
   per PR, the same way. Auto-fix stays per PR. Tests: two PRs of one ticket tell the same session; a second session
   on the ticket gets nothing and its warning line; no click on the card changes the session without the menu; the
   session ending shows the question once.
   Confirmed: "one dev session per ticket" (2026-10-07).
7. **Auto-fix starts the ticket's dev session itself when none exists.** *(M · behaviour)* The maintainer (2026-10-07),
   on PR #73's card (Auto-fix on, "No Claude session on feature/API-3895: the next one you open there is told
   at its first prompt" in grey, nothing happening): "also again unclear ... autofix is on, no terminal session, no
   communication seems to be going on", then "queue it". With Auto-fix on, open findings and no dev session for the
   PR's ticket (the item "One dev session per ticket"), PR Watch starts one: a Claude session in its own worktree of
   the PR's branch (never your checkout), in its own window, told the findings; it debates them with the review,
   fixes and pushes per Auto-fix's rules, and becomes the ticket's session. The card says at once "Auto-fix: started
   API-3895's session · fixing f1, f2" with Open terminal; when it cannot start one (no clone of the repo here, a
   limit reached, the branch gone), an amber "needs your call" with the reason, never a grey line only. A session you
   open yourself on that ticket is used when there is one; Auto-fix off starts nothing. Tests: Auto-fix on with no
   session starts one in a worktree and the card says so; one already there is told instead; a start that fails shows
   "needs your call" with its reason.
   Confirmed: "queue it" (2026-10-07).
   Pinned: right after "One dev session per ticket".
8. **Your PR's card says when its checks fail.** *(M · feature)* The maintainer (2026-10-06), on trading #190's My PRs
   card, green "Nothing found" while its required test check was red: "ci failed, nothing here". What you'll see: your
   PR's card gets a red line, "test failed · required · 19:42", linking to the run; the card's edge goes red while a
   required check fails; a failing check that isn't required gets an amber line instead. By itself: each check reads
   your PRs' checks the same way it reads other people's (bin/cardread.py reads `ci` only for others' PRs today);
   green again, the line disappears. Stays: the review's result stays as it is, nothing is posted on GitHub;
   investigating the failure stays in "A failing test check gets a short pass…", which needs this line (so it goes
   first). Spec: `~/Workspace/pr-watch-tools/specs/mine-ci.md`.
   Confirmed: "yes" (2026-10-06).

9. **A failing test check gets a short pass that investigates and suggests a fix.** *(M · feature)* The maintainer: "if
   tests fail, comment with an investigation result and fix suggestion". Like the conflict pass (finding it is code,
   the session is short): when the check finds a required test check red at a PR's head (others' PRs and yours), it
   queues one short session per (head, check), after the full reviews in its queue. The session reads the failing
   job's log (`gh run view <run> --log-failed`, its exact spelling on the allowed list, also for private reviews,
   which today "cannot open the job log"), compares the job's attempts first (red then green on the same commit = a
   flaky test, said as such, the PR innocent; the pr-review skill's rule), then the failing test and the code it
   runs, then main's recent runs of the same workflow (the same failure there = not the PR) and, when the log lacks the
   detail, the job's artifacts (trivy's CVEs are only in its report artifact), and writes, per failing check, one visible line (the check, required or not, the verdict: the PR, flaky or infra, and what to do) with the rest in a fold (<details>, the maintainer: "details in a spoiler plz", then "a space below the spoiler plz ... inside the spoiler": then "I need a space between the spoiler title and content": a <br> right after each fold's summary line, none at its end; "also a red cross before the title": each check's line starts with ❌, as GitHub marks a failed check; then "make the title the spoiler instead of Details and add a space after the red cross": each check is one fold whose summary is its line, <summary>&nbsp;❌&nbsp;&nbsp;<b>test</b> (required) — the verdict</summary>, no separate "Details"): what failed (the test, the assertion, the first error line), why (the PR's change, a flaky test,
   or infra: runner, network, a service), and a suggested fix as a small snippet (the author decides). Others' PRs: it goes into
   the triage note, not a comment of its own (the maintainer: "can we include the failing checks in triage, does it
   make sense?", then "yes"): the pass edits the current triage note in place (an edit notifies nobody) and adds or
   updates its "Failing checks" section, one fold per check; a check that turns green leaves the section, and the
   section goes when none is left; with no triage note yet (no review ran, or the author is not reviewed) it posts
   one comment of its own in the same shape, folded into the triage note when the next one is written. Never a
   change request or a lock. Your PRs: on the card under the red check's pill, with Copy as prompt and Send to channel, nothing on
   GitHub. Counted toward the daily limit; Not reviewed authors and repos get nothing; a setting "Investigate failing
   tests", on by default, global and per repo or author in rules. The triage note names it ("test X fails: see the
   comment"). Example to build to, accepted ("lgtm", as posted on accounts #159): `~/Workspace/pr-watch-tools/specs/pr159-test-investigation.md` (accounts #159, 2026-10-04: a
   Kafka test container segfault at launch, infra, re-run; trivy findings from main's poms; about 4 min and 25 calls).
   A failing check that is not required (trivy in audit mode) gets the same reading, said as "does not block the merge".
   Tests: a red required check queues one pass per head; a green rerun deletes the comment; a flaky red
   (attempt 2 green) says flaky and suggests no code change; a private one writes to the card only.

10. **Merged PRs stay on the page for a day, in violet: × removes the card, Delete remote branch deletes its branch.** *(M · feature)* The maintainer: "I want
    to see merged branches in Quiet section, with an expiration period configurable in settings, default 1d, but also
    with a delete button", "and in my prs as well, want to see merged PRs", "not branches", "I see it as violet/purple
    shade like github", then "I want a separate Delete remote branch button in the card title, when it's merged,
    with a confirmation dialog"; Delete removes the card only, nothing on GitHub (asked: "Remove the card"). Today a PR leaves
    the page the moment it merges. Now: a PR the dashboard would have shown as a card (the same repos, authors and
    rules as the open ones) that merged within `merged_keep` (Settings → General, "Merged PRs stay for"; default 1 d;
    a time field with presets and a number in min or h as every other, config.json in seconds; 0: never shown) shows
    folded in Quiet ("Quiet · approved, drafts, merged"), and your own in My PRs as a last group "Merged", folded, after
    the others. Its card: GitHub's merged purple on its edge and in a word "Merged" on its first line, "merged 14:41 by
    <login>", the title opens it on GitHub; no Review now, no queue, no channel. A × on it ("Remove: takes it off this
    page; nothing changes on GitHub") removes it at once; the removed ones are kept in the state folder so a restart
    does not bring them back. The colour is one token per theme in ui/tokens.css (`--merged`; GitHub: #8250df light,
    #a371f7 dark), tuned to the gallery's contrast checks in every theme. The read: one GitHub search per read of the
    page for the watched repos' PRs merged since now − merged_keep, through prwatch.gh; none with merged_keep 0. Merged
    PRs never start a pass and never notify. setup.RULES gets the rule; the tour's Quiet and My PRs stops, the docs
    (PR cards, My PRs, Settings → General) and the gallery's states follow; DECISIONS gets the rule with the
    maintainer's words. Tests (injectable clock, fake gh): a PR merged 2 h ago shows in Quiet with the word Merged; one
    merged 2 d ago does not, and does with merged_keep 3 d; your own merged PR shows in My PRs' Merged group; × removes
    it and it stays gone after a restart, with no gh call that writes; merged_keep 0 reads nothing.
    Delete remote branch: a button on the merged card's title line (both places), red as every destructive button,
    only while the PR's head branch still exists on GitHub and lives in the same repo (not a fork). It asks first, in
    the Shut down dialog's layout: "Delete <branch> on GitHub?", what it does (the remote branch only; your local
    branch and the PR stay), commits on it that were pushed after the merge (named, the button then says so), and any
    open PR whose base it is (GitHub closes those: the button is not offered then, its hover says which PR); Cancel
    has the focus, Delete branch is red. Done: the card says "branch deleted" and the button goes; a branch deleted
    elsewhere shows the same. One prwatch.gh call (the refs API), never retried after it reached GitHub; a refusal
    (no right, protected branch) is one line on the card and one Errors record. Only on the Mac, never from the phone.
    Tests add: the button shows only for a merged PR whose branch exists in the repo; Cancel deletes nothing; Delete
    makes one DELETE call to that ref and the card says "branch deleted"; a branch that is another open PR's base gets
    no button; a fork's branch gets none.

11. **A teammate's open comment on your PR shows on its My PRs card as a finding; Auto-fix tells your session.**
    *(M · feature)* The maintainer (2026-10-06): "does pr-watch detect new comments to be addressed?" (no: My PRs knows only
    its private review's findings; others' PRs get a "Changes requested" mark from bin/cardread.py), then "and yes
    queue comment fixing" to these three lines: what you'll see: a teammate's open comment on your PR shows on its My
    PRs card as a finding, marked "from <login>", with the same status menu and Copy as prompt; a change request turns
    the card amber with "Changes requested by …". What happens by itself: each check reads the PR's open comment
    threads; with Auto-fix on, a new comment is sent to the session on your branch, like a finding. What stays:
    pr-watch never answers or resolves a teammate's comment on GitHub; you or your session do. Spec: at each check,
    for each PR of yours, the unresolved review threads whose first comment is not yours (GraphQL reviewThreads, as
    bin/watch-prs.py THREAD_LIST reads them; only when the PR's updated time moved, so a quiet PR costs no read), and
    the latest review state per reviewer (CHANGES_REQUESTED). Each thread is a finding of its own group "From
    reviewers" under the private review's: "from <login>", path:line (a link to the thread on GitHub), its comments
    (the last 3, older folded), "outdated" when GitHub says so; your reply last: "answered, waits for <login>"
    (muted, not counted); resolved on GitHub: it leaves the card. The status menu marks it here only. Copy as prompt
    and Copy all as prompt include it with its URL and the path:line. The card's state counts these with the private
    review's open findings ("2 findings"); a change request outranks it: amber "Changes requested by <login>" until
    that reviewer approves or dismisses. Auto-fix: a new thread or a new comment on one goes to the session on the
    branch (bin/devtell.py's templates: who, where, the text, the URL), as a finding does; nothing is sent for your
    own comments. DECISIONS: "Teammates' comments on your PRs show on My PRs and go to your session", with the
    maintainer's words. The tour (My PRs) and docs follow. Tests: an open thread by another login shows "from
    <login>" with path:line and its text; one by you does not; a resolved one leaves; your reply last shows
    "answered" and is not counted; CHANGES_REQUESTED turns the card amber with the login; with Auto-fix on, a new
    comment is told once, an unchanged PR is not read again.
    Confirmed: "and yes queue comment fixing" (2026-10-06, to the three lines above).

12. **Each PR card shows its review's stages on one line: Next check, Queue, Get code, Review, Result; switching Auto review on checks at once.** *(M · feature)* The maintainer (2026-10-06): "when I toggle Auto-review, no idea what's
    going on, what is being prepared, what are the stages of autoreview, at what stage am I now? a line with points
    stages would be nice in the PR card". Today a switch flip only writes the setting (dashboard/server.py
    REPO_ACTIONS → the ctl): nothing starts until the next check, and the card shows the six steps
    (ui/cardsteps/) only once the pass runs. Spec: on every card automatic review handles (My PRs and others' PRs),
    under the first line, five points joined by a line: done green ✓, the current one blue with the page's spinner,
    waiting hollow; under each its name and a few words. 1 "Next check": "in 3 min · or Check now" (Manual: "Check
    now"), done "seen 15:10". 2 "Queue": the queue's own words (mineLineText: "2nd · after orders #147", "starts
    next", "starts at 09:00", quiet after a push), done "waited 3 min". 3 "Get code": from the start (background.start:
    the fetch or first clone into its checkout folder, the reviewer's session starting) to the Lock step: "fetching
    05cea1e", "starting the reviewer", done the short head. 4 "Review": "3/6 · reading the code" from the lock's step
    and WORK words (bin/reviewsteps.py), done its time ("6 min"); the six steps still fold open under the card as
    today. 5 "Result": "1 finding" amber, "Nothing found" green, a failed pass red with why. The line stays through the
    result until the next pass; a PR automatic review does not handle (its repo's switch off, over a limit) shows no
    line, its why as today. One module builds each card's stages from what the status already has (watcher's next
    check, queue entry, background record, lock or progress, last review), plus a "preparing" mark background.start
    writes until the Lock step. Behaviour: switching Automatic review, a repo's Auto review or My PRs' Auto review on
    starts a check at once, as Check now does (also from the panel and the phone; a check running: one more right
    after it); off starts nothing. DECISIONS: "A PR card shows its review's stages" and "Turning automatic review on
    checks at once", with the maintainer's words. Look, accepted: `~/Workspace/pr-watch-tools/mockups/stageline/
    stageline.png`, column B, 1 to 5. The tour (the My PRs and review queue stops) and docs (My PRs, Reviews) follow,
    with their pictures. Tests: each of the five stages drawn from a fixed status (the current one, the done ones'
    words); no line on a PR its repo's switch keeps from review; a repo's Auto review switched on starts a check, off
    starts none; Get code shows while the preparing mark is there and ends at Lock.
    Confirmed: "yes" (2026-10-06, to the mockup's column B, its words and "switching Auto review on starts a check at
    once").

13. **Moving a PR to the front of a full queue pauses a running review and starts it.** *(M · feature)* The maintainer:
    "moving an item higher in the review queue should pause the currently running worker and start a new worker for
    the higher item, in case when I want to move something from waiting for review into being reviewed quicker".
    Then: "if a job in the queue has no free worker to pick it up, and automatically it started reviewing a less
    important PR, and I have a more urgent PR to review, should I say 'sorry, my app decided that it is not your
    turn'". The rule is the one already settled for the working hours, "what you press runs now", extended to work
    already running: a pass that started by itself yields to one you asked for.
    Today Go first, Review now and a drag only reorder: "the pass that runs is never stopped" (DECISIONS), so a PR
    sent to the front waits for a free worker. Now, when that queue's workers are all busy and you send a PR to the
    front (Go first, Review now, a drag to the top, the panel's row): the press asks how (the maintainer: "we could also
    have a dialog providing options of handling this situation, for example pause or increase worker by 1"): "All 2
    PR-review workers are busy. Start <PR> now?" with three answers: "Pause <the review that started by itself last>
    and start it" (focused; no extra use; when every running review is one you asked for, it names the one you asked
    for first), "Add another worker and start it" ("3 reviews at the same time: more of your usage at once"; it counts as the raise the workers' own question
    asks, with its quiet time), and "Wait at the front" (today's behaviour). A box "Do this every time" keeps the
    choice (`auto_review.when_busy`: ask, pause, add, wait; Settings → Reviews changes it back). The panel asks in its
    rows, as its other questions. Look: `~/Workspace/pr-watch-tools/specs/workers8-accepted.png` (accepted: "lgtm") (3). Pause: the moved PR starts at once in that worker.
    Pause: pr-watch interrupts that session in its window (Esc, as you would; never during its own start-pass or
    end-pass: it waits for them), keeps the window and the session, and puts it first in the queue as "Paused"; when
    a worker frees it goes on in the same session (pr-watch types "continue"), its work kept. Paused time does not
    count toward its time limit. On others' PRs its "reviewing" lock stays on GitHub with "paused: another review went
    first", so nothing merges half-reviewed. A card shows "Paused · goes on next" with Go first and Stop. Only your
    press pauses; an event never does. Pause by hand too (the maintainer: "now that we can do it, I think a button
    somewhere in the queue on the job should be there, for pause"): each running row of the Review queue (and the
    panel's row) has Pause; it frees that worker at once, so the next queued PR starts; the paused row shows "‖ paused
    at 19:12 · goes on next, in its own session" with Resume and Stop. Resume puts it first and, with every worker
    busy, asks as the busy dialog does. A card of a paused PR says the same. Look: `~/Workspace/pr-watch-tools/specs/workers8-accepted.png` col. 4 (accepted: "I like it"). Every row of the Review queue (here and in the panel) puts its mark (place
    number, spinner, pause) in the middle of the row's height, and the pause mark is two bars with a clear gap, a little smaller than the spinner (10 × 12 px); a paused row's state line is in the pause mark's amber, as a running row's is in the spinner's blue; the title stays the PR's blue link on every row ("color of the text to match the pause", then "the title is the same always, for those waiting and those running, should we keep it same for pause?") (the
    maintainer: "I wish the icons were more centered, number, spinner, pause, and pause a bit wider gap between lines",
    then "the pause is still not centered with the spinner, and the number"): one 18 px column, each mark centered in
    it both ways; the inline spinner's margin-right (svg.spin, meant for text) is 0 there. DECISIONS: "A card in line has Go first" and "Review now follows the rules of
    an event" change their "never stopped". Tests: with 1 worker busy, Go first on a queued PR pauses the running one
    (Esc sent, status Paused, lock kept) and starts the moved one; when it ends, the paused one goes on in its own
    session; a press during end-pass waits for it.

14. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
    overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
    now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
    Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
    Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.

15. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
    be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
    confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
    sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
    does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
    `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

16. **Notifications in the header, Automatic review on the Repos heading, the picker in the control bar.** *(M · polish)* The maintainer: "move
    notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
    buttons". Notifications becomes a bell button next to ⚙ (slashed when off); the Automatic review switch sits on the
    Repos heading in the same column and words as each repo's Auto review. The interval picker moves into the control bar (with delimiters); the status stays in the header. Also the seven pieces from the dropped status pill (after hours, Manual, shut down, the picker's menu, the area names).
    Look:
    `~/Workspace/pr-watch-tools/specs/switches-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/switchesmove.md`.

17. **Themes by family with Light · Dark · Auto, and a GitHub theme.** *(M · polish)* The maintainer: "add a github
    theme somewhere in the queue, dark light, and segregate colored themes by dark and light, or maybe have them in
    the picker same row, for the same theme with different modes", picked B, then for Settings "figure out an elegant
    solution ... don't take too much vertical space, don't stack them vertically", then "ok, but its big change and
    low priority". New: GitHub Light and GitHub Dark, in GitHub's own Primer colours (canvas, foreground, accent,
    success, attention, danger), tuned to the contrast checks. The themes become families: Plain (Light, Dark),
    GitHub (Light, Dark), Spring (Light = Spring, Dark = Spring Night), Ocean Breeze (light only), Cosmic and
    Steampunk (dark only); a family with both modes also has Auto (its Light by day, its Dark by night, as macOS);
    Plain · Auto is today's Auto (the default; ui.json keeps "auto" and the old ids as they are). The header's picker:
    one row per family, its swatch, name and hint, and Light · Dark · Auto buttons on the row, only the modes it has
    (look: `~/Workspace/pr-watch-tools/specs/themepick-accepted.png`, B). Settings → General: one row of family tiles
    (a preview split light/dark when it has both, a ring on the chosen one, names wrap, never cut) and under it one
    Mode control for the chosen family, its missing modes greyed with why ("Cosmic is dark only") (look:
    `specs/themesettings-accepted.png`). The menu-bar panel and the phone follow. DECISIONS: "Themes" and "The theme
    picker has two groups" change with these words; the theme preview picture and themes.png gain GitHub. Tests: every
    family and mode in the gallery's contrast check; Auto follows the OS for each family; an old ui.json id still
    loads; no cut tile name at 600 px.

18. **A PR card's actions in one bar at its foot; each finding's two on one row under it.** *(M · polish)* The
    maintainer (2026-10-06), on a repo's card: "buttons are all over the place": 9 controls in 6 places
    (Review now on the title line, Reopen terminal and Export in a fact line, Copy and Close in the channel box, Copy
    as prompt and the mark select on the finding's right, Auto-fix and Copy all as prompt at the foot). Spec: one bar
    at the card's foot, above it a 1 px line: the Auto-fix switch left; right: Review now (the primary button), Copy
    all as prompt, and ⋯, a menu with the rare ones (Reopen terminal, Export, and any other card action of that kind).
    The menu floats over what is below it, as the header's interval menu does: the card keeps its height; near the
    window's bottom it opens upward; Escape or a click outside closes it; arrow keys move in it. Each finding: its
    text and code first, then one row: who was told and when on the left (muted), the mark select and Copy as prompt
    on the right. No button stays on the title line or in a fact line. Others' PRs' cards follow the same rule with
    their own actions. On a phone the bar wraps under the switch. Look, accepted ("yeah", A over B, then the menu
    floating, not growing the card): `~/Workspace/pr-watch-tools/mockups/cardactions/cardactions.png`, column A (the
    channel box is gone there because Channels retire is queued; while it is still on the card, its Copy and Close
    stay in it). The tour and docs (My PRs, their pictures) follow. Tests: a card's actions are in its foot bar and
    none on its title line; ⋯ opens a menu that does not change the card's height and closes on Escape; each finding
    has its select and Copy as prompt on one row under its text.
    Confirmed: "yeah" to A (2026-10-06), and the ⋯ menu floats over the cards below, as asked ("should the popup
    expand the card?": no).

19. **PR Watch knows the skill edits it took in; only a real clash is discussed, with the session that made it.** *(L · behaviour)* The maintainer (2026-10-06), after four "kept both versions" warnings: "PR watch should not be mentioned in the skills themselves, but when the skills are changed PR watch should be aware of those changes, and if any conflicts arise with the new changes and the pr-watch app, open a discussion with the session, and if necessary wait for my input on this matter". Spec: ~/Workspace/pr-watch-tools/specs/skill-edits-aware.md
    Confirmed: "yes queue it"

20. **PR Watch pauses by itself while it can't reach GitHub or Claude, and goes on when the health check is green.**
    *(L · behaviour)* The maintainer (2026-10-06): "if connection disappears assume it's paused, to avoid a multitude of
    errors", "when connection reappears resume", "make everything everywhere graceful, pr-watch & devboard I mean",
    "resumed automatically if healthcheck is green", "operations that don't require claude let them finish". What
    you'll see: one line, "Paused · can't reach GitHub since 12:36"; no new errors, no notifications. By itself:
    checks, reviews, rebases and the update check wait; a review cut off by the drop goes back in the queue; green
    again (GitHub, Claude's servers, Claude's login answer), PR Watch checks at once and the reviews go on; the
    errors from the drop close themselves. Stays: real errors with the network up show as today; no Pause button
    (Manual stays the only off switch). Sleep: time the Mac sleeps does not count toward a review's time limit
    ("what if mac goes to sleep"). Spec: `~/Workspace/pr-watch-tools/specs/offline-pause.md`.
    Confirmed: "yes go" (2026-10-06).

21. **Rules in four groups, the switches as built-in rules, checked on Save, with an effective settings grid.** *(L · feature)*
    The maintainer: "not represented intuitively, maybe we should group them and be able to drag them in the
    list, and validate if the rule order is valid ... autoreview can be a rule ... the toggle is just a heuristic, a
    shortcut", "how can we guarantee they are not contradictory?". Rules in Everyone, Each repo, Authors, Repo + author
    (the most specific on top and higher wins everywhere, a login over a group ("ok", "yes"); the order matters only between overlapping rules of one kind; no drag between groups, either way, refused with why: change a rule's repo or author and it moves to its group); each repo's Auto review and the Reviews
    defaults as locked built-in rules synced with their switches (a repo's off can be overridden by a more specific rule;
    the global Automatic review is the Everyone rule, overridden the same way: "I don't want to worry about global rules when I set a specific rule"); amber checks on Save (never applies, disagrees with, changes nothing);
    a repos × authors grid of what each PR gets, the deciding rule on hover. Replaces "Settings → Repos & rules: each rule
    reads as a sentence". Confirmed: "lgtm" (looks: specs/rules-groups-accepted.png, specs/rules-grid-accepted.png).
    Spec: `~/Workspace/pr-watch-tools/specs/rules-model.md`.

22. **PR Watch takes the dev board's look: quiet controls, three levels of text, light on the cards.** *(L · polish)*
    The maintainer, after the dev board's web mockup: "why does devboard spring night look nicer than the pr-watch
    style?", "it's more than that", then "the light effect as well, shining progress bars and icons". Same features,
    places and words; only the look changes, in every theme: regular weight by default (bold only for a card's title, a
    big number and the primary button); one primary button, calm switches and tabs, colour only for state; text in three
    levels (a new --faint); a card's tags become plain text with a coloured dot (no boxes inside boxes); section names
    small inside their cards; a 1 px edge and a faint top light on every card; progress bars in a gradient with moving
    stripes and a glow while they run; icons as tinted rings (done, waiting, running), a soft pulse on what is live,
    nothing moving with reduce motion; mono tabular numbers and aligned values. Look first: a mockup of the main pages
    in Spring Night and Light, accepted before the build. Reference: `~/Workspace/pr-watch-tools/specs/restyle-devboard-reference.png`;
    today: `specs/restyle-before.png`. Tests: the gallery's contrast in every theme; guards on bold and on boxes inside
    cards; no animation with reduce motion. Spec: `~/Workspace/pr-watch-tools/specs/restyle.md`.

23. **Move-out: health into a plugin.** *(S · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Health (the health check, bin/claudelogin.py, presence.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

24. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Your PRs' private reviews and Auto-fix (bin/selfreview.py, selfstart.py, selfrecheck.py, selfcriteria.py, selfdescribe.py, selfcarry.py, passfound.py, behind.py, autofix.py, localreview.py, dashboard/mine.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

25. **Move-out: rebase into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Auto-rebase and conflicts (bin/rebase.py, rebasenow.py, rebasestack.py, localbranch.py, rangediff.py, pushcarry.py, conflicts.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

26. **Move-out: cards into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The cards' read of GitHub (bin/cardread.py, authors.py, ticketkey.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

27. **Move-out: settings into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Settings, rules and switches (bin/listrules.py, switchhelp.py, the settings parts of setup.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

28. **Move-out: updates into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Updates (bin/update.py, ghreleases.py, jobfiles.py, jobwait.py, skillsync.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

29. **Move-out: reviews into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The background reviews (bin/background.py, review-status.py, passloop.py, passcard.py, passmark.py, reviewsteps.py, reviewactions.py, readsnow.py, startsoon.py, switchoff.py, sessionend.py, rogue.py, sessionhistory.py, sessionmemory.py, reviewmodels.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

30. **Move-out: the watcher into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The watcher (bin/pr-watchd.py, watch-prs.py): its cycle becomes the host's check hook, its parts the features' becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

31. **Move-out: the server's routes into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/server.py: each feature's routes in its folder (routes.py), the server a router that mounts them becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

32. **Move-out: the dashboard's pages into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/index.html: a shell; each feature's components under dashboard/ui/<feature>/, typed with JSDoc that tsc checks in the tests (no build step) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

## Later (parked, not in the queue)

- **The move-outs (26 items, no visible change).** Parked 2026-10-06 until builders run tests again: restructuring
  code with no test run is the likeliest way to break things silently (the maintainer: "yes"). Their texts:
  `~/Workspace/pr-watch-tools/parked/move-outs/`; moving them into `inbox/` with their numbers puts them back, in their
  order (parents first).

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.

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
  on each release tag in `../pr-watch-test` by the runner's tests job, beside the builds, never in the build folder;
  what fails comes back as an S · bug item. Builders write tests and run none until the suite is fast. Between commits run only the files you touched (`tests/run.sh test_x`).
  Two runs at once slow each other down: a server test can drop a connection under load; rerun that module before
  calling it a failure.
- Do not push this file while a build is running in `../pr-watch-dev`: it forces the build to rebase.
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
