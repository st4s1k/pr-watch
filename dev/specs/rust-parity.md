# PR Watch in Rust: what the old app did, and what Rust lacks

Parity check of 2026-11-02 (item "Parity check"). Method: four readers walked `bin/` (every folder and the loose files),
`dashboard/ui` (every address and field a component reads), the config keys (`config.example.json`, a live config and
the 20 Oct support bundle: every key is named in Rust, so no key is unread by name; the model per kind rows are read
through `auto_review.models.<row>`) and Settings (the old page from git history). Each line is marked `in Rust` (with
its place), `missing` or `unsure`, by reading the code and its tests; no `prw` was run on a live setup (part 2 below did: every `unsure` line is now settled by a run). The route list
matches: every address the page calls has a Rust route, except the old setup address (`/api/setup/*`), which /setup
replaces on purpose. Not repeated here: the check panel (item rust-check-steps-whole).

Settings reset by the switch (found 2026-10-31): Rust's Save writes only what the form posts (settings/src/check.rs),
so groups, rules, reference repos, per-repo switches and short names go when a form leaves them out; the switch's
carry.rs copies only per-PR marks. Both are in item rust-parity-settings-keep.

## The run of both apps (2026-11-06, item "Parity check, once")

Method: one fixture folder of `tests/fixtures/` (what the old Python tests use) feeds both apps on the same fake gh, fake
claude and fake tmux, with the same clock. The old app is read as its tests read it (the cards' read, then
`dashboard/server.py`); `prw` is read through its own `serve`, once its first check is done. Both answer the same
addresses, so the same views are cut from each: every PR's row (turn, reason, check state, draft, lines, author, title),
the header's numbers, the sessions listed, the notices and every call that changes GitHub (and, with a fake Jira, Jira). Part 3
adds the screens (`tests/parity_screens.py`: Settings' data `/api/config`, Activity, the panel `/api/summary`, Health, Usage,
What's new, My tickets), cleaned of what differs by run alone (the sandbox's folder, its id, clock readings, the fake Jira's
port), and a second check after a push. A place only one app has is a difference too (`(absent)` on the other side). The old
app wins every difference.

Run it: `tests/parity_run.py <scenario> <prw>` (JSON with both views and `differences`). A scenario is a fixture folder, or a
name of `tests/fixtures/parity-scenarios.json` (a fixture and the switches it runs with, set in the one config both apps
read; background sessions get a stub `pr-review` skill). The old app runs the watcher's check once (`bin/pr-watchd.py`)
before the cards' read, so what a check posts, merges and starts is in its view; `prw` runs its own first check. The test
is `crates/prw/tests/testsuite/parity_both.rs`. The fake gh answers `prw`'s reads of a repo from the same fixtures
(`tests/fake-gh/rustreads.py`: the numbers of the open PRs, the batch of PR nodes, a head's failed runs), so no fixture is
written twice. The run lists the calls the fake could not answer (`unanswered`); the three it first found were fixed in the
kit (`gh run list --commit`, `gh api rate_limit`, one PR's conversation), so a difference is never the kit's gap. Each
scenario takes about 15 s for both apps.

Scenarios (all one repo `acme/api` unless said; "mine" = your PRs):

| Scenario | Fixture and switches | From the old tests |
|---|---|---|
| `parity-quiet` | your PR #199, a teammate's draft #212; defaults | nothing to differ on, the base case |
| `default` | the old kit's 8 PRs of 2 repos; defaults, background off | the kit every old test starts from |
| `parity-merge` | five PRs of yours (approved and green into main, another base, no approval, a failing build, a draft); Merge on, Auto review off | test_mergestep |
| `parity-mine-auto` | six PRs of yours (changes requested with a thread, waiting, conflicting, failing, a question and a running build, a draft); background on, Merge on | test_conflicts, test_checkrerun, test_sessions |
| `parity-reviewed-quiet` | seven teammates' PRs with your GitHub history (approved at head, change request on an older head, change request at head, your comment and the author's answer, asked for review, a draft you commented on, someone else's approval); Auto review off | test_watcher, test_sessions |
| `parity-reviewed-auto` | the same seven; background on | the same |
| `parity-tickets` | `parity-quiet` with your PR #199 named `API-7`, and a fake Jira (`jira.json`, answered by `tests/fake-gh/fakejira.py`: the sprint's story, its subtask, two more stories) | test_mytickets, test_jira |
| `parity-reviewed-push` | the seven again, background on; then a teammate's push to #302 and #303, and the second check | test_watcher, test_sessions |

Part 3 kit changes (so a difference is never the kit's gap): a fake Jira over HTTP (both apps reach Jira at the config's
`jira_site` with the login file, so the item's "fake `acli`" was the wrong fake: `acli` is only in `bin/guard`); a short
sandbox folder (`/tmp`: a session's socket path holds 104 bytes and macOS' temp folder used 82 of them, so every session
`prw` started died at once, which hid Rust's review writes); the fake claude now does the pass for a session `prw` started
(`prw review start-pass`, then `end-pass`, the old app's "two" mode) with a comment verdict for both apps; the fake gh answers
one PR's REST read (`gh api repos/<o>/<n>/pulls/<N>`), the branch list `prw` reads to find a ticket's branch, and the
`[.a,.b]|@tsv` form of `--jq`; Rust's sessions are waited for until they stop writing.

**Not run, and why.** *Git pushes and rebases* are run since item "The parity run gets a local git remote" (below). *Settings, rendered*: the old page draws its rows in JavaScript from `/api/config`, `prw`'s
`/settings` is server HTML with its own rows; their data is compared (below), their rows only by two browser runs, which this
item leaves to the `settings-vs-docs` topic (the page against `docs/configuration`). *The old app's memory* (`state-seed/`):
as in part 2. *Jira moves with a session*: the scenario has no session on a ticket.

## Git in the run (2026-11-06, item "The parity run gets a local git remote")

A scenario of `parity-scenarios.json` may carry `git` (`tests/parity_git.py`): in each app's sandbox a bare remote with main, a
branch for each PR (the fixture's head is set to its commit), a later commit on main that leaves them behind or in conflict, and
the repo's `folder` pointed at a clone. After each app the view lists the remote's refs (`remote`): a commit's sha holds the clock,
so a ref says its tree, its commits since main, whether main lies under it and whether it moved from the PR's head. A push, a
rebase or a force push is then a difference of `remote.refs/heads/<branch>.*` and of `writes`. Scenario `parity-git-rebase`
(about 25 s): #310 one commit behind main, #312 in conflict, Auto-rebase on. Differences: the old app rebases #310 and force-pushes
it with a lease, posts its comment and asks for review again, `prw` does none (item rust-parity-git-rebase); the card of the
conflicting #312 and its session (item rust-parity-git-conflict). Not yet a scenario: a fix pushed with a lease (needs a session
that fixes; the push tests cover it).

## The table: each scenario, what differs, and the item (2026-11-06)

All eight scenarios run on the build at `6a6170395`. "Same" lines are the proof that a done item holds.

| Scenario | What differs | Item |
|---|---|---|
| `parity-quiet` | screens only (rows below) | the screen items |
| `default` | screens only. PR rows, writes, sessions and notices are the same: no check-state words differ, no review pass by itself with background off, turn and reason words alike, Auto-fix off on a new PR, no stale-guard write | done and proven: rust-parity-ci-no-checks, -background-off, -turn-words, -card-switches-off, -guard-hold-released |
| `parity-merge` | screens only. The merge of #199, no other merge, the merge line and what is missing alike | done and proven: rust-parity-mine-card-words |
| `parity-reviewed-quiet` | screens only. No session, no write, the PR with your change request listed | same |
| `parity-reviewed-auto` | screens only. No review by itself on a repo's first look, "your turn" 6 on both | done and proven: rust-parity-first-look |
| `parity-mine-auto` | the old app starts the private review of each PR of yours it has not met (`review-api-315`, "Private review runs", queued `auto`) and its timer window; `prw` starts none ("No private review of this head"); the merge line follows ("waits for its private review" against "waits for an approval") | rust-parity-private-review-start |
| `parity-reviewed-push` | after the push, both lock #302 and no other PR; the card words differ: "Reviewed at fe20000" against the whole 40-letter head, and #303 "New PR by <name>" against "Waits for a free worker · <name>"; the old app edits the lock one more time; the old app has the `pr-watch-timer` window, `prw` none; the session names differ (below) | rust-parity-second-check-words |
| `parity-tickets` | Jira: `prw` moves API-7 to Pending (`POST /rest/api/3/issue/API-7/transitions`), the old app writes nothing and shows a Start button; the sprint's note counts 3 (with the subtask), `prw` 2; the group id has the sprint's name in it; `assignee` is empty; `decisions`, `stage` and `checking` exist only in `prw`; "read from Jira 16:56" against "as of 16:56" | rust-parity-tickets-rows, rust-parity-jira-move |

Screens, in every scenario (the same eight times):

| Screen | What differs | Item |
|---|---|---|
| Panel (`/api/summary`) | the old app has `interval` (60) and `presets` (manual, 1 min, 5 min, 15 min, 30 min, 1 h) for the header's check buttons; `prw` has neither; `update` is null on the old app, an object on `prw` (its update line, here "the current branch has no upstream") | rust-parity-panel-and-activity |
| Activity | the old app lists the kinds `config`, `guard`, `review`, `update` and no item on a fresh install; `prw` lists `pass`, `push`, `reply` and a line for its own check ("checked 1 repos, 7 PRs") | rust-parity-panel-and-activity |
| Health | the old app's checks are `watcher`, `repo:<name>`, `login:<host>`, `background`, `state`, … with a red Watcher "not installed" in a sandbox; `prw`'s are `gh`, `config`, `login`, `repo`, `claude`, `folder`, `check`, `session`, … all "ok"; `ok` and `problems` (with a line and a detail each) exist only on the old app | rust-parity-health-ids |
| Settings (`/api/config`) | the old app sends `rules` and `defaults` for the Model and Effort of each of 10 kinds of session and the permission rules of its watcher; `prw` sends neither (its page draws its own rows). The config, the state folder and the other rules are the same | none: no reader after `python-goes`; the page's rows are for `settings-vs-docs` |
| Usage, What's new | the same | same |
| Session names | `review-api-302` on the old app, `review-BRANCH-302-api-302` on `prw`. Built later: names go scope first (`<ticket>-<repo>-<pr>-<state>`, `PRJ-1790-accounts-171-fix`); the word `BRANCH` where a PR names no ticket is asked in rust-parity-second-check-words | rust-parity-second-check-words |

Queued Rust items that leave the queue: none was waiting. The eleven items the part 2 table named (`rust-parity-first-look`,
`-background-off`, `-ci-no-checks`, `-turn-words`, `-card-switches-off`, `-mine-card-words`, `-guard-hold-released`,
`-tickets-start`, `-settings-keep`, `-settings-screen`, `-health-and-claude`) are in `done/`, and the scenarios above come out
the same for the words they fixed. `python-goes` and `jira-worklog-auto` are about other things.

New Rust items, one per group: `rust-parity-private-review-start`, `rust-parity-second-check-words`, `rust-parity-jira-move`,
`rust-parity-tickets-rows`, `rust-parity-panel-and-activity`, `rust-parity-health-ids`, `rust-parity-git-scenarios`.

## Queued items (one per group of gaps)

rust-parity-settings-keep, rust-parity-settings-screen, rust-parity-health-and-claude, rust-parity-main-ci,
rust-parity-card-pills, rust-parity-queue-lines, rust-parity-merged-list, rust-parity-merge-rules,
rust-parity-push-notes, rust-parity-rebase-extras, rust-parity-short-passes, rust-parity-team-comments,
rust-parity-review-staleness, rust-parity-tickets-start, rust-parity-sessions-and-self-check,
rust-parity-small-leftovers; from part 2: rust-parity-merge-guards, rust-parity-rebase-guards,
rust-parity-jira-foreign-story, rust-parity-write-guards. Their texts say which lines below they fix.

From part 2: rust-parity-errors-panel-reports, rust-parity-pause-rules, rust-parity-stuck-check-ends, rust-parity-small-state,
rust-parity-updates-look, rust-parity-export-log, rust-parity-author-names, rust-parity-chat-attachments, rust-parity-your-sessions,
rust-parity-rebase-tell, rust-parity-team-comments-2, rust-parity-waits, rust-parity-fix-sessions, rust-parity-review-news,
rust-parity-settle-verdicts, rust-parity-private-review, rust-parity-session-words, rust-parity-plan-limit-pass,
rust-parity-review-tools, rust-parity-page-fields, rust-parity-question-copies,
rust-parity-story-row, rust-parity-session-instructions, rust-parity-session-end, rust-parity-needed-told,
rust-parity-subtask-order; from part 3: rust-parity-card-recency (the first check's rust-parity-push-notes, -short-passes and -tickets-start also have ignored tests).
An item that needs the maintainer's choice first says `Decision first` and parks with that question until it is answered.

## Part 2 of the check (2026-11-03): settled by running prw

Method: each line below was run as `prw` with the fake gh, the fake Jira and real git on a temp remote (the end-to-end
kit in `crates/testkit` and `crates/prw/tests/testsuite/common`), and compared with the old Python (`bin/`). A gap found is
an ignored test that names its item; the item removes the `#[ignore]`. Built so far: part 1, the irreversible acts; part 2,
the 111 other `unsure` lines of Part A to D (rows below, tests in `parity_loop*.rs`, `parity_reviews*.rs`,
`parity_pushes*.rs`, `parity_tickets*.rs`); part 3 (2026-11-04): the Python commits after bf08b9309, the live bugs since
the switch, the spot-checks of the `in Rust` lines that named no test, and the questions as one quiz (below).

Guards of the irreversible acts (old app: `bin/minesteps.py`, `bin/automerge`, `bin/rebase`, `bin/reviewask`):

| Act | Old guard | Rust | Test or item |
|---|---|---|---|
| Merge | approval of the current commit | missing | rust-parity-merge-rules |
| Merge | base is the repo's main | different | act_merge_guards.rs, rust-parity-merge-guards |
| Merge | one PR per repo per check | different | act_merge_guards.rs, rust-parity-merge-guards |
| Merge | inside the working hours | different | act_merge_guards.rs, rust-parity-merge-guards |
| Merge | gh logged in as you | different | act_merge_guards.rs, rust-parity-merge-guards |
| Merge | head matched, never admin, never GitHub's auto-merge | in Rust | act_merge.rs |
| Merge | red required check, change request, Auto-merge off (global, per PR) | in Rust | act_merge.rs |
| Merge | GitHub's refusal kept, not marked merged | in Rust | act_merge.rs |
| Rebase push | lease on the head read, a lost lease changes nothing | in Rust | act_rebase_lease.rs |
| Rebase push | no commits by someone else on the branch | different | act_rebase_guards.rs, rust-parity-rebase-guards |
| Rebase push | inside the working hours | different | act_rebase_guards.rs, rust-parity-rebase-guards |
| Rebase push | gh logged in as you | different | act_rebase_guards.rs, rust-parity-rebase-guards |
| Rebase push | your own checkout has no unpushed work; the repo's check passes | missing | rust-parity-rebase-guards (no test yet) |
| Fix push | lease on the head read | in Rust | act_push_lease.rs |
| Fix push | card says "not pushed: pushed meanwhile" | different | rust-parity-write-guards |
| Fix push | only after the private review read the change | in Rust (push words): the review's own findings staged wait for a pass to read them; a pass that ends in any way lifts the wait | parity_pushes_b.rs |
| Reply post | once, in its thread, a comment never a review | in Rust | act_post_reply.rs |
| Reply post | thread read again, nothing posted when yours is there or a newer word is | in Rust | teammates_post.rs |
| Reply post | Post every reply switch | in Rust: push/src/reply.rs `not_changed_due` | post_not_changed.rs |
| Review post | verdict rules, dismiss at the end | in Rust | act_review_post.rs |
| Reviewer request | only PRs of PR Watch's ticket sessions | different | rust-parity-write-guards |
| Reviewer request | Ask for reviewers and Ask again switches | different (keys read by no code) | rust-every-setting-is-read |
| Reviewer request | inside the working hours, only the rebased ones asked again | missing | rust-parity-rebase-extras |
| Jira write | only by PR Watch's code, never a session; a move only from To Do or not out of done | in Rust | act_jira_move.rs, tickets_jira.rs |
| Jira write | nothing for a story that is not yours or its subtasks | different | act_jira_foreign.rs, rust-parity-jira-foreign-story |
| Jira write | create once, a likely duplicate waits for your answer | in Rust | act_jira_create.rs |

## Part 3 of the check (2026-11-03): the "in Rust" lines that people see, run once

Method: as part 2, and in both directions. First the GitHub writes: every write call of the old app (`bin/`: `gh api -X`,
`gh pr merge/edit`, `requested_reviewers`) against every write call of Rust (`crates/`). Built so far: part 1, the GitHub writes.
Left for the next parts: the Git pushes and Jira writes beyond part 2's table, then the buttons and menus of each screen.

| Write | Old app | Rust | Test or item |
|---|---|---|---|
| Review lock, its refresh, its dismissal | review-status.py, prwatch.py | in Rust | act_review_post.rs, reviews_lock_note.rs |
| Verdict, comments, closing note | watch-prs.py | in Rust | act_review_post.rs |
| Triage note, older notes deleted | watch-prs.py:755 | in Rust | reviews_words.rs |
| Reply in its thread | teamcomments/post.py | in Rust | act_post_reply.rs |
| Merge | automerge/merge.py | in Rust | act_merge.rs |
| Review requested | reviewask/request.py | in Rust | pr_merge.rs |
| Failed check run again | checkpass | in Rust | pr_merge.rs |
| Merged PR's branch deleted | server | in Rust | pr_merge.rs |
| Base of a PR on a merged PR moved to main | rebase/basemerged.py | different (Rust never changes a base) | act_base_change.rs, rust-parity-base-change |
| Failing checks in the triage note or a comment of its own | checkpass.py | in Rust (comment of its own); question: the triage-note section | rust-parity-review-staleness |
| Conflict suggestions as one comment on others' PRs | rebase/conflictsteps.py | in Rust | rust-parity-review-staleness |

A write that Rust makes and the old app never made: none found; every Rust write above has an old one.

Run in part 2: one rebase run at a time (line 285, missing: rust-parity-rebase-tell); resolving threads (line 189: after a push the session is not told to settle them, missing: rust-parity-push-notes; Rust resolves none, as before).

### Part 2 results: every `unsure` line, settled by a run (2026-11-03)

Counts (111 lines, 36 of the loop group, 36 of reviews, 23 of pushes, 16 of tickets): in Rust 25, missing 53, different 22, not a Rust thing 7, cannot run cheaply 4. A test that passes is the evidence of an `in Rust` line; an ignored one names its item. Line numbers are of this file before part 2 (the lines above now carry the verdict).

| Line | Folder | Verdict | Evidence | Item |
|---|---|---|---|---|
| 111 | activity | different | `a_session_is_exported_as_the_turns_of_its_claude_log`: Export writes the terminal screen (a title and an empty block), not prompts, answers and commands from the Claude log | rust-parity-export-log |
| 137 | cards | different | `a_card_names_the_opener_by_display_name`: authorName is the login ("ann"), not "Name of ann"; no Recent list either | rust-parity-author-names |
| 149 | chat | missing | `a_message_keeps_the_files_sent_with_it_where_the_session_can_read_them`: /api/chat/send takes only text; the files in the request are dropped, nothing is kept | rust-parity-chat-attachments |
| 176 | devsession | missing | `your_own_claude_sessions_are_listed_with_their_folder_and_name`: a live session file in ~/.claude/sessions gives an empty /api/sessions list | rust-parity-your-sessions |
| 182 | errors | missing | `gh_logged_out_on_two_repos_is_one_notification`: two repos, one cause, two notifications | rust-parity-errors-panel-reports |
| 210 | health | different | `a_failing_step_is_logged_once_in_half_an_hour`: Rust writes "reading orders failed: ..." at every check (6 lines in 6 checks); the old app wrote one, then again after 30 min | rust-parity-small-state |
| 236 | netpause | different | `a_drop_under_a_minute_shows_no_pause`: the header shows the pause at the first failed look (existing `github_unreachable` shows the same) | rust-parity-pause-rules |
| 238 | netpause | in Rust | `a_drop_leaves_no_error_record_and_the_stuck_limit_never_counts_it`: no Errors record during the pause or after it, so nothing is left to close | - |
| 244 | newticket | in Rust | `presses_of_create_at_the_same_moment_send_one_create`: four presses at once, one create in Jira | - |
| 245 | newticket | in Rust | `a_ticket_made_by_the_new_ticket_chat_is_never_planned_by_itself`: with Plan by itself on, the other story gets its plan session, the created ticket gets none | - |
| 250 | phone | missing | `the_phone_switch_is_written_to_the_settings_log`: on and off leave settings.log empty | rust-parity-small-state |
| 295 | refs | missing | `a_failed_reference_fetch_is_in_the_errors_panel_and_its_recovery_is_told`: refs.json records "folder not found", Errors stays empty | rust-parity-errors-panel-reports |
| 297 | refs | missing | `two_syncs_of_the_reference_repos_never_run_at_once`: two fetches at once run 3 git commands side by side (a git wrapper logs start and end) | rust-parity-small-state |
| 313 | reviewask | missing | `ask_for_reviewers_that_gets_no_answer_goes_to_the_errors_panel`: HTTP 502 on the request leaves the log line "no reviewer asked", no Errors record | rust-parity-errors-panel-reports |
| 333 | reviews | missing | `a_rogue_session_is_in_the_errors_panel_at_each_check`: Health names the rogue session, two checks later Errors is empty | rust-parity-errors-panel-reports |
| 347 | reviews | missing | `claude_missing_while_background_reviews_are_wanted_is_in_the_errors_panel`: with claude off the PATH and Auto review on, a check leaves Errors empty (Health has no claude line either) | rust-parity-errors-panel-reports |
| 352 | selfcheck | in Rust | `a_health_line_has_its_owner_and_rule_and_an_old_error_its_time`: lines end "· you · login" and "· app · error", an error line has "since 10:00 UTC" | - |
| 353 | selfcheck | in Rust | same test: an error first seen 30 min ago is green, one first seen over an hour ago and seen again 5 min ago is a problem | - |
| 356 | selfcheck | missing | `no_health_problem_while_paused_for_the_network`: during the pause /api/health is red with "gh cannot sign in on github.com: error connecting" | rust-parity-pause-rules |
| 357 | selfcheck | in Rust | existing `errors_health_activity_and_logs_report_what_prw_did` (green exit 0, red exit 1) and exit 1 in `a_health_line_has_its_owner_and_rule_and_an_old_error_its_time` | - |
| 362 | sessions | different | `a_session_name_has_no_character_tmux_refuses`: repo name "api.v2" gives "PRJ-1-api-v2-121-fix", the old name was "fix-PRJ-1-api-v2-121" | rust-parity-small-state |
| 372 | settings | missing | `a_config_that_does_not_parse_leaves_the_running_app_on_the_last_good_one`: after a broken config.json the running prw lists 0 repos instead of the last good one | rust-parity-small-state |
| 406 | statefolder | missing | `every_path_prw_leaves_in_the_state_folder_is_in_the_table`: a ticket start leaves checkouts/tickets/..., pr-watch.db-wal and pr-watch.db-shm that `prw paths` does not list. The test is the guard the old sandbox close was | rust-parity-small-state |
| 412 | stuckwatch | different | `a_stuck_check_ends_the_commands_it_started`: at the limit Rust says "stopped after 1 s" and goes on, but the check keeps running: its next gh calls (graphql) still come | rust-parity-stuck-check-ends |
| 413 | stuckwatch | in Rust | `a_drop_leaves_no_error_record_and_the_stuck_limit_never_counts_it`: a pause check ends at once and never reaches the limit (the look is bounded to 15 s a host, the limit is 600 s) | - |
| 461 | updates | missing | `a_release_published_minutes_after_the_last_look_is_found_by_a_quick_look`: the look at the start happens, a release published after it is not found (only the 6 h look, no ETag quick look) | rust-parity-updates-look |
| 466 | updates | different | `a_checkout_keeps_a_copy_of_the_skill_files_you_edited_before_the_release_replaces_them`: a checkout with an edited skill file is refused ("local changes would be overwritten"); the old app kept a copy in skill-edits and went on. The app (not a checkout) merges: existing `an_update_is_found_held_checked_swapped_and_its_skills_merged` | rust-parity-updates-look |
| 467 | updates | not a Rust thing | the binary is the app itself; the old bin/prw of a checkout (cargo build or the release's prw-<tag>) is dev side | - (question 4) |
| 468 | updates | not a Rust thing | the cut of Unreleased into a release is bin/release.sh, a dev tool; notes.rs only reads the sections (existing `a_release_shaped_as_the_job_makes_it_is_found_as_the_update`) | - (question 5) |
| 585 | codeswap, updaterestart, reapply | in Rust | existing `after_the_app_swapped_prw_serve_starts_again_from_the_new_app_on_the_same_port_and_token` (new code after an update) and `an_update_is_found_held_checked_swapped_and_its_skills_merged` (skills merged); no LaunchAgent exists any more | - |
| 607 | build-app.sh, release.sh | not a Rust thing | dev tooling (build the app and dmg, cut a release) | - (question 5) |
| 705 | cover | missing | `the_status_gives_the_time_of_the_last_try_of_the_page_s_own_health`: /api/status has `github: null`, so no triedAt (and no kind, hosts, asOf) for the cover | rust-parity-page-fields |
| 706 | workers | different | `raising_the_workers_past_four_asks_first_and_says_what_a_review_cost`: the answer has `ask {text, queue, n, yes}`, no `costs` list | rust-parity-page-fields |
| 737 | settings fields | different | `a_time_field_takes_a_number_typed_in_minutes`: the check interval is a `<select>` (a saved odd value stays in it), not a field you type in | rust-parity-page-fields |
| 773 | settings rules | missing | `the_repo_s_own_rule_is_a_row_of_the_rules_list`: with a repo's own Auto review off, the Rules box has no locked row for it | rust-parity-page-fields |
| 782 | settings label | not a Rust thing | `no_settings_page_has_a_launch_agent_label_field` passes: no page shows `label`; the LaunchAgent is gone. The key is still in defaults and checked on Save | - (question 6) |
| 136 | branchhold | different | no hold file: one state per PR, in an order (conflict, push, staged, rebase, ...); existing `a_rebase_waits_for_staged_fixes_and_follows_their_push` (rebase waits, then follows the push). The card says the state, not "the fixes job holds the branch" | - (question 1) |
| 164 | checksession | in Rust (fixed in this base) | existing `a_private_review_with_nothing_left_to_answer_closes_its_session` and `a_sessions_hooks_move_its_state_and_a_done_closes_it_and_a_finding_resumes_it`: both run green; a session with its done is closed at its stop, a clean private pass at the next check (commit abe123a11, item rust-private-review-session-ends). Timing differs from the old minute: closed at the stop, not a minute after | - |
| 206 | handed | in Rust | `the_review_has_no_word_to_answer_a_handed_change_and_the_fix_session_has`: the guard refuses `change-done`, `ack`, `comment` to a review, allows them to the fix session | - |
| 227 | myprs | missing | `the_private_review_keeps_the_ticket_criterion_by_criterion`: the findings file's `acs` rows are dropped, the card's review has no criteria table (severity and `ac` per finding are kept) | rust-parity-private-review |
| 232 | myprs | in Rust | `a_title_of_twelve_words_is_kept_whole_and_findings_get_the_next_ids`: the title is asked for (skill: 8 words), never cut or refused, as the old app; ids number on (existing `reviews_part_three_the_private_review_of_your_own_pr`: f3 after f1, f2) | - |
| 341 | reviews | in Rust | `a_pr_held_by_the_switch_is_taken_again_when_the_switch_goes_on`, `a_pr_held_by_the_size_limit_is_taken_again_when_the_limit_is_raised` (existing `reviews_part_one_...` for the daily limit and hours) | - |
| 343 | reviews | missing | `a_head_reviewed_with_nothing_new_since_is_not_taken_again` passes; `a_teammates_reply_after_your_review_at_the_same_head_puts_the_pr_in_your_turn` fails: a reply after your review at the same head leaves the turn "author" | rust-parity-review-news |
| 345 | reviews | missing | `a_message_to_a_session_carries_the_state_of_its_storys_prs`: the message to the fix session has no "PRs now" lines | rust-parity-session-words |
| 346 | reviews | not a Rust thing | `a_queued_pass_starts_from_the_serving_program_alone`: `prw serve` starts the pass by itself; no timer window exists | - |
| 384 | settle | missing | `a_finding_whose_fix_only_narrows_the_problem_is_refused` (closes false accepted) and `the_review_gives_its_verdict_on_your_sessions_answer` (no review word for a verdict) | rust-parity-settle-verdicts |
| 385 | settle | missing | `three_rounds_with_no_agreement_go_to_you`: four replies, the finding stays "debating" | rust-parity-settle-verdicts |
| 555 | eventnews, resolvedby, duringpass | missing | `a_thread_the_author_resolved_after_your_review_is_news` and the reply test above: neither is news, the turn stays "author". The check reads no review time and no `resolvedBy`. News lines once / news during a pass: not run (nothing to count while no news exists) | rust-parity-review-news |
| 556 | background, startfail, preparing, startsoon | cannot run cheaply | the start, workers and queues are in Rust (existing `reviews_part_one_...`). The "Get code" stage: the card's `queued.preparing` (clone / fetch / start) is never written; it shows only during the seconds of a first clone. A real item: a slow first clone and the card read during it | - |
| 558 | autohandled, autotakes, ... | in Rust | existing `automatic_review_queues_only_what_the_winning_level_starts` (per-author rules none / ask / full, repo switch) | - |
| 559 | reviewtools, selftools, fixtools | different | the list is the guard's word table per kind plus `--permission-mode dontAsk`: `a_review_may_read_and_search_but_not_browse_or_run_a_command_through_find`, `a_review_session_is_started_in_dont_ask_mode`, `a_review_is_started_with_the_skill_and_the_gh_and_git_reads` pass. Two old rules are lost: `gh pr view --web` is allowed, the spec pages (swagger.io, spec.openapis.org) are not readable | rust-parity-review-tools |
| 560 | selfreview, selfstart, selfrecheck, selfmark | missing (rest in Rust) | existing `reviews_part_three_...` (nothing posted, marks, staged fixes read). `a_recheck_is_told_what_changed_since_the_last_review`: self-start of a recheck names no earlier head and no range | rust-parity-private-review |
| 561 | selfnews, selfrefs, selfticket | missing (rest in Rust) | ticket edit and reference-repo file change: in Rust (`reviews_out_of_date.rs`: `a_private_review_goes_out_of_date_when_its_ticket_is_edited`, `a_private_review_goes_out_of_date_when_a_reference_file_it_read_changes`). `an_edited_title_marks_the_private_review_out_of_date`: a new title leaves the card current | rust-parity-private-review |
| 563 | passfolder, passfound, passnotes, sessionjob, sessionend, sessionlive | in Rust | existing `a_session_keeps_its_line_and_a_turn_with_a_run_and_no_line_is_sent_back_once` (live line), `a_pass_claims_locks_posts_and_ends_with_one_lock_one_verdict_and_one_note`, `the_sessions_sheet_and_a_cards_session_lines_as_the_page_reads_them` (not re-run by me) | - |
| 564 | planlimit, limitsaid | missing | `a_pass_that_meets_the_plan_limit_stops_and_waits_for_the_reset`: with Claude's "You've hit your session limit" on the screen the pass stays working; no stop, no hold until the reset. (The week-budget hold from Settings is in Rust: line 670) | rust-parity-plan-limit-pass |
| 565 | netpasses, pausepass, pausedstart, netpause | missing (rest in Rust) | `a_pass_cut_off_by_the_network_drop_is_paused`: after "API Error: Unable to connect" and a drop, the pass is not paused (`background.paused` null); the loop pause is in Rust (loop group) | rust-parity-pause-rules |
| 566 | newerreview | not a Rust thing | a review pass is always a new session, never a reopened one (existing `review_now_starts_a_new_session_with_the_whole_prompt_and_full`), so no reopened session can undo a newer review | - (question 2) |
| 567 | refusals | missing | `a_step_refused_to_a_background_session_is_in_the_errors_panel`: the guard refuses with one line to the session, Errors stays empty | rust-parity-errors-panel-reports |
| 574 | answers, closedpr, answerclock, reviewowes, openlist | in Rust | red after 20 minutes: existing `the_session_told_and_who_is_on_each_item_as_the_card_reads_them` ("stuck"). `a_session_that_has_not_answered_in_ten_minutes_is_reminded_once`: one reminder at 12 minutes, none at the next check, `nudged` on the stuck line (fix/src/nudge.rs) | - |
| 575 | owners, ownerclash, needsyou, promptwait | not a Rust thing (ownerclash); promptwait in Rust | `a_session_held_by_a_prompt_waits_for_you_and_is_not_called_stuck`: owner "approval" at 29 minutes, not "stuck". ownerclash: one state table owns each PR, no separate parts (grants, hands, session list) that can disagree | - (question 3) |
| 580 | settlefinding, settle | missing | `the_review_gives_its_verdict_on_your_sessions_answer`: `prw review settle` is "not how prw review is written" | rust-parity-settle-verdicts |
| 582 | reporttell | missing | `a_report_of_a_private_review_reaches_the_story_s_session`: the report is a record, the story's session hears nothing | rust-parity-session-words |
| 598 | heldmine | in Rust | existing `the_plans_usage_is_read_only_when_turned_on_and_its_limits_hold_a_pass` (Open in my session on a held PR, `usageWait.prompt`) | - |
| 603 | rogue, fixname | in Rust | `each_fix_session_hears_only_its_own_pr`: two PRs, two fix sessions, each hears only its own (found by record, not by window name); rogue sessions in `sessions/src/page.rs` (existing) | - |
| 604 | oneturn, mergefacts, closedpr | in Rust (oneturn); mergefacts cannot run cheaply | `two_checks_at_the_same_moment_tell_the_session_once`. Merge facts: an open finding puts the PR in Fixing and Staged ranks above Merging in the flow (`flow.rs`); no merge test for them was built (needs a finding row before the first check). A real item: Auto-merge on, approved and green, one open finding, then a staged-only fix: no merge call | - |
| 662 | levelWhy | missing | `a_card_of_anothers_pr_has_its_level_and_why_the_rule_gave_it`: with a rule "bob: Not reviewed" the card has `level` null and `levelWhy` null (level is not built either) | rust-parity-page-fields |
| 670 | planUntil | different | `usageWait {limit, until, prompt}` is in Rust (existing usage.rs test); `planUntil` (the plan limit met by a pass) is never set: same gap as line 564 | rust-parity-plan-limit-pass |
| 681 | review.head, fixed, carried, ticket | missing | `the_private_review_object_names_its_head_its_fixed_and_its_ticket`: review holds `findings` and `text` only | rust-parity-page-fields |
| 684 | thread.owners/tell, owner.nudged | in Rust | owners and tell are filled: existing `the_session_told_...` and the prompt test above. `nudged` is on a stuck owner (see line 574) | - |
| 686 | myPrs stubs | in Rust (calls, handed, settle, startsByItself); `solve`, `edited` stay empty, each a question below | `a_handed_change_is_in_the_cards_handed_list`, `a_finding_that_went_to_you_is_a_call_and_its_debate_is_in_settle`, cards_calls.rs (a comment left to you, each debate line, the top line, Fixing starts nothing). `changedSince` is real (existing `reviews_out_of_date`) | - |
| 690 | merged[] | in Rust | `merged_list::a_merged_line_says_who_merged_it_and_what_its_branch_allows` and the existing `a_merged_pr_lists_the_pr_built_on_its_branch`: `usedBy` names the PR built on the branch; `newCommits` and `moreCommits` hold the commits pushed after the merge, `latercommits::tests` and `a_push_after_the_merge_is_named_at_the_next_check_and_costs_no_call` | - |
| 694 | waits[].unsure | missing | `a_teammates_thread_keeps_what_your_session_said_of_it`: threads have no `said` record at all (state, posted, unsure, pushed), so the page cannot say "replied" or "unsure". A timed-out post: not run | rust-parity-page-fields |
| 189 | fixpush | in Rust, the session that holds the PR is told (not the ticket's plan session, which has no PR and whose guard refuses a fix) | `after_a_push_the_ticket_session_is_told_to_settle_the_threads`: after a push the plan session of the ticket heard nothing (log empty); no "reply, resolve the fixed threads" line. PR Watch itself resolves nothing, as before | rust-parity-push-notes (push words) |
| 269 | rebase | in Rust | `rebase_all_behind_is_one_press_that_rebases_every_pr_it_lists`: the cards carry `behindMain.main` (what the page's "Rebase all behind (n)" button is built from), the press with two keys asks for both and rebases both, one answer | - |
| 282 | rebase | different | `a_rebase_leaves_its_result_on_the_card`: the card has no `rebase` (state, text, time, last five pushes); only the PR's state "in_review" and a line in actions.log. A stacked PR still follows its base after one push (existing `a_stacked_pr_is_rebased_after_its_base`); only the latest `rebased-from` head is kept, not five | rust-parity-rebase-tell |
| 283 | rebase | missing | `the_tickets_session_hears_a_rebase_in_one_line`: the rebase was pushed, the plan session of ORD-5 heard nothing | rust-parity-rebase-tell |
| 285 | rebase | missing | `a_rebase_now_press_waits_while_the_watchers_rebase_runs`: a git wrapper logs two `git rebase` runs side by side (the watcher's and a Rebase now press). Two presses alone are serialized by the app's one database lock; the watcher uses its own connection | rust-parity-rebase-tell |
| 417 | teamcomments | in Rust | `a_thread_on_the_card_shows_its_last_three_comments` (parity_pushes_c.rs): the check's query also asks the thread's `last: comments(last: 3)`; the card lists those, the first comment still gives `words` | - |
| 419 | teamcomments | in Rust | `a_thread_resolved_on_github_shows_muted_and_is_not_counted`: the picture keeps `resolved` threads apart from the open ones, so no session, push or count reads them; the card lists them with `resolved: true` | - |
| 426 | teamcomments | in Rust | `a_word_on_a_comment_shows_under_it_on_the_card` (parity_pushes_c.rs): the card's thread carries `said` {state, why} | - |
| 446 | thread | in Rust | `a_word_on_a_failing_check_is_kept_for_the_card_and_given_to_no_review` (parity_pushes_b.rs): `prw reply <check item>` keeps the word and the time (notes `said`, `saidat`), moves nothing, and the card's `thread.threads[<item>]` holds it as a finding's thread | - |
| 447 | thread | missing | same test as 283 (a rebase of the PR is told to its session; its skip too) | rust-parity-rebase-tell |
| 475 | waits | missing | `a_mark_on_you_is_yours_by_login_by_name_and_by_first_word`: "you" gives "held: your go"; the login "me" gives "held: waits for me"; the GitHub name and first word the same (the run stops at the login; the other two are not reached) | rust-parity-waits |
| 476 | waits | missing | `a_mark_goes_when_its_pr_is_no_longer_open`: after the PR merged and a check, `prw unwait` still found the mark ("waits for nobody now"). The same for a story mark after its last PR (not run separately) | rust-parity-waits |
| 479 | waits | in Rust (My tickets part 7) | `a_plans_other_repo_gets_a_session_that_builds_its_part_and_its_pr_merges_after_the_first`: the plan's `Merges first:` holds the other repo's PR, "held: waits for orders #167 to merge" | - |
| 481 | waits | different | `a_mark_on_the_whole_story_holds_the_pr_of_a_sibling_subtask`: with Jira (two subtasks of ORD-1) the mark `--story` on #167 is kept under the PR's own ticket ORD-5; the PR of ORD-6 is not held. The refusal while the story is not known is not run (Rust never asks Jira for it) | rust-parity-waits |
| 568 | checkpass | in Rust (others' pass: features/reviews/src/checkspass.rs); your PR in Rust | existing `a_red_check_runs_again_once_and_then_the_check_session_starts` and `a_failing_check_can_be_your_call` (pr_merge.rs) show the rerun once, the check session, check-staged and check-call. `short_passes::a_failing_required_check_gets_one_short_pass_that_posts_one_comment_and_reads_no_head` (the comment of its own; the triage-note section is a question, see failingchecks) | rust-parity-review-staleness |
| 569 | conflict | in Rust | `a_conflict_solved_once_is_replayed_when_the_same_conflict_comes_again`: the second PR with the same conflict was rebased and pushed with the first one's resolution, no session. Own session, solve and call: existing `a_conflict_starts_the_conflict_session_and_its_words_finish_the_rebase`, `a_conflict_can_be_your_call`; stacked PRs follow: `a_stacked_pr_is_rebased_after_its_base` | - |
| 570 | rebase | missing (tell only) | Rebase now and all behind: line 269. The PR's worktree sits at the pushed head after the press (asserted in the same test). The tell after a rebase is missing: line 283 | rust-parity-rebase-tell |
| 571 | fixpush | in Rust (push words) | `staged_fixes_wait_for_the_private_review_to_read_them`: a finding fixed locally with `reply --folder` and `fixes-staged` is `staged` and the PR In review until the private review read it, then the next check pushes. One commit, lease and post of staged replies are in Rust (act_push_lease.rs, pr_fix.rs) | - |
| 578 | fixsession | in Rust (push words) | `a_fix_session_that_ended_twice_is_not_started_a_third_time`: the first restart (once, as the 2026-10-27 rule) happens, a third session starts by itself too, so the "ask which is next" stop is missing. `a_ticket_session_that_answers_keeps_the_fix_session_away`: the fix session starts 10 minutes after Fixing although the ticket's session had read (ack) the finding; the old takeover waited only while it answered. One session per ticket and repo is not a Rust thing: sessions are per PR by DECISIONS (2026-10-27, `fix-<ticket>-<repo>-<PR>`) | rust-parity-fix-sessions, rust-parity-fix-sessions |
| 579 | thread | in Rust | hint at session start: existing `the_hook_of_a_session_you_open_tells_what_waits_and_the_findings_once_per_head` (session_page.rs); Tell again: `tell_again_sends_the_open_work_to_the_session_once_more` (stop, again, the next check sends the open work a second time, not a third) | - |
| 587 | skillsync | cannot run cheaply (settle with the editing session, skilltaken); copies and clash in Rust | copies and the clash kept next to yours as `.new`, said once in Errors: existing `an_update_is_found_held_checked_swapped_and_its_skills_merged` (updates.rs). Settling with the session that edited needs a fake release plus a session whose tool event edited the skill (more than 60 lines). Reading only: Rust keeps no author of an edit and no `.taken.json`. A real item would test: a clash, then the editing session told, and a release listing the edited file's hash taking the release's copy quietly | - |
| 601 | hooks | in Rust | nowhook: existing `a_session_keeps_its_line_and_a_turn_with_a_run_and_no_line_is_sent_back_once` (session_now.rs); SessionStart hook: session_page.rs (as 579). The events watch (`watch-events.sh`, a Monitor on events.log) is not a Rust thing: sessions are told by message | - |
| 602 | sessionguard | in Rust (push words): the check renews the Jira keys of each live plan or build session (features/tickets/src/keys.rs); its guard reads them at every call | words refresh by design (`prw guard` is the running prw, the kind table is in the program; existing jobs.rs, guard.rs). `a_ticket_session_may_comment_on_a_subtask_read_after_it_started`: a plan session of ORD-5 started before the check read its subtask ORD-6; its guard allows a Jira comment on ORD-5 and refuses ORD-6 (limits fixed at launch) | rust-parity-fix-sessions |
| 451 | ticketchat | in Rust: own session, no borrow (DECISIONS 2026-10-27) | opening a Ticket chat makes its record and starts nothing; your message starts its own session (`chat-<id>`), `borrowed` is false; the old one borrowed the ticket's. `a_message_starts_the_ticket_chats_session_and_opening_it_starts_none` | - |
| 452 | ticketchat | in Rust | `typing_in_the_ticket_chat_under_an_open_question_answers_it_as_the_card_does`: the ticket's own session gets the text and the row stops asking (the old test comment in `chats.rs` claimed it without proof; this one reads the session's screen) | - |
| 506 | tickets/answer,drafts | in Rust (Send, Copy of drafts); long answer missing | existing `tickets_choose.rs` (draft listed by file name), `tickets_instructions.rs` (draft read from the ticket's folder alone); `a_long_answer_on_the_card_goes_in_a_file_of_the_tickets_folder`: a 2800-character answer goes into the message, no `answer.md` | rust-parity-question-copies |
| 508 | tickets/storywork | missing | `a_story_session_asks_under_a_subtasks_key_and_the_story_row_shows_it`: Start on a story starts a session, it asks under the subtask's key, the story row shows no question | rust-parity-story-row |
| 518 | tickets/extraprompt,skillload | missing | `a_start_writes_your_instructions_and_skills_into_the_tickets_folder_and_loads_the_skills`: no `instructions.md`, no `skills.md`, no `--append-system-prompt-file`; only lines in the first prompt | rust-parity-session-instructions |
| 518 | (gone instruction) | different | `an_instruction_whose_file_is_gone_stops_the_start_and_the_row_says_which`: the start goes on and leaves it out; the old start stopped and the row said which | rust-parity-session-instructions |
| 520 | tickets/mysession,ticketmine | in Rust | `a_picked_skill_gives_a_row_start_in_my_session_and_the_press_opens_your_session_on_it` (tickets_my_session.rs): the menu on a story or ticket, never a subtask or a Done one; the press opens your session in your folder with the skill's prompt and a claim; Open terminal then. The same test file runs the old `a_picked_skill_gives_the_story_row_the_menu_start_in_my_session` | - |
| 525 | tickets/left | in Rust (reassigned, Done); out of sprint missing | existing `step_pr_asks_jira_first_and_stops_a_session_whose_ticket_left_you`; `a_ticket_that_left_its_sprint_stops_the_session_before_the_push`: Jira says the sprint is closed and `prw step PRJ-2 pr` exits 0, not 3 | rust-parity-session-end |
| 528 | tickets/mergedend | different | `a_build_session_keeps_running_while_its_pr_is_open` (deleted 2026-11-10; `a_session_ends_once_its_pr_merged_and_the_stay_open_time_passed` holds it): the session ends when its PR opens (existing `tickets_finish.rs` shows the resume at the merge); the old one ended after the merge and the stay-open time. The stay-open end itself was not run | rust-parity-session-end |
| 529 | tickets/subtasks | different | `the_next_subtask_starts_once_the_one_before_has_its_pr_open`: the next waits until the one before is merged or closed (existing `tickets_flow.rs` pins that) | rust-parity-subtask-order |
| 529 | tickets/order | missing | `a_waiting_subtask_that_another_needs_goes_before_the_one_that_needs_it`: PRJ-3 blocked by PRJ-4 still goes first, by rank | rust-parity-subtask-order |
| 529 | tickets/stalled | cannot run cheaply | the restart of a subtask left at its plan with no session depends on the old one session per story, which Rust does not have (Start on a story only starts that story's session); a real item would test: a subtask left at plan, no session, its blocker merged: the next check starts it again, and until then its row says "it waits for <key>" | rust-parity-subtask-order (decide first) |
| 534 | tickets/questions,questioncopy | missing (copy text) | `a_question_for_others_has_its_short_copy_for_pasting_anywhere` and `a_question_for_others_has_its_copy_for_jira_in_wiki_markup`: the listed question has no `copies` (the page's Copy and Copy for Jira read `q.copies`). The answer and the decision are in Rust: existing `tickets_others.rs` | rust-parity-question-copies |
| 536 | tickets/questions | missing | `a_prs_card_says_it_waits_for_a_decision_while_a_question_blocks_its_ticket`: the card's ready points hold only "No private review" and "a teammate's approval" | rust-parity-question-copies |
| 539 | tickets/statemap... | different | PR map and ticket map: in Rust (existing `serve.rs` `prw_serve_gives_the_cards`: Fixing, toGo ends at Merged). `a_storys_row_says_where_its_subtasks_prs_stand`: no "PRs open · 1 of 2 merged" line, the story row has no stage; `the_map_of_a_story_lists_its_subtasks_with_their_steps`: `/api/map?ticket=<story>` says "Nothing is kept" | rust-parity-story-row |
| 540 | tickets/states,shadow,statelayout,statepage | in Rust (tables, picture); docs page not a Rust thing | the tables and the drawing from them: existing `serve.rs` `prw_serve_gives_the_cards` (every state a place, every move an arrow, nothing crossed). The docs page `docs/how-it-works/ticket-states/` and `docs/development/draw-ticket-states.py` are dev side and still draw the old Python tables | - (question 3) |
| 542 | tickets/ticketlabels,ticketroot | cannot run cheaply | Rust never reads a ticket folder's WORK.md title or the `<EPIC>/<ROOT>/<KEY>.xml` tree (only `jira/export.rs` checks that WORK.md exists). Its users in the old app are your own sessions found by story label (`ticketsession.py`, `devintro.py`, `ticketfacts.py`, `devsession/ticketnames.py`), which is gap rust-parity-your-sessions of group loop; a real item would test: a folder with `# PRJ-7 — UPL-752: ...` labels story UPL-752, and a session named UPL-752 is the story's | rust-parity-your-sessions (loop group) |
| 544 | ticketdraftctl | different | `a_created_ticket_is_told_to_its_session_with_where_to_put_it_in_the_status_comment`: the session is told only "KEY was created for your ask <id>"; the old line also said it is a subtask of the story, assigned to you, and to put it under Waiting on in the status comment. Ask, open, draft, create: existing `newticket.rs` | rust-parity-needed-told |
| 703 | page questions | different | existing `tickets_others.rs` lists the question on the tab (top-level `questions` is filled). `the_questions_list_gives_each_its_kind_title_and_who_decides`: the row has no `kind`, `title`, `role`, `at` (it has `for`, `asked`); `a_question_the_session_has_read_the_answer_of_leaves_the_list`: after `prw decided` it stays listed | rust-parity-question-copies |

## Part 3 results (2026-11-04): the later Python, the live bugs, the spot-checks

### Python commits after the first check (bf08b9309)

| Commit | What it changed | Rust | Test or item |
|---|---|---|---|
| a9f6953ad | pr-implement asks every blocking question in one round, each with a recommended answer (`ticketctl`, `work.py`, skill) | in Rust | tickets_round.rs `a_round_shows_as_questions_and_goes_to_the_session_as_one_message` |
| 847f4b2dc | My tickets: Accept the recommended answer, one message for the round (`answerround.py`) | in Rust | tickets_round.rs `accept_all_keeps_a_written_answer_and_unask_clears_the_round`, `a_refused_send_keeps_the_last_answer_unkept_so_the_next_press_sends_again` |
| "A PR has one row in Rust" (11-03) | A PR has one row: rows under a repo's old long name fold into the short-name row | Rust only (a Rust fix; the old app never had two rows) | reviews_one_row.rs |
| 972562372, 57e02f7d0, f2ec9b1a5, 0c81bea6f | Test-only fixes of Python tests | no line: nothing the app does changed | none |

### Bugs found live since the switch (the app's Errors with source `report`, and the Rust items queued 2026-11-01 to 11-03 from live finds)

Each is a thing Rust has and did wrong; the old app did it right (or the word did not exist in it). Reading cannot see these; the first
check missed them. "Fixed" names the test that shows it now; "queued" names the item.

| Bug | Found | State | Test or item |
|---|---|---|---|
| My tickets read no assignee: every ticket "Nobody", none yours | 11-02 | fixed | tickets_assignee.rs `the_search_asks_for_the_assignee_and_each_row_is_yours_theirs_or_nobodys` |
| Review now refused on a Not reviewed PR; start-pass wanted `--full` | 11-02 | fixed | reviews_second_pass_words.rs `review_now_starts_a_new_session_with_the_whole_prompt_and_full` |
| The guard refused the tickets folder to a review | 11-01 | fixed | guard.rs `a_review_may_write_in_the_tickets_folder_and_no_other_kind_may` |
| The guard still refuses `grep`, `rg`, `find` of the tickets folder and `gh repo view` | 11-02 | queued | rust-review-searches-tickets |
| An update never installed the skills new in its release | 11-03 | fixed | updates.rs `an_update_installs_the_skills_new_in_its_release_and_removes_the_retired` |
| `prw` through its PATH link did not know it is the app (update check) | 11-01 | queued | rust-update-check-follows-the-link |
| A fix session cannot write to its own scratchpad (error 3f7439063366) | 11-03 | queued | error-3f7439063366 (bugs lane) |
| The pr-review skill tells the review a long dash that `prw writing check` refuses (1a05546deded) | 11-03 | queued | error-1a05546deded |
| `prw review post` hides GitHub's reason on HTTP 422 (1dab50108c52) | 11-03 | queued | error-1dab50108c52 |
| The guard allows `prw read pr-checks`, which does not exist; `prw read pr` is refused (17af541473b1) | 11-02 | queued | error-17af541473b1 |
| start-pass refuses a Not reviewed PR PR Watch started a session for (acbad3fd2f8e) | 11-02 | fixed with the Review now line above | reviews_second_pass_words.rs |
| A private review's self-end is refused after its PR moved to Fixing (f55eecc8146f) | 11-02 | queued | error-f55eecc8146f |
| `prw review self-start` refuses the repo's full name (44b8740fe672) | 11-02 | queued | error-44b8740fe672 |
| A new fix session gets comments the last one already fixed and answered, as new (3beb0bb57261) | 11-03 | queued | error-3beb0bb57261 |
| A private review's folder is not a git repo (bb10a2e8d671) | 11-03 | queued | error-bb10a2e8d671 (lane rust) |
| A session cannot drop a drafted reply to a teammate's comment (9857cd49bcd8) | 11-04 | queued | error-9857cd49bcd8 (lane rust) |
| A review whose session went idle keeps its pass open | 11-03 | queued | rust-idle-review-ends-its-pass |
| A pass ended early says "Reviewed" on GitHub; a head with an ended pass flips In review/Waits; a new pass leaves old locks | 11-02 to 11-03 | queued | rust-early-end-says-where-it-stopped, rust-ended-pass-head-counts-reviewed, rust-new-pass-hides-old-locks |
| The usage read that waits stops the checks | 11-02 | queued | rust-plan-read-time-limit |
| The Jira sync files a story under the wrong folder | 11-03 | queued | rust-jira-sync-files-by-the-story |
| Cards say less than the old ones (ready line, live words, fix-session link, conflict row, the Stages maps) | 11-03 | queued | rust-card-says-what-old-app-said, rust-conflict-row-names-its-session, rust-maps-old-look |
| Reviews wait for a worker in the old way | 11-03 | queued | rust-review-queue-places |
| Sessions cannot run `gh api` reads, `prw read refs` paths | 11-03 | queued | rust-guard-gh-api-reads-and-refs-path |
| The same Rust tests fail in other items' runs | 11-03 | queued | rust-red-tests-same-again |

Every live bug has its line; none is missing from the queue.

### Spot-checks of `in Rust` lines that named no test

Each folder of `bin/` with an `in Rust` line gets one run: a test that runs `prw` as a program with the fake gh (the file or
test below), run again on 2026-11-04. Three folders had no test and got one (`parity_spotcheck.rs`).

| bin/ folder | The line run | Verdict | Test |
|---|---|---|---|
| mainred | A PR built on a red main gets no rerun and no check session; with a green main it gets the rerun | in Rust | parity_spotcheck.rs `a_red_main_blames_no_pr_a_green_main_has_the_red_check_run_again` |
| prswitches | `switches <repo> <pr> [--json]` | in Rust | parity_spotcheck.rs `the_switches_of_a_pr_are_told_as_lines_and_as_json` |
| cards | Cards sorted by last activity, newest first | in Rust: GitHub's `updatedAt`, or the time a required check turned red when that is later; no change-request time or resolved thread is read | cards.rs `my_prs_are_listed_by_their_last_activity_on_github_newest_first` |
| activity | Activity sheet, Logs sheet | in Rust | errors_health.rs `activity_lists_the_pass_and_the_push`, `logs_open_and_the_bundle_holds_no_token` |
| apppush, fixpush | Push with a lease on the head read, a teammate's push first refuses it | in Rust | act_push_lease.rs |
| automerge | Merge with the head matched | in Rust | act_merge.rs `approved_and_green_is_merged_once_with_the_head_it_read` |
| branchhold, statesctl | One owner per PR, the order of jobs | in Rust | pr_state.rs; unit test `the_priority_picks_the_highest` (pr/src/flow.rs) |
| buildwait | `prw mac-waits` | in Rust | guard.rs `a_heavy_build_waits_while_the_computer_is_loaded` |
| chat, ticketchat | A chat with a session of its own, ended after 30 idle minutes | in Rust | chats.rs `a_chat_has_a_session_of_its_own_that_ends_after_30_idle_minutes_and_its_thread_stays` |
| chatreads | `read code`, `read board` | in Rust | chats.rs `the_read_list_answers_every_address_and_github_and_jira_with_secrets_cut` |
| checkpass, checksession, failingchecks, shortpasses | A red check runs again once, then the check session | in Rust | pr_merge.rs `a_red_check_runs_again_once_and_then_the_check_session_starts` |
| claims | `claim`, `unclaim` | in Rust | tickets_work.rs `a_claim_stops_the_ticket_and_its_session_is_refused_with_exit_3_until_you_let_go` |
| conflictsession, rebase | A rebase and a solved conflict pushed with a lease | in Rust | act_rebase_lease.rs; pr_rebase.rs `a_conflict_starts_the_conflict_session_and_its_words_finish_the_rebase` |
| devsession, handed, thread, settle | Fix session, `change-done`, `reply` | in Rust | pr_fix.rs `a_pr_in_fixing_is_rebased_once_its_fix_session_has_ended`; act_post_reply.rs |
| errors | Announced once, comes back | in Rust | report.rs `an_error_is_announced_once_and_again_when_it_comes_back` |
| guard | Kinds keep inside their folders; refusals are quick | in Rust | guard.rs `the_guard_keeps_a_session_inside_its_kind` |
| health, selfcheck | Green, or one line per problem | in Rust | errors_health.rs `health_is_green_and_names_what_fails` |
| logs, statefolder | Rotation, the table of paths | in Rust | ground_and_door.rs `the_ground_and_the_door` |
| merged | The × takes one off | in Rust | pr_merge.rs (`/api/merged/remove`) |
| myprs | Review out of date when the ticket is edited | in Rust | reviews_out_of_date.rs `a_private_review_goes_out_of_date_when_its_ticket_is_edited` |
| netpause, stuckwatch | A drop pauses, leaves no record, never counts as stuck | in Rust | parity_loop.rs `a_drop_leaves_no_error_record_and_the_stuck_limit_never_counts_it` |
| newticket, ticketdraftctl | The draft kept, Jira sees nothing until Create | in Rust | newticket.rs `the_draft_is_kept_and_jira_sees_nothing_until_you_press_create_which_sends_the_converted_body` |
| phone | The phone may look, not change | in Rust | settings_claude.rs `the_phone_may_look_but_not_change` |
| planusage | Usage numbers and chart | in Rust | usage.rs; settings_screens.rs `usage_shows_your_plans_numbers_and_what_pr_watch_used` |
| refs | Reference repos with their fetch time | in Rust | settings_screens.rs `reference_repos_say_when_they_were_fetched_and_fetch_now_fetches_them` |
| reviewask | Ask one reviewer once | in Rust | pr_merge.rs `a_new_pr_with_nobody_asked_asks_one_reviewer_once` |
| reviews | Lock, steps | in Rust | status_reviews.rs, reviews_lock_note.rs |
| sessions | A session runs in a host, opens in a terminal | in Rust | sessions.rs `a_session_runs_in_a_host_and_opens_in_a_terminal`; session_page.rs |
| settings, setup | Settings read, checked, saved; the first run | in Rust | settings.rs `settings_are_read_checked_saved_undone_and_switched`; first_run.rs |
| skills, updates | Update installs, merges, swaps | in Rust | updates.rs `an_update_is_found_held_checked_swapped_and_its_skills_merged` |
| teamcomments | The conversation, a reply answers its comment | in Rust | teammates_comments.rs |
| terminal | A terminal on a card | in Rust | session_page.rs `the_page_lists_the_sessions_and_opens_a_terminal_that_reaches_the_program` |
| ticketcheckouts | A checkout goes once its PRs are closed and nothing is unsaved | in Rust | tickets_work.rs |
| waitmark, waits | Wait marks | in Rust | controls_own.rs `wait_for_someone_holds_the_pr_and_says_who` |
| extras, claudeupdate, clonetidy | Optional Extras | not run: tied to the questions below | none |

Part 3 found no new question: the one gap (cards) has an old behaviour that is clear, so it is an item, not a question. One wrong line found: cards. The line "Cards sorted by last activity, newest first" was `in Rust`; it was `different`, and is `in Rust` since 2026-12-22.

## Questions for the maintainer (not queued: possibly not needed)

- Rtk-style hook rewrites in the guard (bin/reviews): needed, or specific to one setup?
- Peak memory sampling per pass and "how many it needs": keep?
- The stack dump file of a stuck check (`watcher-stuck-*.txt`): keep, or is the log line enough?
- Which session edited an installed skill (skillauthor): the skills move to `prw`; keep?
- `claudeupdate` and `clonetidy` (Claude Code update, tidy of clones): keep?
- The keep-going nudge for a lone Opus session: keep?
- The `label` (LaunchAgent name) setting: retired with the LaunchAgent?
- Map rows `notRecorded` ("not recorded" for the steps before the first one kept): not built. Rust keeps no history from before
  it began (rule 2) and a ticket's step table starts at Reading, Planning or Waits, so no step is ever unrecorded. Drop it?
- The Ticket chat has its own session in Rust instead of borrowing the ticket's: in Rust: own session, no borrow (DECISIONS 2026-10-27). Settled.
- The 20 Oct support bundle: its files (`review-count.json`, `refs.json`, `health.json`, `update.json`) are old-app
  state; nothing carries them over (history starts empty by rule 2). Right?

From the push words (part 2 of that item):

- (push) The review reads staged fixes first only when a finding of the private review is among them; a teammate's comment, a failing check or a handed change pushes at once. The old app waited for the review for all of them. Enough?
- (push) The review reads the staged fix and finds a new problem: the fixes are pushed anyway and the next review reads the new head. The old app held the push until every finding was settled. Enough?
- (push) A review that is stopped or hangs lifts the wait: the staged fixes go on unread. Right, or must they wait for a pass that ends well?
- (push) A fix that is no commit is done at once, with no private review read first (the old app had the review read it). Enough?

From part 2 (each is also in the text of the item it holds, as `Decision first`, where the build cannot guess):

- (loop) Pause shown after a minute: still wanted? Without it a short Wi-Fi drop shows "Can't reach GitHub" at once (line 236).
- (loop) Your own Claude sessions (the ones you open yourself): should PR Watch list them and tell them about their PR? Today it does not (line 176).
- (loop) A checkout update with an edited skill file: refuse it (Rust now) or keep a copy and go on (old) (line 466)?
- (loop) A checkout never gets a new `prw` program from an update (old app built or downloaded it). Fine, since checkouts are for developers (line 467)?
- (loop) Who cuts a release (dmg, zip, prw program, CHANGELOG cut) now that release.sh and build-app.sh are dev tools: is that settled (lines 468, 607)?
- (loop) The LaunchAgent name (`label`) key: delete it from defaults and from the Save check (line 782)?
- (loop) A new release is found after up to 6 hours (old: 5 minutes). Is a slower look fine (line 461)?
- (loop) The Recent list of closed PRs with their opener: still wanted? Rust has no such list (line 137).
- (loop) Export of a session as the terminal screen only: enough, or the turns of the Claude log (line 111)?
- (reviews) The card line "waits: the fixes job holds the branch": the card now says the PR's state (Staged, Fixing). Enough (line 136)?
- (reviews) A review that answers your session as a reopened window: gone on purpose, each pass is a new session. Right (line 566)?
- (reviews) Parts that disagree about who owns a PR (the old "state machine" error): gone, one table owns it. Fine without it (line 575)?
- (reviews) A session is closed at its stop once its work is done, not a minute after. Fine (line 164)?
- (reviews) Guard refusals go only to the session, not to Errors: is the Errors record wanted (line 567)?
- (pushes) After a rebase the ticket's session is told one line. Still wanted? Without it a session can rebase the same branch at once and lose the push (line 283).
- (pushes) A fix session that keeps ending: stop after the second and ask you (old, 2026-10-27), or keep starting it (Rust now)? (line 578)
- (pushes) The fix session takes a PR after 10 minutes even if your session answered it. Keep that, or wait while yours answers (line 578)?
- (pushes) The mark "Waits for you" works for the word "you" only. Should your login and your name count too (line 475)?
- (pushes) A wait mark on a merged PR stays. Should it go by itself (line 476)?
- (merged) The commits pushed on a merged PR's branch after the merge (`newCommits`) are in Rust now, read inside the queries a check already sends (line 690).
- (pushes) The session that edited an installed skill is no longer told when a release clashes with its edit. Keep it that way (line 587)?
- (pushes) The events watch (a session following events.log) is gone; sessions are told by message. Settled (line 601)?
- (cards) A card's `edited` (title or description changed since the review) stays false: Rust reads no description text after a review (line 686).
- (cards) A card's `unpushed` ("Conflict solved, not pushed yet") is gone: Rust's conflict session pushes at once, with no step between (line 686).
- (cards) A card's `solve` (who a Solve gave the conflict) stays empty: Rust has no Solve press that names a session (line 686).
- (cards) A debate line says "debating", not "debating · round N", and has no "your mark" line or two positions for a call: Rust keeps no round, no author of a mark and no position (line 686).
- (cards) A handed change has `by`, `finding` and `closed` ("replaced by h3", "done in <sha>") now (line 686, push words).
- (tickets) Ticket chat with a session of its own: in Rust: own session, no borrow (DECISIONS 2026-10-27) (line 451). Settled.
- (tickets) A build session ends when its PR opens, and comes back at the merge. Fine, or keep it until the merge plus the stay-open time (line 528)?
- (tickets) The ticket-states docs page and picture are drawn by a Python script from the old tables. Redraw them from Rust, or drop the page (line 540)?
- (tickets) The next subtask waits for the merge of the one before. Keep, or start it when the PR is open (line 529)?
- (tickets) A story built as one session (old) or one session per subtask (Rust): is that settled, so the story row only shows the subtasks (lines 508, 539)?
- (tickets) Folder labels from WORK.md titles (UPL-752): needed only for your own sessions; drop with them, or keep (line 542)?
- (activity) "Models this week" shows no new findings a pass and no missed findings: Rust keeps findings per PR, not per pass. Count a private pass's findings from its PR, or leave both out?

## The reader tables

### Part A: bin folders, activity to planusage

# Parity A: activity .. planusage (old Python vs Rust)
Format: folder | behaviour | in Rust: path / missing / unsure | evidence. Paths are under crates/ (features/<crate>/src, core/src).
Design note: Rust holds one owner per PR in a state table (pr/flow.rs `pick`), so the branch lock and its order are not separate files.

activity | Activity sheet of what PR Watch did (50 a page, kinds comment/approval/merge/closed/red-check) | in Rust: features/activity/src/sheet.rs | GET /api/activity, KINDS table
activity | Logs sheet: events and errors, today plus archived days in front, follow by offset | in Rust: features/activity/src/logs.rs, lines.rs | reads archive/*.log.gz, MultiGzDecoder
activity | Weekly numbers per kind of session and model (passes, new findings, missed findings, units, share) | missing | sessions page rows set "model": null, "units": null (sessions/src/page.rs:80); no "missed" anywhere
activity | Export of a review session as a Markdown file of the turns (prompts, answers, commands, results folded) | different (part 2) | only a screen dump exists: serve/src/terminal.rs `export` writes exports/<id>.md with the terminal text, not the Claude log turns
apppush | Fold staged fixes into the PR's one commit, push with a lease on the head read | in Rust: features/push/src/push.rs | `commit --amend`, `--force-with-lease=ref:read`
apppush | Lost lease pushes nothing, PR goes back to In review, replies dropped | in Rust: push/src/push.rs `end`, pr/src/flow.rs | Outcome::LeaseLost -> InReview
apppush | Post the replies the session drafted, each in its thread, after the push | in Rust: features/push/src/post.rs | addPullRequestReviewThreadReply
apppush | Post the session's note as one PR comment (`--note <file>`) | in Rust: features/push/src/note.rs | kept with the staged fixes, posted once after the push lands (marker `<!-- pr-watch:push-note -->`); a lost lease or Auto-push off keeps it
apppush | Push only after the private review read the staged change and every finding is settled | in Rust (push words): the note `staged-unread` is put by `fixes-staged` when Private review is on and a finding of the review is staged; the picture says `staged_unread`, `pick` sends the PR In review, a pass asks for itself, and the end of any pass (`pass::ended_on`) takes the note away | pr/flow.rs, push/src/fixes.rs, reviews/src/act.rs; questions below
apppush | Your own branch moved forward after the push when it sits clean (`localbranch.follow`) | in Rust: features/push/src/local.rs `follow` | a clean local branch at the head the push read moves to the pushed head (reset --keep, or update-ref when no checkout holds it); else left alone (push_local.rs)
apppush | Your own checkout with commits not on GitHub, uncommitted changes or a rebase under way holds the push; the card says why | in Rust: features/push/src/local.rs `problem`, push.rs `held` | fixes-staged says "held", the check tries again; the card's Push line gives the reason (push_local.rs)
apppush | After a rebase, staged work checked against the new head: same change keeps the read, other change is read again | different: a push over a head that moved loses its lease, nothing is pushed and the PR goes back to In review | question for the maintainer: is that enough, or must a rebase that changes no patch keep the staged work? (act_push_lease.rs)
apppush | Refused push for a newer head on GitHub shows "not pushed: pushed meanwhile" on the card | different: the push is refused, nothing is pushed and the PR goes back to In review (act_push_lease.rs, run), but the card says nothing of it | item rust-parity-write-guards
automerge | Merge with `gh pr merge --<method> --match-head-commit <head>`, never --admin, never auto-merge | in Rust: features/merge/src/merge.rs | args built there
automerge | Method setting squash/merge/rebase | in Rust: core/src/settings.rs `merge_method`, settings/src/prswitches.rs | used in merge.rs
automerge | Global switch plus per-PR switch (off by default in old, on unless off in Rust) | in Rust: pr/src/engine.rs:165 `hold_merge` | auto_merge && per-PR switch
automerge | Only a PR whose base is the repo's main is merged | different: run 2026-11-03, a PR into `release/1.0`, approved and green, got `gh pr merge`; Rust never reads the repo's default branch | act_merge_guards.rs (ignored), item rust-parity-merge-guards
automerge | Only a person's approval of the CURRENT commit counts (or an earlier head only rebased, via range-diff); card says "waits for an approval of the new commit" | in Rust: features/pr/src/missing.rs `approval`, features/rebase/src/approved.rs | GitHub's `reviewDecision` must say APPROVED too; `git range-diff` runs once per head
automerge | Branch behind main waits ("waits: behind main"), Stale-main check read, compare with main | in Rust: features/pr/src/missing.rs, features/rebase/src/trial.rs | a PR not compared with main waits; a green Stale main check decides
automerge | One merge per repo per check (others wait for the next compare) | different: run 2026-11-03, two ready PRs of one repo, both got `gh pr merge` in one check | act_merge_guards.rs (ignored), item rust-parity-merge-guards
automerge | Refusal kept with GitHub's answer, shown in amber, tried again once, new head starts again | in Rust: features/pr/src/refusal.rs, features/merge/src/merge.rs, features/cards/src/mergeline.rs | retried once per head; second refusal is yours with Try the merge again
automerge | Network/login failure counts no try, retried next check | in Rust: merge/src/merge.rs | `gh::unanswered` returns Err, state stays Merging
automerge | actions.log line "merged #73 · squash" and one notification | in Rust: merge.rs log; loop/src/events.rs kind "merge" | notification only when the PR is yours or you are in it
automerge | Card line: ready / waits for checks / not merged: base / refusal / merged / held: waits for <person> | in Rust: features/pr/src/missing.rs, cards/src/mergeline.rs | the line is the first row of the list the merge itself asks; kinds ready, waits, held, refused, merged
automerge | "GitHub blocks the merge: <checks never ran / rule PR Watch cannot read>" line | in Rust: features/pr/src/missing.rs `Blocked`, cards/src/mergeline.rs | `mergeStateStatus` BLOCKED is a row of the list, so no merge is tried
automerge | Merge only inside the working hours | different: run 2026-11-03 at 22:00 with hours 08:00-19:00, the PR was merged | act_merge_guards.rs (ignored), item rust-parity-merge-guards
automerge | Wait mark (who/what/link, story-wide) holds the merge; "merge after another PR" | in Rust: features/merge/src/waits.rs | `prw wait`, `--after`, /api/waits/*
branchhold | One job holds a PR's branch, order conflict > rebase > fixes > check > push | in Rust (changed design): pr/src/flow.rs PRIORITY + `takes` | state table; no lock file, carry.rs says branchhold.json is not carried
branchhold | A hold lapses after 60 min; an earlier job that asked in 10 min goes first | in Rust (changed design): state table, a running job is never interrupted | pr/flow.rs doc
branchhold | Card says "waits: the fixes job holds the branch" | different (part 2) | rebase/src/rebase.rs says "built on X, which is Y first" for stacked PRs only
cards | Opener and display name of each PR kept for Recent | different (part 2) | cards show `authorName` = login (cards/status.rs:41); no authors store, no Recent list found
cards | Commit count per own PR and the hint "2 commits: fold them into one" | in Rust (item rust-parity-card-pills, part 1) | `commits` on My PRs cards from totalCount; test cards_pills.rs
cards | Jira key from branch, title or description | in Rust (not the team's own key first) | cards_pills.rs; was check/src/ticket.rs (no description)
cards | Own PR's required checks and their state on the card (failing rows, pending count) | in Rust: cards/src/status.rs `failing`, `ci` | rows with url, time, run
cards | Cards sorted by last activity, newest first | in Rust: cards/src/card.rs `last_activity` | newest first in both PR lists
chat | One chat part with a spec per use (New ticket chat, Ticket chat), thread, own session | in Rust: features/chat/src/{spec,store,session}.rs | two SPECS
chat | Routes: open, send, stop, close, undo, seen | in Rust: serve/src/chatroutes.rs | all seven routes
chat | Idle end after 30 min, thread kept, next session starts with thread so far | in Rust: chat/src/session.rs IDLE_WHY | 30 minutes
chat | Session words say/ask/changed/working plus spec kinds, --file, --old/--new/--undo, --source | in Rust: chat/src/words.rs, prw/src/chatwords.rs | flags parsed
chat | Secrets cut from what you paste and from attached text files, with a status line "Cut from ..." | partial: chat/src/clean.rs cuts lines and private keys and says so | wording not compared
chat | Usage limit holds a chat start and the thread says which limit and until when | missing | sessions/src/usage.rs:`if kind == Kind::Chat return None` (chat never waits)
chat | Ticket chat borrows the ticket's own session; "No session runs for this ticket." | in Rust: own session, no borrow (DECISIONS 2026-10-27) | spec.rs "borrowed": false; chat/src/mirror.rs mirrors instead; Ticket chat has its own session
chat | Attachments kept per message, session reads them by path | missing (part 2) | no attach folder code found; only `file` field of a say message
chatreads | `code <repo>[@<commit>] <pattern>` / `code <repo>[@<commit>] show <path>` at origin main or `<commit>`, fetched first | in Rust: features/reads/src/github.rs `code`, `show` | origin/main or commit grep, clone_fetch
chatreads | `board [open|words]` | in Rust: features/reads/src/jira.rs | JQL open / text search
chatreads | `prs [all|repo]` | in Rust: reads/src/github.rs `prs` |
chatreads | `pr-checks <repo> <n>` as a separate word | in Rust (merged into `read pr`): reads/src/github.rs:120 | failing checks listed in `pr`
chatreads | `refs ...` words | in Rust: prw/src/settingswords.rs `read refs` | main.rs:137
chatreads | Path/pattern checks, exit 2 for bad words | in Rust: reads/src/github.rs header | "checked as a name, a number or a path"
checksession | Rerun each red required check once per head (`gh run rerun --failed`) | in Rust: features/merge/src/checks.rs `rerun` | RERUN note per head
checksession | Still red: a check session in the PR's worktree with the pr-check skill | in Rust: merge/src/checks.rs `sessions`, `brief` | Kind::Check
checksession | `check-staged` keeps the fix and pushes it like fixes-staged | in Rust: push/src/fixes.rs STAGERS, prw/src/main.rs:121 |
checksession | `check-staged --note <file>` | in Rust: the same word, prw/src/pushwords.rs | see apppush
checksession | `check-call <why>` gives the check to you | in Rust: merge/src/checks.rs `call` | note "call", state Your call
checksession | Card button Re-run on a failing check | in Rust: merge/src/checks.rs `press` | /api/action check-rerun
checksession | Main's own red checks blame no PR | in Rust: merge/src/checks.rs `main` | MAIN_RED note
checksession | Check pass switch (investigate_checks) turns this on and off | in Rust: settings/src/level.rs `investigate_checks` (rules, repo, everyone), reviews/src/short.rs | short_passes::a_switch_off_or_a_not_reviewed_author_gets_no_short_pass; for your own PR the check session is not behind this switch (question: should it be?)
checksession | Session closed a minute after it ends; record of state starting/waits/started/staged/call | in Rust (part 2) | sessions/end.rs reaps; no one-minute rule seen
conflictsession | Solve on a conflict row / "Solve conflicts by itself" starts the conflict flow | in Rust: rebase/src/conflict.rs `press`, `start` | SOLVE_SWITCH
conflictsession | Rebase in own worktree with rerere; clean replay is pushed with no session | in Rust: conflict.rs `start` | "solved as before and pushed"
conflictsession | Session on the stopped rebase, `conflicts-solved` continues rebase and pushes with lease | in Rust: conflict.rs `solved` |
conflictsession | `conflicts-call <why>` aborts the rebase, PR is your call | in Rust: conflict.rs `call` | rebase --abort
conflictsession | Push refused (branch moved) is a call, never an overwrite | in Rust: conflict.rs:141 | "not pushed: someone pushed ... meanwhile"
conflictsession | Worktree goes when the session ends | in Rust: core/src/checkouts.rs | worktree removed once PR ended and no session runs
devsession | Auto-fix starts its own session only after 10 minutes with nobody on the PR | in Rust: features/fix/src/autofix.rs | WAIT = 600 s
devsession | Own session never fixes over work of yours (unpushed commits, uncommitted changes, rebase under way in your checkout) and says so as a call | missing | no look at the user's checkout (grep local_problem: none)
devsession | Branch checked out in another worktree is stepped off | in Rust (changed design): core/src/checkouts.rs | worktrees are detached
devsession | Line each session keeps about itself (`pr-watch-ctl now`: doing / waits / on) and its Stop hook | partial: sessions/src/page.rs:169 shows `doing` from tool calls; waits and on are empty; no `now` word | prw/src/main.rs
devsession | Session no record knows, closed ticket, merged/closed PR, idle over an hour: ended by itself | in Rust (tickets/src/strays.rs: an hour old with no terminal open); question: the old rule counted the hour from the session's last activity, Rust has no idle time for a host and counts from its start. Is that enough? | tickets/strays.rs
devsession | Your own Claude sessions listed from Claude Code's session list (repo, branch, last request) | missing (part 2) | only the hook in sessions/src/yours.rs (waiting PRs text) and records of sessions opened by PR Watch; no read of ~/.claude/sessions
devsession | Message to the ticket's session for a teammate's comment, a comment after merge, a handed change | in Rust: features/fix/src/message.rs, tell.rs | "A teammate commented after the merge"
errors | One record per distinct failure, count, key without numbers, secrets blanked | in Rust: features/errors/src/records.rs, text.rs |
errors | Announce first time, "still failing" every N min (errors.still_failing_minutes), "works again" after 10 min fixed | in Rust: errors/src/rules.rs | constants match
errors | Errors panel routes: list, acknowledge, page-error | in Rust: serve/src/reports.rs |
errors | Commands errors, errors-ack, report | in Rust: prw/src/main.rs:75-78 |
errors | gh logged out / GitHub down on many repos is one notification | missing (part 2) | no grouping by failure kind found
failingchecks | Short pass that investigates each failing required check of any PR and suggests a fix | in Rust (others' PRs): reviews/src/short.rs, checkspass.rs; your own PR keeps its check session | short_passes.rs
failingchecks | "Failing checks at <sha>" fold per check in the triage note, or own comment | partial: the comment of its own, a fold per check, the earlier one deleted | reviews/src/checkspass.rs; question: a PR with a triage note gets the section inside it in the old app, in Rust still a comment of its own. Needed?
failingchecks | Your red check whose verdict says only re-run is shown as a dodge | question | your own red check goes to the check session in Rust, which writes no verdict file; a dodge needs a verdict to read. Needed?
failingchecks | Per-PR record of failing checks, queued, reruns | in Rust (different): Picture.checks, rerun note | pr/src/picture.rs, merge/checks.rs
fixpush | Auto-push global switch (auto_push.on) and per-PR switch; off keeps fixes staged for you | in Rust: settings/src/prswitches.rs, pr/engine.rs `hold_push` | state Staged
fixpush | Card Push step "pushed 4a1b2c3 · fixed 3" with the list of fixes | in Rust: push/src/push.rs `record`, cards/src/status.rs `fix_push` | note "pushed"
fixpush | Session told to resolve fixed threads, never resolves one itself | missing (part 2) | no "resolve" text in fix/message.rs; PR Watch resolves none
fixpush | Fix that is no commit (files outside the repo): findings done, session told to apply it itself | in Rust (push words): features/push/src/nopush.rs | with nothing staged, `fixes-staged` settles the findings fixed with a `--diff` of files outside the repo (item event `applied`), makes the written replies due and posts them, and ends the job with nothing to push; a fix of the repo's own files still needs its `git add` (act_no_push.rs); questions below
fixpush | Network failure of a session's GitHub step: `net-failed`, told again after the pause | in Rust: fix/src/report.rs `net_failed` | prw fixwords
guard | Refuse merge (gh pr merge/review, merge via MCP) | in Rust: guard/src/ghcall.rs, tools.rs `server` |
guard | Never push (whitelist: no git push at all); push goes through `prw fixes-staged` | in Rust: guard/src/gitcall.rs `push_line` | stricter than old
guard | gh api with write verbs/mutations refused | in Rust: guard/src/ghcall.rs | SENDS list
guard | Writes only in its own folders, temp, memory folder of the project | in Rust: guard/src/limits.rs `is_own_memory`, tools.rs | leftovers_guard::a_session_writes_in_the_memory_folder_of_its_start_folder_and_nowhere_else_under_the_config
guard | Jira writes refused; ticket session may comment/transition on its keys | in Rust: guard/src/tools.rs JIRA_WRITES, limits.rs jira_keys, prwcall.rs |
guard | `prw` words limited per kind of session | in Rust: guard/src/prwcall.rs, kinds.rs |
guard | Bash read like Bash (quotes, heredocs, $(), bash -c, xargs, launchctl) | in Rust (changed): guard/src/shell.rs refuses any pipe, redirect, $ or ; | one plain command per call, program by name
guard | Build/test commands allowed, deploy/publish never; heavy builds wait for the Mac | in Rust: guard/src/builds.rs, core/src/macwait.rs, `prw mac-waits` |
guard | Search/git read lists with option bans | in Rust: guard/src/reads.rs, gitcall.rs DENIED |
handed | `change <what>` handed to the fix session, ids h1, h2, told as message | in Rust: features/fix/src/hand.rs | prw/src/fixwords.rs:72
handed | `--finding <id>` (the change is that finding's fix) and `--why <link>` | in Rust: features/fix/src/hand.rs `change` (cards_calls.rs) | both flags are read
handed | Card shows a change under its finding; "replaced by h3" / "done in <sha>" when a newer move or the head settles it | in Rust (push words): features/pr/src/moves.rs | a new change closes the older open moves ("onto <sha>") with "replaced by hN"; a picture whose head starts with a move's sha closes it "done in <sha>"; the card's `closed` says it; a closed change no longer holds the PR in Fixing (handed_closed.rs)
handed | `change-done <id> <what>` checks the staged place, goes to review as "fixed locally" | in Rust: hand.rs `done` | review read of it not enforced
handed | An open change holds the push and the merge | in Rust: pr/src/picture.rs `handed`, flow.rs Fixing | handed>0
handed | Review never answers a handed change | in Rust (part 2) | not checked in Rust
health | GitHub and Claude reachable probe, shown as header state | in Rust: loop/src/net.rs, core/src/claudenet.rs | -
health | Claude Code login check (`claude auth status`, kept 10 min) before a background start; Setup line | in Rust: core/src/claudenet.rs | -
health | Which Claude Code sessions run on this Mac; kept "started" record live or dead | in Rust: sessions/src/end.rs `reap`, health/src/local.rs | host answers or not
health | Failing step lines in actions.log at most every 30 min | different (part 2) | loop/steps.rs keeps the step summary; no 30 min rate found
logs | Daily move to archive/<name>-DAY.log.gz, keep N days (1-90), at the first check | in Rust: core/src/log.rs `rotate`, daily.rs, prw logs rotate |
logs | Line written while moving lands in the new file | in Rust: core/src/log.rs | append reopens each line
logs | errors.log not moved | not needed: errors live in pr-watch.db | errors/src/records.rs
logs | Read old days (`zless`), Logs sheet joins archive | in Rust: activity/src/lines.rs |
mainred | Main's CI read for each repo; dot before each repo on the Repos list | in Rust: features/mainred (`read.rs`, `ci.rs`), `repos[].mainCi` in cards/status.rs | parity_mainred.rs `main_going_red_and_green_again_is_told_once_each_and_the_dot_follows`
mainred | A read of main costs no rate when it is unchanged (ETag, core.ghreads) | question | Rust reads main in full at each check; the unchanged-answer saving is not built. Needed, or is one read per repo per check cheap enough?
mainred | The repo's default branch is the branch read | question | Rust reads `main` for every repo (as cards/status.rs always said); the old app read the default branch. Needed for a repo whose default is not main?
mainred | Notification "main went red" with the check and time, click opens the check | in Rust: mainred/src/turn.rs, loop/src/events.rs `tell_main` | parity_mainred.rs (same test)
mainred | Notification "main is green again, red for 38 min", replaces the red one | in Rust: mainred/src/turn.rs (same group) | parity_mainred.rs (same test)
mainred | Red main blames no PR (no rerun, no check session) | in Rust: merge/src/checks.rs, pr/flow.rs `main_red` |
merged | Merged PRs stay for N (Settings "Merged PRs stay for", default 1 day, 0 none) | in Rust: core/settings.rs `merged_keep`, cards/merged.rs | `merged_list::merged_prs_stay_for_the_time_the_setting_says_and_none_at_zero`
merged | Others' list in All and yours in My PRs, newest first | in Rust: cards/src/merged.rs | partition by `mine`
merged | × takes one off the page | in Rust: merge/src/branch.rs `remove_one`, serve/src/mergepress.rs | /api/merged/remove
merged | Delete branch (after the page asks), only if not used by an open PR/fork | in Rust: merge/src/branch.rs | /api/merged/branch
merged | Clear all and Delete merged branches... with one dialog of what is deleted and kept | in Rust: cards/merged.rs gives branchState there, deleted, used or fork, usedBy and refused; the check reads mergedBy, the head branch and the fork flag, and reads a merged PR again while its branch is there (check/merged.rs) | `merged_list::a_branch_deleted_by_hand_after_the_merge_is_seen_at_the_next_check`, `delete_branch_leaves_a_fork_alone_and_a_refusal_shows_on_its_line`
merged | Merged PR never starts a pass | in Rust: reviews/act.rs `reviewable` |
myprs | Red line "behind main, lacks N commits"; "checks never ran" list for a blocked PR | in Rust: behindMain.behind, missingChecks, mergeState; the Merge line names them | cards_pills.rs; was cards/status.rs:40
myprs | Seven-point ready check with who must act | partial: points 1, 2, 6, 7 only | cards/src/ready.rs (no criteria, no wait/base, no open-question point)
myprs | Ticket criterion by criterion in the private review, severity per finding | missing (part 2) | skills-prw/pr-review is the prompt; `ac` field kept (cards/status.rs:78); criteria table not seen
myprs | Short pass on an edit of only title or description | in Rust: reviews/src/textpass.rs | reviews_out_of_date.rs `an_edit_of_only_the_title_or_description_gets_a_short_pass_on_the_text`
myprs | Review out of date when the ticket or its story changed in Jira ("ABC-123 edited") and a recheck queues | in Rust: reviews/src/ticketprint.rs | print at self-start, compare each check, "ABC-123 edited" as changedSince; test reviews_out_of_date.rs
myprs | Review out of date when a reference-repo file it read changed ("architecture changed") | in Rust: reviews/src/refschange.rs, settings/src/refsread.rs | reads kept per session and PR, compared each check, "architecture changed" as changedSince; test reviews_out_of_date.rs
myprs | Review carried through PR Watch's own rebase to the new head | missing | a rebase sets reviewed_now=false, a new full pass follows
myprs | New finding ids number on from the highest, finding title at most 8 words | in Rust (part 2) | ids `<key>-f<count>` (reviews/findings.rs:98); no 8-word cut found
myprs | Auto-fix global switch and per-PR switch | in Rust: fix/src/autofix.rs |
netpause | Pause while GitHub is unreachable, one line "Paused ... since 12:36", no errors, no notifications | in Rust: loop/src/net.rs, round.rs, chip.rs | chip "Can't reach GitHub · VPN?"
netpause | Pause also when Claude's servers do not answer | missing | no Claude probe
netpause | Pause shown only once a minute old; shorter drops leave no trace in cards/health | different (part 2) | not found
netpause | A review session's time limit counts only awake, unpaused time | in Rust: core/src/uncounted.rs, reviews/src/hung.rs | -
netpause | Records the drop left are closed when the network is back | in Rust (part 2) | not found
newticket | Chat drafts a ticket, `ticket-draft set/body/edit/needs/show`, Undo | in Rust: features/newticket/src/{draft,words,api}.rs | fields incl. link/unlink, looks-like
newticket | Create reads the create screen, copies from the `like` ticket, sends links | in Rust: newticket/src/{create,plan}.rs |
newticket | Same-ticket warning with "Create anyway" (409) | in Rust: create.rs:199 |
newticket | Edit of an existing ticket re-reads it first | in Rust: create.rs `update` | doc line 4
newticket | `ticket-needed` / `ticket-needed-done`, asks list, open (draft/chat), dismiss, told when created | in Rust: tickets/src/asks.rs, newticket/src/api.rs:194,265 |
newticket | One press at a time (lock) | in Rust (part 2) | not seen
newticket | Created keys kept so the ticket flow never plans them | in Rust: tickets/src/madeinchat.rs, kept by newticket/src/draft.rs `ticket_made` and create.rs `created_in` | one note per key; a press with no known ticket yet holds its project and title, also after its draft is gone (tickets/src/losttickets.rs); Start is yours
oldstate | Old state folders named in the Errors panel (still used by <programs> / nothing uses it, `rm -rf` hint) | missing | no lsof/ps code; switch/src/old_files deletes the old app's files instead (a different job)
phone | Second listener on the local network address, private clients only, token needed | in Rust: serve/src/phone.rs |
phone | Stops on another network, starts again when back | in Rust: phone.rs `reconcile` | status other-network
phone | Settings shows address and QR code | in Rust: phone.rs `answer` |
phone | Switch change written to settings.log for Activity | missing (part 2) | no log call in phone.rs `switch`
phone | One-time removal of the old release's VPN rule | not needed: no such release before Rust
planusage | Usage tab: plan numbers, PR Watch's share in %, rows per kind, lines when read is off | in Rust: features/usage/src/answer.rs, share.rs, words.rs | GET /api/usage
planusage | Week and day chart with budget line, pace, run-out | in Rust: usage/src/chart.rs, zigzag.rs, series.rs |
planusage | Limits: week, window, stop_week, stop_window, resume, gap hold passes | in Rust: usage/src/hold.rs, limits.rs, sessions/src/usage.rs | chat exempt
planusage | Open in my session on a held pass | in Rust: serve/src/usagepress.rs | /api/usage/mine

### Part B: bin folders, rebase to waits

# Parity B (slice: rebase refs reviewask reviews selfcheck sessions settings settle shortpasses skills statefolder stuckwatch teamcomments terminal thread ticketchat updates waits)
Paths below are under crates/ (features/<crate>/src). Method: read old README + Rust code/tests; no binary run.
Legend: in Rust = found by reading code; missing = grep found nothing; unsure = partial or could not tell (none left: part 2 settled each by a run).

## rebase
rebase | Auto-rebase switch (off by default, one global switch + per-card) | in Rust: features/rebase/src/act.rs, rebase.rs (settings::auto_rebase, card switch) | act.rs `on()`
rebase | Behind-main PR rebased in a worktree and pushed with lease on the head read | in Rust: features/rebase/src/rebase.rs, push/src/lease.rs | tests pr_rebase.rs
rebase | Lost lease: nothing pushed, says so | in Rust: rebase.rs `ended` (lease_lost) | rebase.rs
rebase | Rebase now button, asks first (branch, head, main, how far behind, approvals a push may drop, PRs that follow) | in Rust: features/rebase/src/now.rs | now.rs `facts`, test behind_main_waits_for_its_switch_and_rebase_now_asks_first
rebase | Rebase now: refusal reasons (not yours, fixes staged first, not behind) | in Rust: now.rs `refusal` | now.rs
rebase | "Rebase all behind" button (one press for every behind PR) | in Rust (part 2): now.rs takes a list of PRs (max 20) but no "all behind" selection in the crate; the page JS may build the list | now.rs MOST
rebase | PRs of yours built on a rebased one move after it (git rebase --onto) | in Rust: rebase.rs (`since`, FROM note), attempt.rs; waits while base is behind/conflict/pushing | test a_stacked_pr_is_rebased_after_its_base
rebase | Base PR merged: set the PR's base to main first, then move it onto main | in Rust: rebase/src/retarget.rs, github.rs | test act_base_change.rs
rebase | Rebase waits for staged fixes and a push of fix session first | in Rust: now.rs refusal + rebase.rs HOLDING | test a_rebase_waits_for_staged_fixes_and_follows_their_push
rebase | PR whose fix session holds an unpushed move is left alone | in Rust: via state table (rebase only in Behind main, after owner before is done) | lib.rs doc
rebase | Conflicting rebase: git rerere replays known resolution, else stops for the conflict session | in Rust: rebase/src/conflict.rs, attempt.rs | test a_conflict_starts_the_conflict_session...
rebase | Solve conflicts switch + Solve button on the card (press) | in Rust: conflict.rs `press`, act.rs SOLVE_SWITCH | conflict.rs
rebase | Conflict session finishes: staged files -> rebase continued and pushed with lease; or "your call" | in Rust: conflict.rs `solved`, `call` (prw conflicts-solved / conflicts-call) | conflict.rs
rebase | Trial merge of each open PR into main each check (behind / conflict facts from git, no Claude) | in Rust: features/rebase/src/trial.rs | trial.rs
rebase | One short comment on the PR after a rebase push (what changed, plain words) | in Rust: heads, the merged PR and whether the patches changed (git range-diff) | rebase/src/note.rs, rangediff.rs; act_rebase_patches.rs
rebase | A rebase that changed no patch keeps the private review (range-diff) | in Rust: rebase/src/carry.rs, pushed.rs | act_rebase_patches.rs
rebase | Your own checkout's branch follows the rebased head when it sits clean at the old one | missing | no local-folder handling in rebase crate
rebase | Never push where gh is logged in as someone else | different: run 2026-11-03, `gh api user` answering another login, the rebase was still force-pushed and a merge still sent; Rust checks the login at Save and in health only | act_rebase_guards.rs, act_merge_guards.rs (ignored), items rust-parity-rebase-guards, rust-parity-merge-guards
rebase | Rebase result kept per PR and shown on the card ("rebased", last five pushes) | different (part 2): result is the PR state + actions.log line; no per-PR result list | rebase.rs log::action
rebase | Ticket's session told in one line after a rebase/skip (rebase.done) | missing (part 2): not found in rebase; fix/src/tell.rs tells about work only | tell.rs
rebase | Conflict check record + one comment on a PR in conflict (others' PRs), suggestion per file, gone with the conflict | in Rust: GitHub's conflicting answer decides (no own trial merge of others' PRs), the files are found when the pass starts; the old comment stays on the PR until a new pass replaces it | reviews/src/conflictpass.rs; question: delete the comment when the conflict is gone?
rebase | Only one rebase run at a time on this Mac (lock) | missing (part 2): single check loop runs rebases in turn; no lock file | act.rs sequential
rebase | Rebase skipped for a PR with someone else's commits | different: run 2026-11-03, the PR's commits listing a second author, the branch was rebased and force-pushed; Rust never lists the PR's commits | act_rebase_guards.rs (ignored), item rust-parity-rebase-guards

## refs
refs | List of reference repos in Settings with last fetch and Fetch now | in Rust: settings/src/refs.rs, serve/src/settingspress.rs (/api/refs, /api/refs/fetch), pages/src/refsbox.rs | test settings_screens.rs
refs | Read at origin/<default branch> at the commit the fetch recorded, never the folder's files | in Rust: settings/src/refsread.rs `commit_read` | refsread.rs
refs | Fetch moves only origin/<default branch> (no HEAD, no work tree, no tags) | in Rust: settings/src/refs.rs FETCH flags | refs.rs
refs | Command line sync/status/ls/show/grep/diff/permalink | in Rust: refsread.rs via `prw read refs ...` (old `refs.py` path replaced) | main.rs line 137
refs | Warning when repo never fetched, last sync failed, or over an hour old | in Rust: refsread.rs OLD=3600 | refsread.rs
refs | refs.json record per folder | in Rust: refs.rs STATE | refs.rs
refs | Failed fetch goes to the Errors panel and recovery is told | missing (part 2): refsync.rs records the error; no errors-crate call found | grep refs in errors/health: none
refs | Files a review session read are kept per session and reused by the private review (changed since) | in Rust: settings/src/refsread.rs, reviews/src/refschange.rs | `refs-session` and `refs-read` notes in pr-watch.db; test reviews_out_of_date.rs
refs | One sync at a time (lock) | missing (part 2) | no lock seen in refsync.rs

## reviewask
reviewask | Ask for reviewers: when code owners asked nobody and nobody reviewed, request one recent reviewer, in turn by login | in Rust: merge/src/ask.rs `first` | test pr_merge.rs
reviewask | Recent reviewers = merged PRs of last 30 days; never a bot, never you, never the PR's author | in Rust: ask.rs `reviewers`, DAYS=30 | ask.rs
reviewask | Once per PR | in Rust: ask.rs note ASKED | ask.rs
reviewask | GitHub refuses a person: next in turn is tried | in Rust: ask.rs `first` loop | ask.rs
reviewask | Switch "Ask for reviewers" (tickets.ask_reviewers) honoured | different: the key is read by no code (grep 2026-11-03: only settings/defaults.rs and pages/table.rs); the page offers a switch that does nothing | item rust-every-setting-is-read lists it
reviewask | Only for PR Watch's session PRs on a ticket | different: run, pr_merge.rs `a_new_pr_with_nobody_asked_asks_one_reviewer_once` asks for an ordinary own PR with no ticket session | item rust-parity-write-guards
reviewask | Ask again after a push loses an approval/change request, once per push | in Rust: ask.rs `again`, AGAIN note | ask.rs
reviewask | Ask again only once their comments are answered | in Rust: ask.rs `lost` (waiting threads) | ask.rs
reviewask | Ask again switch (ask_again.on) honoured | different: the key is read by no code (grep 2026-11-03, as above) | item rust-every-setting-is-read lists it
reviewask | A push that only rebased loses nothing (range-diff "=") unless GitHub dismissed | missing | `lost` compares heads only; rebase-only push re-asks
reviewask | Only inside working hours | missing | no hours check in ask.rs
reviewask | Never a draft, never a bot, never you | in Rust: ask.rs `run`/`person` | ask.rs
reviewask | actions.log line "asked X to review again: a push since their review" | in Rust: ask.rs (same words) | ask.rs
reviewask | Network failure -> Errors panel (Ask for reviewers) / step error (Ask again) | missing (part 2): only a log line | ask.rs log::action

## reviews
reviews | Review pass in six steps with live status on the card | in Rust: reviews/src/passsteps.rs, view.rs | tests status_reviews.rs
reviews | Lock = REQUEST_CHANGES "Reviewing . step N of 6", refreshed ~1 min, dismissed at end | in Rust: reviews/src/lock.rs, lockbody.rs | tests reviews_lock_note.rs
reviews | Lock shows questions / broad search / limits fold ("What the review checked") | in Rust: reviews/src/lockqa.rs | lockqa.rs
reviews | Verdict + triage note posted at end, head marked reviewed only when both posted | in Rust: reviews/src/endpass.rs | test a_pass_claims_locks_posts_and_ends...
reviews | `--verdict request` posts no review: the lock is the only change request, it comes off as always, a dropped approval stays gone | different until 2026-11-03 (Rust posted REQUEST_CHANGES "the comments above need an answer"); now as before | test a_full_review_that_ends_with_request_posts_no_review_and_dismisses_its_lock
reviews | Every GitHub comment carries the footer once | in Rust: reviews/src/github.rs, core/src/footer.rs | github.rs
reviews | Runs kept per PR (GET /api/runs), What it did | in Rust: reviews/src/runs.rs | runs.rs
reviews | Queue: Review now, Go first, your order, longest waiting, smallest | in Rust: reviews/src/queue.rs, press.rs | test reviews_queue.rs
reviews | Stop, Close, Pause, Resume, busy question, passes at once per queue | in Rust: reviews/src/press.rs, rules.rs | press.rs doc
reviews | Holds: usage limit, hours, pause, network, plan limit; the one that ends last shown | in Rust: reviews/src/holds.rs, view.rs | holds.rs
reviews | Day's limit of passes | in Rust: reviews/src/limit.rs, time.rs | limit.rs
reviews | Levels Full / Comments only / Only when you ask / Not reviewed, rules per repo+author, approve by itself | in Rust: reviews/src/level.rs | level.rs
reviews | Approve / Approve again button at the offered head | in Rust: reviews/src/approve.rs | approve.rs
reviews | Private review of own PR: nothing to GitHub, findings as card items, Mark done / not relevant / left as is | in Rust: reviews/src/mine.rs, findings.rs, mark.rs | test reviews_private.rs
reviews | Model and effort per kind of session (Settings > Model per review, "Default" = Claude's own) | in Rust: sessions/src/options.rs, settings (auto_review.models) | table.rs line 249
reviews | Sessions sheet: every session started, live or ended, paged | in Rust: sessions/src/page.rs, view.rs (db, not sessions.log); "started" is the latest start (`began`; the old list had one entry per start); a plan or build session with a ticket key and no PR is a row too, named "<repo> <KEY> · plan session" (repo from the key's `@repo` or the ticket folder), with Open terminal and Export; each button sends the row's id as `session` (new: the old list had no such row) | page.rs PER_PAGE
reviews | Rogue sessions counted, red row, End it | in Rust: sessions/src/page.rs `of_rogue`, serve/src/sessions.rs; health lists them | page.rs, health/local.rs
reviews | Rogue warning at each check in Errors panel | missing (part 2): only in health problems | health/local.rs
reviews | Session's tool calls judged: every command needs a "why"; hook refuses without | in Rust: features/guard (whole crate), sessions/did.rs | guard/src/lib.rs doc
reviews | Hook rewrites by the person's own tools (rtk prefix) also allowed/denied | missing | no rtk handling in guard
reviews | Opus session that runs alone keeps going (standing paragraph, nudge twice) | in Rust: features/sessions/src/keepgoing.rs (standing paragraph, shared nudge), reviews/src/goon.rs | keepgoing.rs doc
reviews | Peak memory per running pass, queue average, "how many it needs" | missing | no memory sampling found
reviews | Pass folder: your repo's or prw clone + worktree per pass; .claude kept out of git | in Rust: core/src/checkouts.rs (worktrees) | checkouts.rs
reviews | Claude Code folder trust for prw's folders | in Rust: sessions/src/launch.rs, core/src/session/env.rs | launch.rs
reviews | Window ended: when it closes, card says why; reopened session | in Rust: sessions/src/end.rs, serve/src/terminal.rs (resume) | end.rs
reviews | Queued PR retaken after what held it has gone (Auto review) | in Rust (part 2): holds + queue recompute each check; no "again" list | act.rs `discover`
reviews | Turning a switch off takes its PRs off the queue | in Rust: reviews/src/act.rs (drops PRs that no longer need a pass) | act.rs doc
reviews | A pass never starts for a head already reviewed with nothing new since | missing (part 2): head-based in claim.rs; "news since the mark" (others since, silent approvals) not found | claim.rs
reviews | A review answering your session (thread review), messages to session by one door | in Rust: fix/src/tell.rs, sessions/src/event.rs | tell.rs
reviews | Story footer (the story's PRs shown under every message to a session) | missing (part 2) | grep story footer: none
reviews | Review timer window | not a Rust thing (part 2) | no TIMER in reviews/sessions
reviews | tmux/claude/skill missing -> Errors panel | missing (part 2): host is prw's own; no check in health for claude | health

## selfcheck
selfcheck | "Am I healthy?": green or one line per problem | in Rust: health/src/lib.rs, `prw health`, GET /api/health (serve/src/reports.rs) | lib.rs
selfcheck | Problems: gh login, state folder size, config, failed steps of last check, rogue sessions, open errors | in Rust: health/src/github.rs, local.rs | local.rs
selfcheck | Each line has its time, owner and rule | in Rust (part 2): Rust Problem has id + text only | health/lib.rs Problem
selfcheck | Open errors only if first seen over an hour ago and seen in last 30 min | in Rust (part 2): Rust lists every open error/critical at once | local.rs `errors`
selfcheck | Session waiting on PR Watch over 30 minutes | missing | no rule in health
selfcheck | Flow rules: late moves, missed moves, tables vs facts (state-machine.log) | in Rust: health/src/flow.rs (late), missed.rs, truth.rs, the tables' `expects` and `truth` columns (core/src/table.rs); tests sessions_end_and_flow.rs, health_flow.rs. Differences: Rust has no `jira` table, so a merged PR expects only its ticket's step, finishing, not the Jira move after it; a PR with no ticket, or whose ticket has another PR open, expects no step; GitHub's word on a PR is the picture the check kept, not the cards file | health/src
selfcheck | No problems while paused for network | missing (part 2) | not seen in health
selfcheck | Exit code 0 green / 1 not | in Rust (part 2): not read | errorwords.rs

## sessions
sessions | Names <job>-<ticket>-<repo>-<pr>, jobs plan/build/review/fix/conflict/check | in Rust: sessions/src/options.rs `name`, guard Kind specs | options.rs
sessions | Second session of same job gets -2, -3; a name is never reused | in Rust: sessions/src/record.rs `claim` (round suffix from db rows) | record.rs 126-137
sessions | tmux-unsafe characters replaced | different (part 2): only spaces replaced; "." ":" not | options.rs
sessions | Message for a PR goes to the session the table names, not by name | in Rust: record.rs `of_pr`, fix/src/tell.rs | record.rs
sessions | Old-named sessions keep their name until they end | in Rust: types/src/oldpaths.rs, switch/ | switch crate
sessions | Windows that are not jobs (chat, your own "mine") | in Rust: sessions/src/mine.rs, chat/src/session.rs | mine.rs

## settings
settings | config.json with defaults; empty means default | in Rust: settings/src/defaults.rs, check.rs | defaults.rs
settings | Save checks every field as typed (same rules page and server) | in Rust: settings/src/fields.rs, check.rs, pattern.rs, apply.rs | fields.rs
settings | Save writes whole, keeps .bak, logs each change in settings.log | in Rust: settings/src/file.rs `ConfigFile::save`, changes.rs | file.rs, changes.rs
settings | Undo last save with preview | in Rust: settings/src/undo.rs | undo.rs
settings | Config that does not parse: app keeps running on last good (.bak) | missing (part 2): file.rs reports "broken" + health line; no fallback to .bak seen | file.rs, health/local.rs
settings | Rules: four groups, resolved per repo and author, most specific wins | in Rust: reviews/src/level.rs, settings/src/rows.rs | level.rs
settings | Rules check while editing + effective grid (POST /api/rules/check) | in Rust: settings/src/rows.rs `Rows::check`, effective.rs | rows.rs
settings | Working hours and their words | in Rust: settings/src/workinghours.rs, actions.rs `Press::put_hours` | workinghours.rs, actions.rs
settings | Save, first run and the switch keep every key the form leaves out (groups, rules, reference_repos, each repo's switches, folder, host, short name) | in Rust: settings/src/apply.rs; the switch writes no config | tests settings_keep.rs, first_run.rs
settings | Switch table (names, step, key, words) + flipping by page, panel, command | in Rust: settings/src/switches.rs (the table), settings/src/actions.rs `Press::flip` (the flipping), prw `<switch>` words | switches.rs
settings | Older config shapes (boolean switches, enabled) moved | in Rust: settings/src/file.rs `ConfigFile::moved` | file.rs
settings | Phone may not change risky keys | in Rust: settings/src/apply.rs RISKY | apply.rs
settings | Save only shown after a change; login/repo readable checks on Save | in Rust: settings/src/github.rs; pages JS shared | github.rs
settings | Team presets, permission rules for agents, reference repos list (new/extra) | in Rust: settings/src/presets*.rs, permissions.rs | presets.rs

## settle
settle | Review offers a best fix, your session takes it or counters; better fix wins | missing (part 2): item states Debating/Agreed/YourCall with `pick` exist (pr/src/item.rs); no "best fix checked" step | item.rs
settle | Each round must bring something new; repeated position or 3 rounds goes to you | missing (part 2): Debating has a time limit (30) not a round count | item.rs
settle | Agreed fix built, tested, staged by your session; review marks fixed after reading it | in Rust: item.rs Agreed -> FixedLocally -> Staged -> Pushed -> Done | item.rs
settle | Card shows each finding's state and what is left for you | in Rust: cards/src/status.rs, fix/src/thread.rs | thread.rs

## shortpasses
shortpasses | Conflict pass: short session on others' PR in conflict, one comment with per-file suggestion (switch suggest_conflicts) | in Rust: reviews/src/short.rs, conflictpass.rs, shortlook.rs (`prw review conflict-start|conflict-end`) | short_passes.rs; a new pass starts when the head moves (the old app also when main moved: question)
shortpasses | Failing-check pass on others' PRs: reads logs, says what/why/fix; Failing checks section in triage note | in Rust: checkspass.rs (`prw review checks-start|checks-end`), the comment of its own | short_passes.rs
shortpasses | Short passes wait after full reviews, count toward daily limit | in Rust: queue.rs rank, start.rs `begin` counts it | queue::tests::a_short_pass_starts_after_every_full_review_but_after_none_asked_for, short_passes::a_short_pass_counts_toward_the_days_limit_and_waits_when_it_is_used
shortpasses | For YOUR PRs: failing required check re-run once, then check session | in Rust: merge/src/checks.rs (rerun, sessions) | merge/src/lib.rs doc
shortpasses | For YOUR PRs: conflict gets a solving session instead of a suggestion | in Rust: rebase/src/conflict.rs | differs on purpose

## skills
skills | Review skills installed as your own writable copy, linked in ~/.claude/skills | in Rust: install/src/skills.rs | skills.rs
skills | Update merges your edits with the release's (three-way), clash to Errors | in Rust: updates/src/apply.rs `merge_skills`, install/src/merge.rs | apply.rs 237-255
skills | Ticket board as an extra, ticket-workflow skill switch | in Rust: install/src/board.rs, extras.rs | extras.rs
skills | Channels of older versions closed at sync | in Rust: types/src/oldpaths.rs names "channels/", switch/src/old_files removes it | oldpaths.rs
skills | Older install's skill links into a pr-watch copy replaced | in Rust: switch crate | switch/src
skills | Which Claude session made an edit to an installed skill | missing | no skillauthor logic

## statefolder
statefolder | One table of every path written, owner, lifetime | in Rust: core/src/paths.rs ENTRIES, `prw paths` | paths.rs
statefolder | Sandbox test fails and names a path the table lacks | missing (part 2): ENTRIES used by prw paths and old_files; no such test seen | grep

## stuckwatch
stuckwatch | Check awake 10 minutes is stopped | in Rust: loop/src/watcher.rs LIMIT_SECS=600 (PRW_CHECK_LIMIT_SECS) | watcher.rs 120-130
stuckwatch | Says so in actions.log and reports an error (once) | in Rust: watcher.rs log::action + round::reported | watcher.rs
stuckwatch | Saves every thread's stack to watcher-stuck-<time>.txt | missing | file only cleaned by switch/old_files
stuckwatch | Ends the process and its child commands, restarts | different (part 2): tokio timeout drops the wait; spawn_blocking work may keep running | watcher.rs
stuckwatch | Not counted while paused (network) | in Rust (part 2) | not seen

## teamcomments
teamcomments | Teammate's open line comment shown as finding "From reviewers": from, path:line link, outdated, text | in Rust: check/src/read.rs open_thread, cards/src/team.rs | team.rs
teamcomments | Last 3 comments of a thread (older folded) | missing (part 2): only the first comment of the thread is read | query.rs comments(first: 1)
teamcomments | Your reply last: "answered, waits for X", muted | in Rust: read.rs `answered` | read.rs
teamcomments | Resolved on GitHub: muted "resolved" | in Rust: check/src/read.rs keeps them in `Picture.resolved`; cards/src/team.rs lists them muted | team.rs
teamcomments | Change request turns card amber "Changes requested by X" | in Rust: read.rs waits "changes requested", cards/src/mergeline.rs | mergeline.rs
teamcomments | Comments in the PR conversation and a review's own text shown as findings | in Rust: pr/src/conversation.rs, check/src/read.rs | teammates_comments.rs
teamcomments | Your reply in the conversation answers only the comment it names (link / quote / @login) | in Rust: pr/src/named.rs, push/src/post.rs | named.rs tests
teamcomments | Skipped: your own, bots, hidden, PR Watch's own posts, short LGTM reviews | in Rust: pr/src/conversation.rs | conversation.rs test
teamcomments | Auto-fix sends each new comment to the ticket's session | in Rust: fix/src/autofix.rs, tell.rs | fix/lib.rs doc
teamcomments | Word `comment <id> fixed / your call / not changed <why> --reply --folder --diff` | in Rust: fix/src/comments.rs (folder; --diff via place) | comments.rs
teamcomments | Under comment: "fixed, staged", "fixed, pushed <sha>", "your call", "not changed" | missing (part 2): note "said" kept; card wording not checked | comments.rs
teamcomments | Draft reply with Post (once, in your name) | in Rust: fix/src/comments.rs `post`, push/src/post.rs | post.rs
teamcomments | Reply posted after the push; Auto-push posts it itself | in Rust: push/src/act.rs, post.rs `due` | post.rs
teamcomments | Re-read the thread right before posting; nothing goes if a newer reply/comment exists | in Rust: push/src/reread.rs | teammates_post.rs
teamcomments | Post every reply switch ("not changed" replies go up too) | in Rust: push/src/reply.rs `not_changed_due` (a written "not changed" reply is due at the check when nothing is staged and no open comment said fixed) | post_not_changed.rs
teamcomments | Comment holds Merge until the teammate reads your reply (unread) | missing | no readback
teamcomments | A post that may have landed (timeout) not posted again until the next read | in Rust, by another way: push/src/reread.rs reads the thread again just before each post and posts nothing when a reply of yours is there | teammates_post.rs
teamcomments | Approving review's note settled by "not changed": muted, merge not held | in Rust: check/src/settled.rs | teammates_comments.rs
teamcomments | pr-watch never resolves a thread | in Rust: no resolve call in push/fix | post.rs
teamcomments | Mark (status menu, here only), Copy as prompt | in Rust: comments.rs `mark`; Copy is page JS | comments.rs

## terminal
terminal | Open terminal on a card: session screen in the page, input, resize, close | in Rust: serve/src/terminal.rs (own host, not tmux) | terminal.rs doc
terminal | Closed session resumed first | in Rust: terminal.rs (X-Terminal-Reopened) | terminal.rs
terminal | Export screen as Markdown | in Rust: terminal.rs (new) | terminal.rs

## thread
thread | `reply <repo> <pr> <id> "<text>" [--diff|--folder]` on a finding | in Rust: fix/src/items.rs `reply`, prw reply | items.rs 170
thread | Replies shown under each finding on the card | in Rust: cards/src/status.rs, fix/src/thread.rs | thread.rs
thread | Review's answers in the same thread; PR Watch tells your session (result, mark, teammate comment, failing check) | in Rust: fix/src/tell.rs, message.rs | tell.rs
thread | Word on a failing check (`reply ... check:<name>`) kept for the card | in Rust: fix/src/items.rs `reply` keeps it, fix/src/thread.rs lists it in `thread.threads` | items.rs
thread | Tell about a rebase of the PR or its skip | missing (part 2) | see rebase

## ticketchat
ticketchat | Chat button on ticket card; chat is the generic chat part with a spec | in Rust: chat/src/spec.rs TICKET | spec.rs
ticketchat | Chat borrows the ticket's own session, starts nothing, ends nothing | in Rust: own session, no borrow (DECISIONS 2026-10-27): Rust Ticket chat has its own session (started on open, ends after 30 idle min), `"borrowed": false` | chat/src/session.rs line 2
ticketchat | While the session has a question open, typing answers it (same mark as My tickets) | in Rust (part 2): ask.rs has "answer while its ask is open" for chat's own session | chat/src/ask.rs
ticketchat | Session's ask, step planned, step pr, ticket-needed show as question, plan card (Build it), PR card, Open a ticket / Chat about it / Not needed; unask and build start as lines | in Rust: chat/src/mirror.rs | mirror.rs doc

## updates
updates | Check for updates, Update button, one safe path (app zip swapped, or checkout fast-forward to tag) | in Rust: updates/src/apply.rs, appswap.rs | apply.rs
updates | SHA-256 and signature checked; swap only between two watcher checks | in Rust: appswap.rs | appswap.rs
updates | Automatic update, once per release, notification, retry 30 min later | in Rust: updates/src/auto.rs | auto.rs
updates | Waits only if a running job uses what changes; ask/wait/finish/stop | in Rust: updates/src/hold.rs | hold.rs
updates | Beta updates | in Rust: updates/src/releases.rs, look.rs | look.rs
updates | Look at start and every 6 hours; quick look with ETag | missing (part 2): time.rs rules present; ETag quick look not found | grep etag: none
updates | "Updating to vX" mark while installing | in Rust: updates/src/saved.rs `installing` | saved.rs
updates | What's new opens once after update with every release since last shown | in Rust: updates/src/whatsnew.rs, GET /api/whatsnew | whatsnew.rs
updates | One line per update in actions.log | in Rust: updates (doc) | lib.rs doc
updates | Update lock; stale lock taken over | in Rust: updates/src/lock.rs | lock.rs
updates | A checkout's edited skill files kept in skill-edits/<time> before replacement | different (part 2): replaced by three-way merge (your edits kept in place) instead | apply.rs merge_skills
updates | prw binary built/prebuilt for a checkout | not a Rust thing (part 2): binary is the app itself | apply.rs
updates | Release cut (CHANGELOG Unreleased -> release), reapply | not a Rust thing (part 2): notes.rs cuts sections; release tooling is dev side | notes.rs

## waits
waits | Mark "Waits for <who>: <what>" with link on a PR and the PRs on it, or whole story | in Rust: merge/src/waits.rs, pr/src/waits.rs | waits.rs
waits | `wait` / `unwait` words and card form + Clear | in Rust: merge/src/waits.rs, serve/src/mergepress.rs (/api/waits/set, /clear) | mergepress.rs
waits | Merge holds "held: waits for X"; "held: your go" for a mark on you | in Rust: pr/src/waits.rs `words` | waits.rs
waits | Mark reaches PRs stacked on it (base chain) | in Rust: pr/src/waits.rs `marked` DEPTH 8 | waits.rs
waits | "Your" detection (login, GitHub name, first word) | missing (part 2): only the literal word "you" | waits.rs words()
waits | Mark goes when no open PR of the story / its PR is no longer open | missing (part 2): no cleanup code found | grep waits:: callers
waits | Merges after another PR of its ticket: "waits for web #45 to merge", cleared when merged | in Rust: pr/src/waits.rs `held` AFTER | waits.rs
waits | "#45 closed unmerged" yours to clear | in Rust: waits.rs | waits.rs
waits | Plan's "Merges first" sets the after-mark automatically | cannot run cheaply (part 2): `prw wait --after` exists; the plan session setting it not seen | tickets grep
waits | Each change one line in actions.log | in Rust: merge/src/waits.rs | waits.rs
waits | Command refuses while the subtask's story is not known yet | different (part 2) | -

### Part C: tickets and the loose files of bin/

# Parity C: bin/tickets + loose bin/*.py, *.sh  vs  crates/features/*, crates/core, crates/prw
Format: file-or-folder | behaviour | in Rust: path / missing / unsure | evidence
Paths are under crates/ (features/tickets/src = T). Read by docstring plus grep of Rust; no Rust run.

## Part 1: bin/tickets
tickets/read,search,fields,ticketread | Jira read at each check (all your tickets, done or not, rank, pages, sprint and points fields) | in Rust: T/read.rs, T/lib.rs check() | JQL paging, field lookup, kept in db
tickets/read | Read again when the tab opens with a read older than one check | in Rust: T/lib.rs opened() | rule is 60 s, not "one check"
tickets/read | Failed Jira read goes to the Errors panel and clears when a later read works | in Rust: T/lib.rs failed_read | report/recovered
tickets/view | Tab text: no-login line "Connect Jira to see your tickets.", "Jira refused your login", "Jira did not answer HH:MM" | in Rust: T/view.rs | strings found
tickets/view | Groups: active sprints, Started outside sprint, future/past sprints, Backlog, Done folds, story with subtasks under it, grey rows of others | in Rust: T/view.rs | header comment, place()
tickets/own,card,situation,delivery | Row/card lines of the session's state, owner line "You:" / "Nothing for you now:" | in Rust: T/stage.rs, T/card.rs, T/step.rs | different wording and state set, same idea
tickets/start,starts,storystart | Start on a To Do ticket: pick repo, own checkout, plan session, Resume on stopped | in Rust: T/work.rs start/resume, T/button.rs (the row's Start and Resume), T/storystart.rs (one Start on the story row, Stop on the story) | POST /api/tickets/start, /resume; tickets_start_button.rs, tickets_story_start.rs
tickets/pick,repoclues,clonefiles | Repo pick by clues: title tag, components, Deployable line, parent's merged PRs | in Rust: T/pick.rs | own text + parent PRs
tickets/pick,repoclues,clonefiles | Repo pick by more clues: most PRs/branches of parent and siblings, a file name in the title found in the clone, repo search for names the ticket uses, Jira-linked tickets | partial: the story's words and a search of each watched repo's code for the names the ticket uses are in Rust; most PRs/branches of parent and siblings and Jira-linked tickets are missing | T/pickcode.rs, T/pick.rs
tickets/start,who,branches | Start refuses when someone is on the ticket (teammate PR, branch on origin, your PR/session/WORK.md) and the row says who | in Rust: T/who.rs, T/button.rs, work.rs `found` and `on_it` | tickets_my_session.rs, tickets_start_button.rs
tickets/branches | Branches on origin that name your tickets read after each Jira read | in Rust: T/branches.rs `look` (paged, one list per repo; a repo that fails keeps its last and is in the Errors panel) | tickets_branch_errors.rs
tickets/triage | Unassigned subtasks of an untouched story you own are assigned to you after each read (a Jira write) | in Rust: T/triage.rs (one `claude -p` turn through core/turn.rs, one story per check; "you" assigned with one PUT after a look at Jira; "For <who>", "Unsure" and "Sorting" on the row); the old order's reading of the answers' "after" is the row tickets/subtasks,order | act_triage_assign.rs
tickets/sprintmove | Start on a future-sprint ticket moves it into the board's active sprint (Agile API) | dropped on 2026-11-10: Start leaves the sprint as it is (T/storystart.rs, tickets_story_start.rs) | -
tickets/stop | Stop on the card ends session, keeps branch/worktree/plan; row says you stopped it | in Rust: T/work.rs stop | POST /api/tickets/stop
tickets/start | Build it (button) tells the plan session to go on as the build | in Rust: T/lib.rs build_it, T/work.rs | POST /api/tickets/build
tickets/door,click | Click carries the page's version, stale click refused with one line | in Rust: T/click.rs | STALE
tickets/answer,drafts | Answer a session's question on the card with Send; drafts named in the question shown with Copy | in Rust: T/answer.rs, T/draft.rs, T/drafts.rs | long answer into a file: in Rust (part 2)
tickets/dialog,dialogpick | Claude's own question dialog shown on the card, a click presses the keys in its window | in Rust: T/dialog.rs | POST /api/tickets/choose
tickets/storywork | Story card shows questions of the session under its subtasks' keys | missing (part 2) | no story-level merge of step/question seen in T; subtask keys have own steps
tickets/flow,autoplan | Plan by itself (To Do, active sprint, nobody on it, no open "is blocked by", Jira rank, working hours) | in Rust: T/auto.rs | header; adds "Sessions at once" cap (new)
tickets/autobuild | Build by itself builds every ready plan inside working hours | in Rust: T/auto.rs | move_step "Build by itself"
tickets/autoplan,view | Row says "Queued · 1st" while Plan is on | in Rust: T/waiting.rs, auto.rs `queue` | tickets_waiting.rs
tickets/buildwait | "Builds by itself · waiting since HH:MM", amber after a while, one Errors record | in Rust: T/rules/buildwait.rs (the words and the 10 minutes), T/buildwaits.rs (the kept wait, the record), T/stage.rs (the row) | T/tests/auto.rs `build_by_itself`
tickets/newkeys | Tickets the New ticket chat created are never planned by itself | in Rust: Plan by itself starts nothing the New ticket chat made | parity_loop_b.rs `a_ticket_made_by_the_new_ticket_chat_is_never_planned_by_itself`
tickets/testing | A ticket in testing stays yours; "Testing statuses" setting names extra ones | in Rust: T/testing.rs (the search, the row, left.rs) | tickets_testing.rs
tickets/reviewers | Ask for reviewers on a PR of a ticket session when GitHub asked nobody (one recent reviewer, once) | in Rust: features/merge/src/ask.rs | only a PR whose ticket has a session of PR Watch; a PR made by hand asks nobody
tickets/automode,ticketauto,autoswitch | Fully automatic switch (Start dialog and card): its PRs get Auto-fix and Auto-push at first sight, flip reaches open PRs | in Rust: T/autofix.rs | flip(), "never set again"
tickets/instructions,instructionroutes,changes | Settings list of your files/skills/texts: add, edit, remove, per repo | in Rust: T/instructions.rs, T/changes.rs, serve/src/instructroutes.rs | list.json kept in same place
tickets/extraprompt,skillload | At a start your instructions go to the session: instructions.md / instructions-shared.md files, skills.md added to its system prompt before its first call | missing (part 2) | T/instructions.rs for_start puts lines in the first prompt only; no files, no skill file
tickets/rules | Private review of the PR reads your rules first and never raises what they rule out | missing | no rules line in reviews crate
tickets/mysession,ticketmine | Row menu "Start in my session" (skill from Settings), opens your own session and claims the ticket; menu "Open terminal" | in Rust: T/mysession.rs, sessions/src/mine.rs open_ticket, serve/src/tickets.rs `/api/tickets/mine` | tickets_my_session.rs
tickets/jiramoves,move,movepoints | Four Jira moves (start, pr, merge, story): By itself or Ask me, Move / Not now, row question | in Rust: T/moves.rs, T/points.rs | notes jira-move
tickets/jirapath | Shortest transition path, avoids Done/Blocked/Closed | in Rust: T/path.rs | same rules
tickets/qacall | "Can QA test it: No" in the status comment sends a merged ticket to Closed | in Rust: T/moves.rs, features/jira/src/qa.rs | grep found phrase
tickets/jiramoves | Settings page: Jira moves with project statuses and read-again | in Rust: T/statuses.rs, serve/src/tickets.rs | /api/tickets/jiramoves(/read)
tickets/left | Before the push: ticket reassigned, Done or out of its sprint stops the session | in Rust: T/left.rs | reassigned and Done yes; "out of its sprint" not seen: in Rust (part 2)
tickets/claims,ticketclaim | claim-ticket / unclaim-ticket: PR Watch keeps off, session stops before next step | in Rust: T/claims.rs, prw ticketwords | exit 3 behaviour
tickets/finish,delivered | After the merge the session finishes the delivery (QA note), Settings switch "Finish in Jira" | in Rust: T/finish.rs, T/late.rs | late.rs adds an Errors record
tickets/mergedend | Session ends once its PR merged, after the stay-open time | different (part 2) | T/flow.rs ends the session when the PR opens instead; different timing
tickets/subtasks,order,prs,stalled | A story's subtasks go one at a time, next starts when the PR is open/merged/closed; order by needs, blockers, rank; stalled subtask restarts | different (part 2) | T/auto.rs: a subtask waits for a sibling not done; no order by "needs"/blockers, no stalled restart seen
tickets/parts | Session in each other watched repo the plan names, PR order kept | in Rust (My tickets part 7) | tickets/src/parts.rs: a build session keyed `<KEY>@<repo>` starts once the plan is ready, is told Build it, opens its PR with `prw pr-staged <KEY>@<repo>`, ends with its PR or its ticket's stop, and the plan's `Merges first:` holds the other PRs (`prw_pr::waits`); `tickets_parts.rs`. Not done: a part that crashed is not started again, and its card line
tickets/plan | plan.md read for row/card: Repo, Why this repo, Also needs, Tests not run here, Not run by CI | partial: Repo, Why this repo, Also needs, Tests not run here and each criterion with its status are on the card (plan.rs, card.rs); Also in and Merges first start the parts (parts.rs) | tickets_plan_card.rs
tickets/repomove | Move the ticket to another repo (by your yes or the session) | in Rust: T/repomove.rs, T/answer.rs | "Move to <repo>?"
tickets/reminders | One reminder per waiting state (plan ready, stopped, asks you, not yours, waits for GitHub, held, merge refused), after N hours | in Rust: T/remind.rs | tickets.remind_hours
tickets/questions,decisions,questioncopy | Questions for others in parts with copy-for-Jira text; answers become decisions of the story | in Rust: T/others.rs, T/question.rs | copy text forms: missing (part 2)
tickets/decisions,selfticket,architectask,rules | Decisions and your rules read by the private review; a new decision marks the review out of date; an "against" verdict is asked of the architect once, its answer settles the decision | in Rust (My tickets part 8) | tickets/src/decisions.rs, forreview.rs; reviews/src/mine.rs reads them in `self-start` and asks at `self-end`; `reviews_private_ticket_reads.rs`. Not done: a "doc lag" verdict's heads-up on the card, and the verdicts' kept record (the question alone holds the merge)
tickets/questions | Row "Waits for a decision"; My PRs ready point 5 | missing (part 2) | no such text; cards/ready.rs not checked for it
tickets/jiracomments | Story card lists all comments on story and subtasks, oldest first | in Rust: T/comments.rs | GET /api/tickets/comments
tickets/groups | Ticket groups for My PRs | in Rust: T/view.rs groups_of, serve/src/tickets.rs | /api/tickets/groups
tickets/statemap,prkeep,prstates,prstand | State map of a PR (done states, to go), "PRs open · 2 of 5 merged" line | in Rust: features/cards/src/map.rs, T/stage.rs | exact line text: different (part 2)
tickets/states,shadow,statelayout,statepage | Ticket state tables, docs page and picture drawn from them | in Rust (part 2) | tables in T/step.rs, T/question.rs; docs picture not found
tickets/failures | Errors panel records for a failed turn ("My tickets") | in Rust: T/lib.rs, T/moves.rs | source "tickets"
tickets/ticketlabels,ticketroot | Folder labels and story of a key found without Jira or a session (WORK.md titles, XML exports) | cannot run cheaply (part 2) | not seen; jira crate has export.rs for the skill
tickets/ticketctl (step, ask, unask, question, decided, repo) | Session's own words, one line why when refused | in Rust: T/words.rs, prw/src/ticketwords.rs | commands listed by prw
ticketdraftctl | ticket-needed, ticket-needed-done: a session asks for a ticket, chat drafts it | in Rust: T/asks.rs, features/newticket | key put under "Waiting on" in the status comment (neededtell.py): different (part 2)
ticketchat, ticketchatmirror | Session's ask/plan/PR/ticket-needed shown in the ticket's chat | in Rust: T/mirror.rs, features/chat | mirror.rs
ticketstart, devhands | Launch: login, git, tmux, own worktree | in Rust: features/sessions/src/launch.rs, T/work.rs | checkout via core/checkouts.rs
ticketgoon | Idle Opus session with steps open gets one nudge naming them, two at most | in Rust: features/tickets/src/goon.rs, sessions/src/keepgoing.rs | goon.rs doc
ticketcheckouts | Ticket checkout removed when all PRs done, no session, nothing unsaved | in Rust: T/cleanup.rs | header
(new in Rust) | A teammate's comment brings the ticket's session back | in Rust: T/back.rs | not in old tickets/ (old: teamcarry)

## Part 2: loose bin/*.py and *.sh
prwatch.py | Config file, state folder, shared helpers | in Rust: core/src/settings.rs, core/src/paths.rs | config in db, old files read in place
pr-watchd.py, stepsrun, checksteps | Watcher every 10 s, check due after interval, four steps, no overlap | in Rust: features/loop/src/watcher.rs, features/check | prw check
watch-prs.py, prbatch, reporead, cardread | Look at each repo: which PRs need a pass; per-PR GraphQL batch; cards file | in Rust: features/check/src/{read,repo,query}.rs, features/cards | different store
eventnews, resolvedby, duringpass | News lines once; who resolved threads; news landed during a pass kept | missing (part 2) | check/ has reads; no grep hit for "resolved by" news rule (reviews/github.rs only)
background, startfail, preparing, startsoon | Auto review starts Claude in tmux, workers per queue, retry at each check, error shown per reason | in Rust: features/reviews/src/{start,session,queue}.rs | "Get code" stage: cannot run cheaply (part 2)
busyfront, queueplace | "All N workers are busy. Start #n now?" and its three answers; place in queue text | in Rust: reviews/src/press.rs, start.rs | header "busy workers"
autohandled, autotakes, reviewsave, minereview, mineevent | Which PRs auto review takes (switch, repo, author, size, daily limit, hours), Auto-review my PRs | in Rust: reviews/src/queue.rs, settings/src/switches.rs | per-author rules: in Rust (part 2)
reviewtools, selftools, fixtools | Allowed and denied tools of each kind of session, don't-ask mode | in Rust: sessions/src/launch.rs, guard | allowed list text: different (part 2)
selfreview, selfstart, selfrecheck, selfmark | Private review of own PRs, nothing posted, recheck by range, mark finding done/not relevant | in Rust: reviews/src, cards/src/ready.rs | not fully traced: missing (part 2)
selfnews, selfrefs, selfticket | Private review out of date when PR, title, ticket in Jira or a reference-repo file changed | missing (part 2) | settings/refsync.rs syncs refs; no stale-mark found
passapproval, stoppedlock, locksleft, passstop, review-status, review-plan | Reviewing lock on the PR kept current, taken off on stop/death, one retry later, approval put back | in Rust: reviews/src/{lockqa,endpass,claim}.rs | locksleft retry: missing (no "locks left")
passfolder, passfound, passnotes, sessionjob, sessionend, sessionlive | Pass folder at head, found counts for Activity, notifications, live line on card | in Rust: reviews/src, features/activity | live line: in Rust (part 2)
planlimit, limitsaid | Claude plan limit met by a pass: pass stops, says once, waits for reset | missing (part 2) | usage/reading.rs and reviews/press.rs mention reset/limit; pass-side stop not traced
netpasses, pausepass, pausedstart, netpause | Network drop pauses the loop, health check every 30 s, paused passes go on | in Rust: features/loop/src/net.rs | pausepass of single running review: missing (part 2)
newerreview | Newer review wins over a reopened session | not a Rust thing (part 2) | not found by grep
refusals | Steps Claude refused a background session shown in Errors | missing (part 2) | not found
checkpass | Failing check gets a short pass with investigation and fix suggestion | in Rust: features/reviews (others' PRs), features/check, features/fix (yours) | -
shortpass, shorttop, solveconflict, conflictsession, stackhand | Solve conflicts: own session, replay seen solution, stacked PRs handed on | in Rust: features/rebase/src/conflict.rs, prw conflicts-solved/-call | replay of seen solutions: in Rust (part 2)
rebasenow, rebasetell, fixmove | Rebase now/all behind; tell the ticket's session after a rebase; fix worktree moves to new head | in Rust: features/rebase/src, features/push | tell + worktree move: missing (part 2)
pushready, pushfixes, pushseen, postreplies, fixplace, localreview | Auto-push when findings settled, one commit, lease; post staged replies; local review before push | in Rust: features/push/src, prw pushwords (post-replies, fixes-staged) | local review of staged fixes: missing (part 2)
pullnote | Session on the branch hears once that PR Watch pushed fixes, "pull" | missing | grep: none
handchange, handgrants | Hand a change to the fix session; lend git rebase --onto / cherry-pick in the worktree | in Rust: prw change/change-done (fix/src/hand.rs), core/src/lent.rs, guard/src/gitcall.rs | leftovers_guard::a_handed_rebase_is_lent_to_the_prs_sessions_in_its_worktree_and_to_no_other_command, a_handed_cherry_pick_is_lent_with_its_continue_and_abort
answers, closedpr, answerclock, reviewowes, openlist | ack / not-mine / open; refused on closed PR; unanswered turns red; "open" lists items | in Rust: prw ack, not-mine, open; features/pr/src | red-clock rule: missing (part 2)
owners, ownerclash, needsyou, promptwait | Owner line per open item; error when parts disagree on owner; "what waits for you"; session waits on prompt | in Rust: features/pr/src/{items,flow}.rs, cards/src/ready.rs | ownerclash error missing; promptwait not a Rust thing (part 2)
claims | claim / unclaim a PR for a session | in Rust: prw claim / unclaim, fix/src/claim.rs | words listed
commentreport, teamcarry, teamcomments | Session's word on a teammate's comment, carried by code | in Rust: prw comment, fix/src/comments.rs | header
devstart, devtell, devintro, devend, devsession, devcheckouts, takeover, fixsession, ticketsession | Auto-fix starts the ticket's fix session, tells it findings, worktrees per PR, ends it, one session per ticket and repo | in Rust: features/fix/src/{autofix,act,thread}.rs, sessions | devend quick-end rule, takeover: missing (part 2)
threadcarry, threadreply, threadreview, threadread, threadsays, threadsender, threadhint, tellcard | Threads carried between your session and the private review, hint at session start, "Tell again" | in Rust: fix/src/thread.rs, prw reply | hint and Tell again: in Rust (part 2)
settlefinding, settle | Review judges your session's answer, each round brings something new | missing (part 2) | not found
storystatus, storyfooter, storywake | prs-status.txt line in session window, status added to each message, session woken only for its own job | missing | grep: no prs-status
reporttell | Private review report reaches the story's session in one template line | missing (part 2) | prw report exists; routing not traced
claudeupdate | Old-Claude-Code session continues in a new window with --resume | missing | grep: none
clonetidy | git tidy-up of own clone when idle | missing | no gc code
codeswap, updaterestart, reapply | After update processes use new code; LaunchAgent/app re-applied | in Rust (part 2) | updates/apply.rs; no hit for these
update, updatestep, updatetop | Look for release, announce, automatic update, fast-forward | in Rust: features/updates, prw update | -
skillsync, skillclash, skilltaken, skilltalk | Writable skill copies, clash with release kept next to yours, settled with the editing session | in Rust: features/install/src/{skills,merge}.rs | settling with session: cannot run cheaply (part 2); skilltaken cannot run cheaply (part 2)
extras | Optional Extras: ticket-workflow skill, ticket board | in Rust: features/install/src/extras.rs | -
setup | Setup wizard and config validation, health self-check | in Rust: features/firstrun, features/settings, features/health | -
healthctl, selfcheck | health: "green" or one line per problem, --json | in Rust: prw health, features/health | -
errorsctl, sendreport | errors, errors-ack, report; failed tell recorded in Errors | in Rust: prw errors, features/errors | -
chatctl, chatreadsctl, chatstart, chatuses | Chat session messages, reading words (code, board, prs), chat session start | in Rust: prw chat, features/chat | -
refs.py | Reference repos sync/status | in Rust: settings/src/refsync.rs, pages/src/refsbox.rs | prw has no "refs" word (button in Settings only)
statesctl | State tables and move log for scripts | in Rust: prw tables, state | -
waitmark | wait / unwait marks on a PR's ticket | in Rust: prw wait / unwait | -
prswitches | Per-PR switches line, --json | in Rust: prw switches | -
phonectl | Phone access off from uninstall | in Rust: features/serve/src/phone.rs, install | -
heldmine | Open in my session on a review the usage limit holds | in Rust (part 2) | not found
buildwait | Wait until no build runs on the Mac | in Rust: core/src/macwait.rs, prw mac-waits | -
follow.py | Follow log files from saved offsets for a Monitor | in Rust: prw/src/follow.rs | -
nowhook, session-start.sh, watch-events.sh | Stop hook, SessionStart hook, events watch | in Rust: install/src/hook.rs, prw session-start | nowhook: in Rust (part 2)
sessiongrants, sessionguard | Guard as PreToolUse hook, per-session grants refreshed each check | in Rust: features/guard, sessions/src/launch.rs | refresh each check: missing (part 2)
rogue, fixname | Rogue sessions listed and ended; PR record vs window name check | in Rust: sessions/src/page.rs, health/src/local.rs | fixname in Rust (part 2)
oneturn, mergefacts, closedpr | One thread turn at a time; merge facts (private review open findings, local-only fixes) | in Rust (part 2) | merge/src checks not traced
errors: jobfiles, jobwait, readsnow, reviewstop, queuetop, firstprompt, updatetop, nowhook | Old-name shims | n/a | no behaviour
pr-watch-ctl.sh | status, run, events, log, notify-test, shutdown commands | in Rust: prw status, run, shutdown, notify-test | -
build-app.sh, release.sh | Build desktop app and DMG; cut a release | not a Rust thing (part 2) | not in Rust crates (dev tools); other slice

### Part D: the page's components, addresses and Settings

# Parity D: page components and Settings, old Python app vs Rust

Method: every address the page calls (grep of api.get/api.post/fetch/EventSource in dashboard/) against the routes in
crates/features/serve/src and crates/features/pages/src; then the fields each component reads against the keys the Rust
code builds (grep of the field name, camelCase and snake_case, in crates/ outside tests). The old Settings page is gone
from the tree; its fields come from `git show 74b3a5d99^:dashboard/index.html` (FIELDS, repoLine, drawConfig) plus
bin/settings/*.py. Checksteps (bin/checksteps) not listed, as agreed.
Tags: `in Rust` / `missing` / `unsure`. "shape" = covered by crates/prw/tests/shapes/*.json (a test reads those fields).

## 1. Addresses (all of them exist)

- in Rust: every /api address the page calls has a route: /api/status, summary, map, map/review
  (serve/src/cards.rs); chat family + ticketchat + newticket/{draft,create,update,unlink,needed,
  needed/open,needed/dismiss} (chatroutes.rs); tickets family incl. groups, comments, read, build, start, stop, resume,
  answer, auto, choose, question, decision, jiramove(s) (tickets.rs); tickets/draft, instructions/* (instructroutes.rs);
  sessions, runs, errors, errors/acknowledge, page-error, health, activity, logs (sessions.rs, runs.rs, reports.rs);
  action, check-steps (action.rs); approve, waits/{set,clear,after/clear}, merged/{remove,branch,clear,branches}
  (mergepress.rs); teamcomments/{post,mark} (fixpress.rs); terminal/{open,input,resize,close,export} (terminal.rs);
  update, update/check, whatsnew (updatepress.rs); usage, usage/mine; later; stream; ui; phone; quit;
  setup/uninstall (installpress.rs); config, config/undo, config/rollback, rules/check, presets*, refs* (settingspress.rs).
- in Rust: old /api/setup/{state,repos,dirs,login,progress,skill,reveal-skill,board-preview} and /api/tickets/mine are
  gone on purpose: the new /setup and /settings htmx pages replace them (setup.rs, tools.rs). No component of
  dashboard/ calls them any more.
- in Rust: POST /api/action words the page sends: run, shutdown, power-on, interval, hours, whats-new, reveal-log,
  rebase-now, conflict-solve, check-rerun, end-rogue, thread-send/-autofix/-autopush/-tell, review-now/-mine/-close/
  -busy, mark-finding, queue-order, at-once, auto-* and repo-* switch words (action.rs, actions.rs, fixpress.rs,
  reviewpress.rs). send-again and start-and-send are chat-message buttons, not action words.
- in Rust (stub on purpose): take-watcher and pause-note-seen answer ok with a note (action.rs retired()).

## 2. Gaps found (each alone)

### Health (ui/health)
- in Rust (part 1): GET /api/health has `checks[]` (id, level, name, text, fix); `claude auth status` is a check (health/src/claude.rs).
- in Rust (part 2): the Claude reachability probe and the pause "paused: can't reach Claude", test check_loop. Not done:
  Health's tab does not show the pause; a restart of `prw serve` forgets the sleep spans.

### Activity (ui/activity, ui/modelweek)
- in Rust (part 3): /api/activity has `models` (kind, label, model, passes, found, missed, units, share), one line per
  kind and model of the last 7 days (usage/src/week.rs), test health_stream.rs. The model is read from the session's
  Claude Code log, with no effort. `found` and `missed` are always null: a question below.

### Live stream and toasts (ui/api.js, index.html HEARD)
- in Rust (part 3): the stream sends `session` (the running passes, each card's lock and reason) and `errors` (the
  badge and the last 15 minutes' notices) when they change; /api/status has `notices` too (serve/src/slices.rs), test
  health_stream.rs. The cards event still follows each change.

### Repos column and cards of others' PRs (index.html, ui/repos, ui/cidot, ui/stalemain)
- in Rust: repos[].mainCi: the CI dot before each repo name (ui/cidot, redSince, readAt), test parity_mainred.rs.
- in Rust: pr.staleMain (the "Base moved / update the branch" pill) and pr.changesUrl (the link on the "Changes requested" pill), test cards_pills.rs.
- in Rust: a red Stale main (required or not, any case) is its pill only: not in ci.failing, not a check row, not CI red, no Re-run or failing-check pass (2026-11-07, the dev chat added it), tests cards_ci_dot.rs, pr_merge.rs, short_passes.rs.
- in Rust: pr.liveLock and pr.readyAt (the lock a pass has up; when its approval was offered), tests status_reviews.rs.
- in Rust: state.configProblem: the "typo in config.json, using the last good settings" bar (cards/src/status.rs, panelbar.rs).
- in Rust: pr.level and pr.levelWhy (the rule, the repo or "global" that gave it), test parity_reviews_d.rs.

### Review queue note (pr.queued; ui/queuerow, ui/minecard, ui/minesay, index.html)
- missing: queued.waitingSince ("waited 12 min, goes first").
- missing: queued.windowOpen ("waits for the review's window to close").
- missing: queued.quietUntil and queued.pushes (private review waits for the quiet time after a push).
- missing: queued.retried (retry count line).
- different (part 2): queued.planUntil: Rust gives queued.usageWait {limit, until, prompt} instead; minesay reads both, queuerow
  reads only planUntil, so "waits: your plan's limit" shows only if usageWait is wired there. Built: place, asked, placed,
  private, order, held, holds, why, at, usageWait. (crates/features/reviews/src/view.rs queued())

### Running review line (pr.background; ui/sessionline, ui/reviewline)
- in Rust: background.endsAt ("stopped at HH:MM if still running"). background.passEndedAt is gone: past.reviewed.endedAt gives the end time on the review line.

### My PRs cards: the private review (pr.review; ui/mineparts, ui/criteria, ui/findings, ui/mineitems)
- in Rust (2026-12-18, the dev chat added this): review carries reviewedAt, head, fixed, carried, ticket, noTicket, acs and its criteria keys. previousHead and recheck ("recheck since abc1234: 2 fixed, 1 new") come from the keep note `review-pass`, written by the end of each private code pass (`PrivateReview::end`); `fixed` counts only what that pass closed, and a finding it found has since "new". Each finding and criterion has a `link` at the head reviewed, and `fallback` and `stays` come with `fix`.
- in Rust: behindMain.forked, behind ("lacks N commits"), pr and main (the base's short head), from one compare per PR of yours, test cards_pills.rs. Not kept per head: asked at each check.
- gone: conflict record `suggestions` and `suggestedAt`: an own PR gets no suggestion pass, the conflict session solves it.
- in Rust: thread.owners/tell are filled by fix/src/thread.rs on_cards; owner.nudged ("nudged at HH:MM" on a Stuck line) is
  the time of the one reminder (fix/src/nudge.rs, test parity_reviews_c.rs). myPrs[].calls/handed/settle/solve/edited/changedSince/startsByItself
  are fixed stubs in status.rs (null, [] or false): missing (part 2) whether another layer fills them.

### Merged lists (ui/merged, ui/mergedlist)
- in Rust: merged[].mergedBy, byYou, branchState (there, deleted, used, fork), usedBy and refused (check/read.rs, cards/merged.rs).
- the commits pushed on a merged PR's branch after the merge (`newCommits`, the page's "N new commits" word) are in Rust now; they
  come inside the queries a check already sends.

### Team comments (ui/teamcomments)
- missing: waits[].missing (part 2) (without it a posted reply always reads "replied").

### Stages map (ui/statemap)
- in Rust: map rows `rounds` (the grey lines under the review map's Running row: when, kind, how it ended; cards/src/rounds.rs,
  test cards_rounds.rs). `notRecorded` is not built, a question below. Rest of /api/map, /api/map/review, mapticket: in Rust (shape).

### My tickets (ui/mytickets, ticketcard, questions)
- in Rust: question.unsent (your words back in the box when the session did not get them, the question stays open,
  tickets_unsent.rs).
- gone (2026-12-21): row.onPrs (the jump from a ticket row to its card on My PRs) and the top-level `points`: the window
  read neither.
- missing: card.untested (the "untested" note under Steps).
- different (part 2): top-level `questions` ("Questions for others") is `[]` in tickets/src/view.rs base; words.rs builds questions
  with parts but the fields pickWhy, case, copies, role are not confirmed in the answer.
- missing (part 2): ui/cover reads g.triedAt (last try of the page's own health); not built.
- different (part 2): ui/workers reads `costs[]` of the answer to a worker-count change; no `costs` key in Rust.

## 3. Components that only draw from fields Rust gives (one line each group)

- in Rust (shape-tested): status header, watcher chip, intervals, hours, repos[].prs, myPrs[] core (state, steps,
  ready, merge, fromReviewers, fixPush, autoFix, thread.tell), background.*, errors summary, sessions slice, ui,
  whatsNewSeen (serve/src/cards.rs + cards/src/status.rs). Components: shell, bell, headerfit, tabbar, tabjump, caret,
  hairline, fold, foldlast, foldpiece, bandfold, readyfold, queuefold, draftfold, recency, recent, pager, dropdown,
  floatmenu, pickmenu, thememenu, wordpick, realinput, scrollhold, inplace, switchhelp, itemwords, duration, tokens,
  parts.js, store.js, api.js, button, cover (except triedAt), cardbar, cardfocus, cardsteps, handedwhat, rowstate,
  nextround, needsyou, minerow, minestrip, mineready, mineswitches, mineflow, owner, telling, waitmark, ci, cirunning,
  checkpills, autofix, onecommit, approve, heldpass, busyask, groupcard, groupskeep, ticketgroups, ticketstage,
  ticketsubs, ticketside, ticketmenu, ticketneeded, newticket.
- in Rust: Sessions sheet (/api/sessions, shape; page, path, rows incl. tmux/pid/rogue/until/units), Runs/did panel
  (/api/runs, shape), Logs sheet events + errors (activity/src/logs.rs: lines, end, older, reset, file, path, total),
  Errors panel (reports.rs panel(); record fields match errorRow), What's new (updates/src/whatsnew.rs:
  entries{version,date,sha,title,lines,parts}, more, ok, message), Chat and Ticket chat (chat/src/view.rs: chat,
  messages, live, busy, now, nowSince, noAnswer, seen), New ticket draft/create/update/unlink/needed, Jira comments and
  groups (shape), Jira moves (shape), Update button (/api/update, /api/update/check), Terminal (open/input/resize/
  close/export), tour (tour* components read page state and samples), menu-bar panel (/panel route, same state).
- in Rust: /api/later parts mytickets, reviewmap, mapzoom (+ mapstates, rowstates, buttonstates) (`Sheet::LATER` in serve/src/sheet.rs).

## 4. Settings (crates/features/pages/src/table.rs, sections.rs, rules.rs, presetedit.rs; crates/features/settings/src)

Section list: in Rust, 14 sections: General, GitHub, Checking, Automation, Reviews, Usage, My PRs, Tickets, Repos &
rules, Jira, Updates, Claude Code, Phone, Advanced; search box, per-section Save/Undo, fold, Re-run setup, Tour,
Uninstall.

### General / GitHub / Checking
- in Rust: title, ui.theme (12 looks), ui.motion, merged_keep, keep_logs_days, github_host, me, GitHub access check
  button, check_interval, notifications.on, working_hours on/from/to, after_hours_interval, errors.still_failing_minutes.
- different (part 2): check_interval, after_hours_interval, merged_keep, update_check_interval, auto_review.max_wait are fixed pick
  lists in Rust; the old time field also took any number in minutes or hours. A hand-written value may be kept but not typed.

### Automation: switches (all 22 rows of switchhelp.py)
- in Rust: Plan by itself, Build by itself, Fully automatic, Private review, Auto-fix, Auto-push, Auto-rebase,
  Auto-merge, Automatic review, Approve when clear, Finish in Jira, Ask for reviewers, Post every reply, Ask again after
  fixes, Solve conflicts by itself, Suggest conflict fixes, Look into failing checks, Notifications, Working hours.
- in Rust (not on Settings, on the page): per-repo Auto review switch (repo-* action word in the Repos column), per-PR
  Auto-fix and Auto-push (thread-autofix/-autopush), a ticket's own Fully automatic (/api/tickets/auto).

### Reviews
- in Rust: review_level, max_lines, max_per_day, quiet_minutes, max_wait, at_once.prs, at_once.mine, when_busy,
  background, session_minutes, stay_open_minutes.
- in Rust (Settings in Rust, part 2): Model per kind of session: one row for each of the 10 kinds (full, recheck,
  mine_first, mine_recheck, description, conflict, checks, channel, planning, building) with a Model list and an Effort
  list, saved under `auto_review.models.<kind>.model` and `.effort` (a row left at "default" is not written).
  Claude Code's real default effort is not named in the list ("Default (Claude Code's)"). Left: Rust reads the rows
  full, recheck, mine_first, mine_recheck, description, fix, conflict, checks, planning, building and chat
  (sessions/src/options.rs); channel is saved but read by no session yet, and fix and chat have no row.

### Usage
- in Rust: usage.read (+ numbers tool), usage.window, usage.week, usage.stop_window, usage.stop_week, usage.resume,
  usage.gap; the usage chart (pages/src/usagechart.rs).

### My PRs / Tickets
- in Rust: auto_merge.method (Merge my PRs with); Jira moves (start, pr, merge, story: status + how), jira statuses
  tool, tickets.testing_statuses, tickets.at_once, tickets.remind_hours, Start in my session (tools.mine), Your
  instructions (add, edit, remove).

### Repos & rules
- in Rust: Repos (owner/name lines, other keys of an existing entry kept), Team presets (use, editor, save, delete,
  restore, preview), Rules (rows: repo, author or group, level, approval, conflicts, checks; drag/Alt+Up/Down; "found"
  notes; add, drop; check as you type via /api/rules/check), Effective settings grid, Groups (name: logins lines),
  Reference repos (lines + Fetch now + fetched-at state).
- in Rust (Settings in Rust, part 2): a repo is a row: Auto review, Short name, Host, Local folder and the Auto-rebase
  check, saved as the old Save wrote them (pages/src/repos.rs; test settings_rows). A row's error stands under it.
- in Rust (part 2): "Add a repo: search yours, or type owner/name": the search lists your GitHub repos by name
  (`/settings/repos/search`, the first run's list), a pick adds a row.
- missing (part 2): the repo's built-in rule shown inside the Rules list (old rulebuiltin, rank 1 line per repo). The grid shows
  the result but I found no built-in row in settings_rules.html.

### Jira / Updates / Claude Code / Phone / Advanced
- in Rust: jira_site, jira_team, work email, API token, Test, tickets_dir; auto_update, update_beta,
  update_show_whats_new, update_check_interval; skills (review skills, waiting PRs hook = session_list,
  ticket-workflow, ticket board), Permission rules (Add them for me + copy); phone_access switch; update_branch.
- in Rust (Settings in Rust, part 2): Phone shows the address, Copy, the QR code and the lines that say what blocks it,
  and the switch acts at once (pages/src/phone.rs); it keeps `phone_access` in config.json.
- in Rust: the "typo in config.json" bar reads `state.configProblem`, which the state carries since 2026-12-18; Settings shows its own
  bar too (the app falls back to the last good config).
- not a Rust thing (part 2): `label` (LaunchAgent name, old Advanced field) has no row; likely retired with the LaunchAgent, but it is still
  in defaults and checked on Save.
