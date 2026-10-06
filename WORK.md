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

Auto-rebase has one switch, not one per repo.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- **Up to 8 workers: the "% of a 5-hour window" in the question past 4.** Shipped without it: the app cannot read
  your plan's window (only Claude Code's keychain login can, at an unpublished address, as usage.py does). The line
  says only "about 410 MB on this Mac". Read the window that way, show usage in units instead, or leave it out?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **test_pages.Pages.test_the_tour_card_never_covers_what_it_lights_on_a_phone fails on v1.87.0.** *(S · bug)* Found by the tests job, the full suite on release v1.87.0 (2026-10-06 16:25), and it fails alone too. First error: AssertionError: Lists differ: [True, True, False] != [True, True, True]. Alone: `tests/run.sh test_pages.Pages.test_the_tour_card_never_covers_what_it_lights_on_a_phone`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

2. **test_pages.Pages.test_the_tour_lights_one_element_at_a_time_and_walks_by_keys fails on v1.87.0.** *(S · bug)* Found by the tests job, the full suite on release v1.87.0 (2026-10-06 16:25), and it fails alone too. First error: AssertionError: Lists differ: [True, True, False] != [True, True, True]. Alone: `tests/run.sh test_pages.Pages.test_the_tour_lights_one_element_at_a_time_and_walks_by_keys`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

3. **test_pages.Pages.test_settings_check_as_you_type_says_what_save_says fails on v1.87.0.** *(S · bug)* Found by the tests job, the full suite on release v1.87.0 (2026-10-06 16:25), and it fails alone too. First error: AssertionError: {'git[57 chars]d', 'check_interval': 'at least 30 seconds, or[1000 c…. Alone: `tests/run.sh test_pages.Pages.test_settings_check_as_you_type_says_what_save_says`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

4. **test_server.Dashboard.test_settings_gets_the_rules_save_applies fails on v1.87.0.** *(S · bug)* Found by the tests job, the full suite on release v1.87.0 (2026-10-06 16:25), and it fails alone too. First error: AssertionError: Tuples differ: (400,[162 chars]l', 'jira_site': 'starts with https://', '…. Alone: `tests/run.sh test_server.Dashboard.test_settings_gets_the_rules_save_applies`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Auto-rebase has one switch, not one per repo.** *(S · polish)* The maintainer, after v1.64.0: "no need for
   autorebase per repo", "just my prs autorebase that's it, cause I can rebase only my prs, at least I have the right
   only for that" (it never touched others' PRs; a switch per repo read as if it might). Take out each repo's Auto-rebase switch (Repos next to Auto review, Settings → Repos & rules,
   `repos[].auto_rebase`): the switch next to the My PRs title (and the panel's "Auto-rebase my PRs" row) alone turns
   it on or off for every repo; a `repos[].auto_rebase` an earlier version wrote is ignored and dropped on Save, and
   bin/switches.py keeps only what the other switches still need. Rebase now and Rebase all behind stay. DECISIONS:
   replace "Each repo has its own Auto-rebase switch" with this rule and the maintainer's words; the tour, the docs
   (Repos, Settings → Repos & rules, My PRs) and their pictures follow. Tests: no Auto-rebase switch in Repos or in
   Settings; a config with `repos[].auto_rebase.on: false` is rebased when the global switch is on, and the key is
   gone after a Save.
2. **The full suite: three tests job runs under 15 min, or cut more.** *(M · behaviour)* The first cut shipped (one
   bytecode cache per run, parts of 6): a background review test 7.5 → 3.0 s, a part of page tests 80 → 42 s;
   test_pages.Pages 1,471 → about 730 s and test_sessions.Background 1,009 → 476 s of work. Not yet timed whole: a
   builder's own full run was refused (2026-10-06, auto mode: "Interfere With Workloads"), so the tests job's runs
   are the measure (its minutes per release in queue.log; "== budget" now says the tests' minutes first). Three
   releases in a row under 15 min: done; write the minutes into tests/run.sh, docs/development/README.md and WORK.md's
   rules. Else cut next, class by class: the cards' read each dashboard start makes (1.3 s, 42 fake gh calls; once per
   starting state, as tests/installs.py does for install.sh), the longest jobs first (test_pages.Pictures: minutes,
   one test), larger parts for classes with a class setup. Every assertion stays.
   Confirmed: "yeah but 44 min for the full suite? even our services run under 15 min" (the item this finishes).
   Spec: `~/Workspace/pr-watch-tools/specs/suite-15min.md`.
3. **A channel's repo side says when its sessions are on another branch than the PR's.** *(S · polish)* The
   maintainer, on billing #69's card (2026-10-06): "why is nothing happening". The box said "billing: busy" and,
   under it, "No Claude session on feature/API-3853-voided-paid-bet: the next one you open there is told at its first
   prompt": API-013 (busy) and API-018 (idle) ran in the billing folder, on feature/API-3853-reopened-acca, so the
   finding waited for nobody while the side read as busy. The "yes" was to this look:
   `review: idle · billing: API-013, API-018 on feature/API-3853-reopened-acca, not this PR's branch` and, under
   it, `The finding waits for a session on feature/API-3853-voided-paid-bet; the first one you open there gets it.`
   Spec: the repo's side (bin/channelsides.py, dashboard/ui/channel/channel.js SIDE) knows each session's branch (the
   git branch of its folder); when none of its sessions is on the PR's head branch, the side reads
   "<alias>: <names> on <branch>, not this PR's branch" (several branches: "on other branches", each in the title)
   instead of busy or idle; one on the PR's branch: busy or idle as today. The Telling line's "none" case (TELL.none)
   reads "The finding waits for a session on <branch>; the first one you open there gets it." ("findings" when
   several are open). Delivery is unchanged (DECISIONS: "pr-watch tells the Claude session on your PR's branch").
   The tour and docs (My PRs' channel box) follow if they show these lines. Tests: a side whose two sessions sit on
   another branch shows their names, that branch and "not this PR's branch", not "busy"; one on the PR's branch shows
   busy or idle; the none line says "waits for a session on <branch>".
   Confirmed: "yes" (2026-10-06, to the two lines above).
4. **"Default" in Settings says what it is: "Default (Opus 5.5)", "Default (high)".** *(S · polish)* The maintainer: "I
   want to see next to default in parenthesis what is the default" (Review with and Effort both read "Default"). The
   model from Claude Code's settings, else the one pr-watch's last background session ran with; the effort from
   `effortLevel` in Claude Code's settings; "Default (Claude Code's)" when neither is known. Spec:
   `~/Workspace/pr-watch-tools/specs/default-says-value.md`.
5. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
   overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
   now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
   Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
   Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.
6. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
   be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
   confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
   sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
   does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
   `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

7. **A failing test check gets a short pass that investigates and suggests a fix.** *(M · feature)* The maintainer: "if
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
8. **Merged PRs stay on the page for a day, in violet: × removes the card, Delete remote branch deletes its branch.** *(M · feature)* The maintainer: "I want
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
9. **Buy me a coffee keeps its words while the header has room.** *(S · polish)* The maintainer: "why is buy me a
   coffee button small? doesn't it have enough space?" (a window about 1000 px wide, half the header row empty, the
   button a bare cup). index.html shrinks it to its icon at a fixed width (`@media (max-width: 1239px)`), and also
   whenever the Update button shows or in Manual, whatever room is left. Now it shrinks only when its words would not
   fit on the header's one row (measured: a ResizeObserver on the header, or a container query on the header's own
   width), with the same rule for the Update button's words; the hover keeps the full label. Tests: at 1000 px with
   the update button shown the words show when they fit; at 700 px the icon alone.
10. **Notifications in the header, Automatic review on the Repos heading, the picker in the control bar.** *(M · polish)* The maintainer: "move
    notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
    buttons". Notifications becomes a bell button next to ⚙ (slashed when off); the Automatic review switch sits on the
    Repos heading in the same column and words as each repo's Auto review. The interval picker moves into the control bar (with delimiters); the status stays in the header. Also the seven pieces from the dropped status pill (after hours, Manual, shut down, the picker's menu, the area names).
    Look:
    `~/Workspace/pr-watch-tools/specs/switches-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/switchesmove.md`.

11. **Moving a PR to the front of a full queue pauses a running review and starts it.** *(M · feature)* The maintainer:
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
12. **Themes by family with Light · Dark · Auto, and a GitHub theme.** *(M · polish)* The maintainer: "add a github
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

13. **PR Watch knows the skill edits it took in; only a real clash is discussed, with the session that made it.** *(L · behaviour)* The maintainer (2026-10-06), after four "kept both versions" warnings: "PR watch should not be mentioned in the skills themselves, but when the skills are changed PR watch should be aware of those changes, and if any conflicts arise with the new changes and the pr-watch app, open a discussion with the session, and if necessary wait for my input on this matter". Spec: ~/Workspace/pr-watch-tools/specs/skill-edits-aware.md
    Confirmed: "yes queue it"
14. **Rules in four groups, the switches as built-in rules, checked on Save, with an effective settings grid.** *(L · feature)*
    The maintainer: "not represented intuitively, maybe we should group them and be able to drag them in the
    list, and validate if the rule order is valid ... autoreview can be a rule ... the toggle is just a heuristic, a
    shortcut", "how can we guarantee they are not contradictory?". Rules in Everyone, Each repo, Authors, Repo + author
    (the most specific on top and higher wins everywhere, a login over a group ("ok", "yes"); the order matters only between overlapping rules of one kind; no drag between groups, either way, refused with why: change a rule's repo or author and it moves to its group); each repo's Auto review and the Reviews
    defaults as locked built-in rules synced with their switches (a repo's off can be overridden by a more specific rule;
    the global Automatic review is the Everyone rule, overridden the same way: "I don't want to worry about global rules when I set a specific rule"); amber checks on Save (never applies, disagrees with, changes nothing);
    a repos × authors grid of what each PR gets, the deciding rule on hover. Replaces "Settings → Repos & rules: each rule
    reads as a sentence". Confirmed: "lgtm" (looks: specs/rules-groups-accepted.png, specs/rules-grid-accepted.png).
    Spec: `~/Workspace/pr-watch-tools/specs/rules-model.md`.
15. **PR Watch takes the dev board's look: quiet controls, three levels of text, light on the cards.** *(L · polish)*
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
- The full `tests/run.sh` runs the tests side by side (about 36 min at `TEST_JOBS=4`, measured 2026-10-05;
  `TEST_JOBS=1` for one at a time). Each test class may be split into parts that each set up again (an install is
  copied, one Chrome per part): a test never relies on what an earlier test changed.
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
