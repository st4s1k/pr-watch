# PR Watch in Rust: what the old app did, and what Rust lacks

Parity check of 2026-11-02 (item "Parity check"). Method: four readers walked `bin/` (every folder and the loose files),
`dashboard/ui` (every address and field a component reads), the config keys (`config.example.json`, a live config and
the 20 Oct support bundle: every key is named in Rust, so no key is unread by name; the model per kind rows are read
through `auto_review.models.<row>`) and Settings (the old page from git history). Each line is marked `in Rust` (with
its place), `missing` or `unsure`, by reading the code and its tests; no `prw` was run on a live setup. The route list
matches: every address the page calls has a Rust route, except the old setup address (`/api/setup/*`), which /setup
replaces on purpose. Not repeated here: the check panel (item rust-check-steps-whole).

Settings reset by the switch (found 2026-10-31): Rust's Save writes only what the form posts (settings/src/check.rs),
so groups, rules, reference repos, per-repo switches and short names go when a form leaves them out; the switch's
carry.rs copies only per-PR marks. Both are in item rust-parity-settings-keep.

## Queued items (one per group of gaps)

rust-parity-settings-keep, rust-parity-settings-screen, rust-parity-health-and-claude, rust-parity-main-ci,
rust-parity-card-pills, rust-parity-queue-lines, rust-parity-merged-list, rust-parity-merge-rules,
rust-parity-push-notes, rust-parity-rebase-extras, rust-parity-short-passes, rust-parity-team-comments,
rust-parity-review-staleness, rust-parity-tickets-start, rust-parity-sessions-and-self-check,
rust-parity-small-leftovers; from part 2: rust-parity-merge-guards, rust-parity-rebase-guards,
rust-parity-jira-foreign-story, rust-parity-write-guards. Their texts say which lines below they fix.

## Part 2 of the check (2026-11-03): settled by running prw

Method: each line below was run as `prw` with the fake gh, the fake Jira and real git on a temp remote (the end-to-end
kit in `rust/testkit` and `rust/prw/tests/testsuite/common`), and compared with the old Python (`bin/`). A gap found is
an ignored test that names its item; the item removes the `#[ignore]`. Built so far: part 1, the irreversible acts.
Left for the next parts: the other `unsure` lines of Part A to C, Part D's, the Python commits after 03cc96464, the live
bugs since the switch, and the spot-checks of the `in Rust` lines that name no test.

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
| Fix push | only after the private review read the change | missing | rust-parity-push-notes |
| Reply post | once, in its thread, a comment never a review | in Rust | act_post_reply.rs |
| Reply post | thread read again, nothing posted when yours is there or a newer word is | in Rust | teammates_post.rs |
| Reply post | Post every reply switch | different (key read by no code) | rust-every-setting-is-read |
| Review post | verdict rules, dismiss at the end | in Rust | act_review_post.rs |
| Reviewer request | only PRs of PR Watch's ticket sessions | different | rust-parity-write-guards |
| Reviewer request | Ask for reviewers and Ask again switches | different (keys read by no code) | rust-every-setting-is-read |
| Reviewer request | inside the working hours, only the rebased ones asked again | missing | rust-parity-rebase-extras |
| Jira write | only by PR Watch's code, never a session; a move only from To Do or not out of done | in Rust | act_jira_move.rs, tickets_jira.rs |
| Jira write | nothing for a story that is not yours or its subtasks | different | act_jira_foreign.rs, rust-parity-jira-foreign-story |
| Jira write | create once, a likely duplicate waits for your answer | in Rust | act_jira_create.rs |

## Part 3 of the check (2026-11-03): the "in Rust" lines that people see, run once

Method: as part 2, and in both directions. First the GitHub writes: every write call of the old app (`bin/`: `gh api -X`,
`gh pr merge/edit`, `requested_reviewers`) against every write call of Rust (`rust/`). Built so far: part 1, the GitHub writes.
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
| Failing checks in the triage note or a comment of its own | checkpass.py | missing | rust-parity-short-passes |
| Conflict suggestions as one comment on others' PRs | rebase/conflictsteps.py | missing | rust-parity-short-passes |

A write that Rust makes and the old app never made: none found; every Rust write above has an old one.

Not yet run (part 2): one rebase run at a time, the lock; resolving threads (the session is told never to resolve one).

## Questions for the maintainer (not queued: possibly not needed)

- Rtk-style hook rewrites in the guard (bin/reviews): needed, or specific to one setup?
- Peak memory sampling per pass and "how many it needs": keep?
- The stack dump file of a stuck check (`watcher-stuck-*.txt`): keep, or is the log line enough?
- Which session edited an installed skill (skillauthor): the skills move to `prw`; keep?
- `claudeupdate` and `clonetidy` (Claude Code update, tidy of clones): keep?
- The keep-going nudge for a lone Opus session: keep?
- The `label` (LaunchAgent name) setting: retired with the LaunchAgent?
- The Ticket chat has its own session in Rust instead of borrowing the ticket's: a settled change?
- The 20 Oct support bundle: its files (`review-count.json`, `refs.json`, `health.json`, `update.json`) are old-app
  state; nothing carries them over (history starts empty by rule 2). Right?

## The reader tables

### Part A: bin folders, activity to planusage

# Parity A: activity .. planusage (old Python vs Rust)
Format: folder | behaviour | in Rust: path / missing / unsure | evidence. Paths are under rust/ (features/<crate>/src, core/src).
Design note: Rust holds one owner per PR in a state table (pr/flow.rs `pick`), so the branch lock and its order are not separate files.

activity | Activity sheet of what PR Watch did (50 a page, kinds comment/approval/merge/closed/red-check) | in Rust: features/activity/src/sheet.rs | GET /api/activity, KINDS table
activity | Logs sheet: events and errors, today plus archived days in front, follow by offset | in Rust: features/activity/src/logs.rs, lines.rs | reads archive/*.log.gz, MultiGzDecoder
activity | Weekly numbers per kind of session and model (passes, new findings, missed findings, units, share) | missing | sessions page rows set "model": null, "units": null (sessions/src/page.rs:80); no "missed" anywhere
activity | Export of a review session as a Markdown file of the turns (prompts, answers, commands, results folded) | unsure | only a screen dump exists: serve/src/terminal.rs `export` writes exports/<id>.md with the terminal text, not the Claude log turns
apppush | Fold staged fixes into the PR's one commit, push with a lease on the head read | in Rust: features/push/src/push.rs | `commit --amend`, `--force-with-lease=ref:read`
apppush | Lost lease pushes nothing, PR goes back to In review, replies dropped | in Rust: push/src/push.rs `end`, pr/src/flow.rs | Outcome::LeaseLost -> InReview
apppush | Post the replies the session drafted, each in its thread, after the push | in Rust: features/push/src/post.rs | addPullRequestReviewThreadReply
apppush | Post the session's note as one PR comment (`--note <file>`) | missing | prw/src/pushwords.rs and push/src have no note flag or comment post
apppush | Push only after the private review read the staged change and every finding is settled | missing | pr/flow.rs: staged_fixes goes straight to Pushing unless Auto-push is off
apppush | Your own branch moved forward after the push when it sits clean (`localbranch.follow`) | missing | no code touches the user's checkout (grep ff-only: only the updater)
apppush | After a rebase, staged work checked against the new head: same change keeps the read, other change is read again | missing | no equivalent; a rebase just sets reviewed_now=false (pr/flow.rs `after`)
apppush | Refused push for a newer head on GitHub shows "not pushed: pushed meanwhile" on the card | different: the push is refused, nothing is pushed and the PR goes back to In review (act_push_lease.rs, run), but the card says nothing of it | item rust-parity-write-guards
automerge | Merge with `gh pr merge --<method> --match-head-commit <head>`, never --admin, never auto-merge | in Rust: features/merge/src/merge.rs | args built there
automerge | Method setting squash/merge/rebase | in Rust: core/src/settings.rs `merge_method`, settings/src/prswitches.rs | used in merge.rs
automerge | Global switch plus per-PR switch (off by default in old, on unless off in Rust) | in Rust: pr/src/engine.rs:165 `hold_merge` | auto_merge && per-PR switch
automerge | Only a PR whose base is the repo's main is merged | different: run 2026-11-03, a PR into `release/1.0`, approved and green, got `gh pr merge`; Rust never reads the repo's default branch | act_merge_guards.rs (ignored), item rust-parity-merge-guards
automerge | Only a person's approval of the CURRENT commit counts (or an earlier head only rebased, via range-diff); card says "waits for an approval of the new commit" | missing | check/src/read.rs `verdicts` counts any last APPROVED review, ignores its commit; no range-diff compare
automerge | Branch behind main waits ("waits: behind main"), Stale-main check read, compare with main | in Rust: cards/src/mergeline.rs, pr/flow.rs | behind_main from mergeStateStatus BEHIND
automerge | One merge per repo per check (others wait for the next compare) | different: run 2026-11-03, two ready PRs of one repo, both got `gh pr merge` in one check | act_merge_guards.rs (ignored), item rust-parity-merge-guards
automerge | Refusal kept with GitHub's answer, shown in amber, tried again once, new head starts again | partial: merge.rs keeps the answer, PR goes to Merge refused (card "not merged: <why>"); no automatic second try | merge.rs `REFUSED`, mergeline.rs
automerge | Network/login failure counts no try, retried next check | in Rust: merge/src/merge.rs | `gh::unanswered` returns Err, state stays Merging
automerge | actions.log line "merged #73 · squash" and one notification | in Rust: merge.rs log; loop/src/events.rs kind "merge" | notification only when the PR is yours or you are in it
automerge | Card line: ready / waits for checks / not merged: base / refusal / merged / held: waits for <person> | in Rust: cards/src/mergeline.rs | kinds ready, waits, held, refused, merged
automerge | "GitHub blocks the merge: <checks never ran / rule PR Watch cannot read>" line | missing | no BLOCKED handling anywhere
automerge | Merge only inside the working hours | different: run 2026-11-03 at 22:00 with hours 08:00-19:00, the PR was merged | act_merge_guards.rs (ignored), item rust-parity-merge-guards
automerge | Wait mark (who/what/link, story-wide) holds the merge; "merge after another PR" | in Rust: features/merge/src/waits.rs | `prw wait`, `--after`, /api/waits/*
branchhold | One job holds a PR's branch, order conflict > rebase > fixes > check > push | in Rust (changed design): pr/src/flow.rs PRIORITY + `takes` | state table; no lock file, carry.rs says branchhold.json is not carried
branchhold | A hold lapses after 60 min; an earlier job that asked in 10 min goes first | in Rust (changed design): state table, a running job is never interrupted | pr/flow.rs doc
branchhold | Card says "waits: the fixes job holds the branch" | unsure | rebase/src/rebase.rs says "built on X, which is Y first" for stacked PRs only
cards | Opener and display name of each PR kept for Recent | unsure | cards show `authorName` = login (cards/status.rs:41); no authors store, no Recent list found
cards | Commit count per own PR and the hint "2 commits: fold them into one" | missing | no `commits` field in the card json (check/query.rs reads no totalCount)
cards | Jira key from branch, title or description | partial: branch then title only | check/src/ticket.rs (no description)
cards | Own PR's required checks and their state on the card (failing rows, pending count) | in Rust: cards/src/status.rs `failing`, `ci` | rows with url, time, run
cards | Cards sorted by last activity, newest first | in Rust: cards/src/status.rs:171 | sort_by_key(-since)
chat | One chat part with a spec per use (New ticket chat, Ticket chat), thread, own session | in Rust: features/chat/src/{spec,store,session}.rs | two SPECS
chat | Routes: open, send, stop, close, undo, seen | in Rust: serve/src/chatroutes.rs | all seven routes
chat | Idle end after 30 min, thread kept, next session starts with thread so far | in Rust: chat/src/session.rs IDLE_WHY | 30 minutes
chat | Session words say/ask/changed/working plus spec kinds, --file, --old/--new/--undo, --source | in Rust: chat/src/words.rs, prw/src/chatwords.rs | flags parsed
chat | Secrets cut from what you paste and from attached text files, with a status line "Cut from ..." | partial: chat/src/clean.rs cuts lines and private keys and says so | wording not compared
chat | Usage limit holds a chat start and the thread says which limit and until when | missing | sessions/src/usage.rs:`if kind == Kind::Chat return None` (chat never waits)
chat | Ticket chat borrows the ticket's own session; "No session runs for this ticket." | missing (changed) | spec.rs "borrowed": false; chat/src/mirror.rs mirrors instead; Ticket chat has its own session
chat | Attachments kept per message, session reads them by path | unsure | no attach folder code found; only `file` field of a say message
chatreads | `code <repo> <pattern>` / `code <repo> show <path>` at origin main, fetched first | in Rust: features/reads/src/github.rs `code`, `show` | origin/main grep, clone_fetch
chatreads | `board [open|words]` | in Rust: features/reads/src/jira.rs | JQL open / text search
chatreads | `prs [all|repo]` | in Rust: reads/src/github.rs `prs` |
chatreads | `pr-checks <repo> <n>` as a separate word | in Rust (merged into `read pr`): reads/src/github.rs:120 | failing checks listed in `pr`
chatreads | `refs ...` words | in Rust: prw/src/settingswords.rs `read refs` | main.rs:137
chatreads | Path/pattern checks, exit 2 for bad words | in Rust: reads/src/github.rs header | "checked as a name, a number or a path"
checksession | Rerun each red required check once per head (`gh run rerun --failed`) | in Rust: features/merge/src/checks.rs `rerun` | RERUN note per head
checksession | Still red: a check session in the PR's worktree with the pr-check skill | in Rust: merge/src/checks.rs `sessions`, `brief` | Kind::Check
checksession | `check-staged` keeps the fix and pushes it like fixes-staged | in Rust: push/src/fixes.rs STAGERS, prw/src/main.rs:121 |
checksession | `check-staged --note <file>` | missing | no note flag (see apppush)
checksession | `check-call <why>` gives the check to you | in Rust: merge/src/checks.rs `call` | note "call", state Your call
checksession | Card button Re-run on a failing check | in Rust: merge/src/checks.rs `press` | /api/action check-rerun
checksession | Main's own red checks blame no PR | in Rust: merge/src/checks.rs `main` | MAIN_RED note
checksession | Check pass switch (investigate_checks) turns this on and off | missing | switch exists in pages/table.rs:235 but nothing reads `investigate_checks`
checksession | Session closed a minute after it ends; record of state starting/waits/started/staged/call | unsure | sessions/end.rs reaps; no one-minute rule seen
conflictsession | Solve on a conflict row / "Solve conflicts by itself" starts the conflict flow | in Rust: rebase/src/conflict.rs `press`, `start` | SOLVE_SWITCH
conflictsession | Rebase in own worktree with rerere; clean replay is pushed with no session | in Rust: conflict.rs `start` | "git replayed the resolution"
conflictsession | Session on the stopped rebase, `conflicts-solved` continues rebase and pushes with lease | in Rust: conflict.rs `solved` |
conflictsession | `conflicts-call <why>` aborts the rebase, PR is your call | in Rust: conflict.rs `call` | rebase --abort
conflictsession | Push refused (branch moved) is a call, never an overwrite | in Rust: conflict.rs:141 | "not pushed: someone pushed ... meanwhile"
conflictsession | Worktree goes when the session ends | in Rust: core/src/checkouts.rs | worktree removed once PR ended and no session runs
devsession | Auto-fix starts its own session only after 10 minutes with nobody on the PR | in Rust: features/fix/src/autofix.rs | WAIT = 600 s
devsession | Own session never fixes over work of yours (unpushed commits, uncommitted changes, rebase under way in your checkout) and says so as a call | missing | no look at the user's checkout (grep local_problem: none)
devsession | Branch checked out in another worktree is stepped off | in Rust (changed design): core/src/checkouts.rs | worktrees are detached
devsession | Line each session keeps about itself (`pr-watch-ctl now`: doing / waits / on) and its Stop hook | partial: sessions/src/page.rs:169 shows `doing` from tool calls; waits and on are empty; no `now` word | prw/src/main.rs
devsession | Session no record knows, closed ticket, merged/closed PR, idle over an hour: ended by itself | partial: sessions list shows it red with a manual End it | sessions/page.rs `of_rogue`, health/local.rs `sessions`
devsession | Your own Claude sessions listed from Claude Code's session list (repo, branch, last request) | unsure | only the hook in sessions/src/yours.rs (waiting PRs text) and records of sessions opened by PR Watch; no read of ~/.claude/sessions
devsession | Message to the ticket's session for a teammate's comment, a comment after merge, a handed change | in Rust: features/fix/src/message.rs, tell.rs | "A teammate commented after the merge"
errors | One record per distinct failure, count, key without numbers, secrets blanked | in Rust: features/errors/src/records.rs, text.rs |
errors | Announce first time, "still failing" every N min (errors.still_failing_minutes), "works again" after 10 min fixed | in Rust: errors/src/rules.rs | constants match
errors | Errors panel routes: list, acknowledge, page-error | in Rust: serve/src/reports.rs |
errors | Commands errors, errors-ack, report | in Rust: prw/src/main.rs:75-78 |
errors | gh logged out / GitHub down on many repos is one notification | unsure | no grouping by failure kind found
failingchecks | Short pass that investigates each failing required check of any PR and suggests a fix | missing | only your own PR gets a check session; no pass for teammates' PRs
failingchecks | "Failing checks at <sha>" fold per check in the triage note, or own comment | missing | triage_note (reviews/endpass.rs) has no such section
failingchecks | Your red check whose verdict says only re-run is shown as a dodge | missing | no `dodges`
failingchecks | Per-PR record of failing checks, queued, reruns | in Rust (different): Picture.checks, rerun note | pr/src/picture.rs, merge/checks.rs
fixpush | Auto-push global switch (auto_push.on) and per-PR switch; off keeps fixes staged for you | in Rust: settings/src/prswitches.rs, pr/engine.rs `hold_push` | state Staged
fixpush | Card Push step "pushed 4a1b2c3 · fixed 3" with the list of fixes | in Rust: push/src/push.rs `record`, cards/src/status.rs `fix_push` | note "pushed"
fixpush | Session told to resolve fixed threads, never resolves one itself | unsure | no "resolve" text in fix/message.rs; PR Watch resolves none
fixpush | Fix that is no commit (files outside the repo): findings done, session told to apply it itself | missing | fixes-staged refuses "nothing is staged"
fixpush | Network failure of a session's GitHub step: `net-failed`, told again after the pause | in Rust: fix/src/report.rs `net_failed` | prw fixwords
guard | Refuse merge (gh pr merge/review, merge via MCP) | in Rust: guard/src/ghcall.rs, tools.rs `server` |
guard | Never push (whitelist: no git push at all); push goes through `prw fixes-staged` | in Rust: guard/src/gitcall.rs `push_line` | stricter than old
guard | gh api with write verbs/mutations refused | in Rust: guard/src/ghcall.rs | SENDS list
guard | Writes only in its own folders, temp, memory folder of the project | partial: guard/src/limits.rs, tools.rs | no memory-folder rule found
guard | Jira writes refused; ticket session may comment/transition on its keys | in Rust: guard/src/tools.rs JIRA_WRITES, limits.rs jira_keys, prwcall.rs |
guard | `prw` words limited per kind of session | in Rust: guard/src/prwcall.rs, kinds.rs |
guard | Bash read like Bash (quotes, heredocs, $(), bash -c, xargs, launchctl) | in Rust (changed): guard/src/shell.rs refuses any pipe, redirect, $ or ; | one plain command per call, program by name
guard | Build/test commands allowed, deploy/publish never; heavy builds wait for the Mac | in Rust: guard/src/builds.rs, core/src/macwait.rs, `prw mac-waits` |
guard | Search/git read lists with option bans | in Rust: guard/src/reads.rs, gitcall.rs DENIED |
handed | `change <what>` handed to the fix session, ids h1, h2, told as message | in Rust: features/fix/src/hand.rs | prw/src/fixwords.rs:72
handed | `--finding <id>` (the change is that finding's fix) and `--why <link>` | missing | change takes only <what>
handed | Card shows a change under its finding; "replaced by h3" / "done in <sha>" when a newer move or the head settles it | missing | no such words in fix/ or pr/
handed | `change-done <id> <what>` checks the staged place, goes to review as "fixed locally" | in Rust: hand.rs `done` | review read of it not enforced
handed | An open change holds the push and the merge | in Rust: pr/src/picture.rs `handed`, flow.rs Fixing | handed>0
handed | Review never answers a handed change | unsure | not checked in Rust
health | GitHub and Claude reachable probe, shown as header state | partial: GitHub only: loop/src/net.rs, health/src/github.rs | no Claude probe
health | Claude Code login check (`claude auth status`, kept 10 min) before a background start; Setup line | missing | no "auth status" call in Rust
health | Which Claude Code sessions run on this Mac; kept "started" record live or dead | in Rust: sessions/src/end.rs `reap`, health/src/local.rs | host answers or not
health | Failing step lines in actions.log at most every 30 min | unsure | loop/steps.rs keeps the step summary; no 30 min rate found
logs | Daily move to archive/<name>-DAY.log.gz, keep N days (1-90), at the first check | in Rust: core/src/log.rs `rotate`, daily.rs, prw logs rotate |
logs | Line written while moving lands in the new file | in Rust: core/src/log.rs | append reopens each line
logs | errors.log not moved | not needed: errors live in pr-watch.db | errors/src/records.rs
logs | Read old days (`zless`), Logs sheet joins archive | in Rust: activity/src/lines.rs |
mainred | Main's CI read for each repo; dot before each repo on the Repos list | missing | only used when one of your PRs is red: merge/src/checks.rs `main`; no dot data in cards/status.rs:166
mainred | Notification "main went red" with the check and time, click opens the check | missing | no such text in Rust
mainred | Notification "main is green again, red for 38 min", replaces the red one | missing | none
mainred | Red main blames no PR (no rerun, no check session) | in Rust: merge/src/checks.rs, pr/flow.rs `main_red` |
merged | Merged PRs stay for N (Settings "Merged PRs stay for", default 1 day, 0 none) | missing | setting exists (settings/fields.rs:161) but cards/src/merged.rs uses a fixed DAY; nothing reads merged_keep
merged | Others' list in All and yours in My PRs, newest first | in Rust: cards/src/merged.rs | partition by `mine`
merged | × takes one off the page | in Rust: merge/src/branch.rs `remove_one`, serve/src/mergepress.rs | /api/merged/remove
merged | Delete branch (after the page asks), only if not used by an open PR/fork | in Rust: merge/src/branch.rs | /api/merged/branch
merged | Clear all and Delete merged branches... with one dialog of what is deleted and kept | partial: routes exist; card json gives branchState "" / "deleted" only, usedBy [] | cards/merged.rs:14 so the dialog cannot show "used" or "fork"
merged | Merged PR never starts a pass | in Rust: reviews/act.rs `reviewable` |
myprs | Red line "behind main, lacks N commits"; "checks never ran" list for a blocked PR | partial: behind/conflict flag only, no commit count, no missing-checks line | cards/status.rs:40
myprs | Seven-point ready check with who must act | partial: points 1, 2, 6, 7 only | cards/src/ready.rs (no criteria, no wait/base, no open-question point)
myprs | Ticket criterion by criterion in the private review, severity per finding | unsure | skills-prw/pr-review is the prompt; `ac` field kept (cards/status.rs:78); criteria table not seen
myprs | Short pass on an edit of only title or description | missing | reviews run per head only (reviews/act.rs `queue_if_needed`)
myprs | Review out of date when the ticket or its story changed in Jira ("ABC-123 edited") and a recheck queues | in Rust: reviews/src/ticketprint.rs | print at self-start, compare each check, "ABC-123 edited" as changedSince; test reviews_out_of_date.rs
myprs | Review out of date when a reference-repo file it read changed ("architecture changed") | missing | none
myprs | Review carried through PR Watch's own rebase to the new head | missing | a rebase sets reviewed_now=false, a new full pass follows
myprs | New finding ids number on from the highest, finding title at most 8 words | unsure | ids `<key>-f<count>` (reviews/findings.rs:98); no 8-word cut found
myprs | Auto-fix global switch and per-PR switch | in Rust: fix/src/autofix.rs |
netpause | Pause while GitHub is unreachable, one line "Paused ... since 12:36", no errors, no notifications | in Rust: loop/src/net.rs, round.rs, chip.rs | chip "Can't reach GitHub · VPN?"
netpause | Pause also when Claude's servers do not answer | missing | no Claude probe
netpause | Pause shown only once a minute old; shorter drops leave no trace in cards/health | unsure | not found
netpause | A review session's time limit counts only awake, unpaused time | missing | no counted_from equivalent
netpause | Records the drop left are closed when the network is back | unsure | not found
newticket | Chat drafts a ticket, `ticket-draft set/body/edit/needs/show`, Undo | in Rust: features/newticket/src/{draft,words,api}.rs | fields incl. link/unlink, looks-like
newticket | Create reads the create screen, copies from the `like` ticket, sends links | in Rust: newticket/src/{create,plan}.rs |
newticket | Same-ticket warning with "Create anyway" (409) | in Rust: create.rs:199 |
newticket | Edit of an existing ticket re-reads it first | in Rust: create.rs `update` | doc line 4
newticket | `ticket-needed` / `ticket-needed-done`, asks list, open (draft/chat), dismiss, told when created | in Rust: tickets/src/asks.rs, newticket/src/api.rs:194,265 |
newticket | One press at a time (lock) | unsure | not seen
newticket | Created keys kept so the ticket flow never plans them | unsure | no created.json equivalent found
oldstate | Old state folders named in the Errors panel (still used by <programs> / nothing uses it, `rm -rf` hint) | missing | no lsof/ps code; switch/src/old_files deletes the old app's files instead (a different job)
phone | Second listener on the local network address, private clients only, token needed | in Rust: serve/src/phone.rs |
phone | Stops on another network, starts again when back | in Rust: phone.rs `reconcile` | status other-network
phone | Settings shows address and QR code | in Rust: phone.rs `answer` |
phone | Switch change written to settings.log for Activity | unsure | no log call in phone.rs `switch`
phone | One-time removal of the old release's VPN rule | not needed: no such release before Rust
planusage | Usage tab: plan numbers, PR Watch's share in %, rows per kind, lines when read is off | in Rust: features/usage/src/answer.rs, share.rs, words.rs | GET /api/usage
planusage | Week and day chart with budget line, pace, run-out | in Rust: usage/src/chart.rs, zigzag.rs, series.rs |
planusage | Limits: week, window, stop_week, stop_window, resume, gap hold passes | in Rust: usage/src/hold.rs, limits.rs, sessions/src/usage.rs | chat exempt
planusage | Open in my session on a held pass | in Rust: serve/src/usagepress.rs | /api/usage/mine

### Part B: bin folders, rebase to waits

# Parity B (slice: rebase refs reviewask reviews selfcheck sessions settings settle shortpasses skills statefolder stuckwatch teamcomments terminal thread ticketchat updates waits)
Paths below are under rust/rust/ (features/<crate>/src). Method: read old README + Rust code/tests; no binary run.
Legend: in Rust = found by reading code; missing = grep found nothing; unsure = partial or could not tell.

## rebase
rebase | Auto-rebase switch (off by default, one global switch + per-card) | in Rust: features/rebase/src/act.rs, rebase.rs (settings::auto_rebase, card switch) | switch_help.json, act.rs `on()`
rebase | Behind-main PR rebased in a worktree and pushed with lease on the head read | in Rust: features/rebase/src/rebase.rs, push/src/lease.rs | tests pr_rebase.rs
rebase | Lost lease: nothing pushed, says so | in Rust: rebase.rs `ended` (lease_lost) | rebase.rs
rebase | Rebase now button, asks first (branch, head, main, how far behind, approvals a push may drop, PRs that follow) | in Rust: features/rebase/src/now.rs | now.rs `facts`, test behind_main_waits_for_its_switch_and_rebase_now_asks_first
rebase | Rebase now: refusal reasons (not yours, fixes staged first, not behind) | in Rust: now.rs `refusal` | now.rs
rebase | "Rebase all behind" button (one press for every behind PR) | unsure: now.rs takes a list of PRs (max 20) but no "all behind" selection in the crate; the page JS may build the list | now.rs MOST
rebase | PRs of yours built on a rebased one move after it (git rebase --onto) | in Rust: rebase.rs (`since`, FROM note), attempt.rs; waits while base is behind/conflict/pushing | test a_stacked_pr_is_rebased_after_its_base
rebase | Base PR merged: set the PR's base to main first, then move it onto main | in Rust: rebase/src/retarget.rs, github.rs | test act_base_change.rs
rebase | Rebase waits for staged fixes and a push of fix session first | in Rust: now.rs refusal + rebase.rs HOLDING | test a_rebase_waits_for_staged_fixes_and_follows_their_push
rebase | PR whose fix session holds an unpushed move is left alone | in Rust: via state table (rebase only in Behind main, after owner before is done) | lib.rs doc
rebase | Conflicting rebase: git rerere replays known resolution, else stops for the conflict session | in Rust: rebase/src/conflict.rs, attempt.rs | test a_conflict_starts_the_conflict_session...
rebase | Solve conflicts switch + Solve button on the card (press) | in Rust: conflict.rs `press`, act.rs SOLVE_SWITCH | conflict.rs
rebase | Conflict session finishes: staged files -> rebase continued and pushed with lease; or "your call" | in Rust: conflict.rs `solved`, `call` (prw conflicts-solved / conflicts-call) | conflict.rs
rebase | Trial merge of each open PR into main each check (behind / conflict facts from git, no Claude) | in Rust: features/rebase/src/trial.rs | trial.rs
rebase | One short comment on the PR after a rebase push (what changed, plain words) | partial: heads and the merged PR, not yet whether the patches changed (part 3) | rebase/src/note.rs, github.rs
rebase | A rebase that changed no patch keeps the private review (range-diff) | missing | only guard/gitcall.rs mentions range-diff; no same-patches check in rebase
rebase | Your own checkout's branch follows the rebased head when it sits clean at the old one | missing | no local-folder handling in rebase crate
rebase | Never push where gh is logged in as someone else | different: run 2026-11-03, `gh api user` answering another login, the rebase was still force-pushed and a merge still sent; Rust checks the login at Save and in health only | act_rebase_guards.rs, act_merge_guards.rs (ignored), items rust-parity-rebase-guards, rust-parity-merge-guards
rebase | Rebase result kept per PR and shown on the card ("rebased", last five pushes) | unsure: result is the PR state + actions.log line; no per-PR result list | rebase.rs log::action
rebase | Ticket's session told in one line after a rebase/skip (rebase.done) | unsure: not found in rebase; fix/src/tell.rs tells about work only | tell.rs
rebase | Conflict check record + one comment on a PR in conflict (others' PRs), suggestion per file, gone with the conflict | missing | see shortpasses
rebase | Only one rebase run at a time on this Mac (lock) | unsure: single check loop runs rebases in turn; no lock file | act.rs sequential
rebase | Rebase skipped for a PR with someone else's commits | different: run 2026-11-03, the PR's commits listing a second author, the branch was rebased and force-pushed; Rust never lists the PR's commits | act_rebase_guards.rs (ignored), item rust-parity-rebase-guards

## refs
refs | List of reference repos in Settings with last fetch and Fetch now | in Rust: settings/src/refs.rs, serve/src/settingspress.rs (/api/refs, /api/refs/fetch), pages/src/refsbox.rs | test settings_screens.rs
refs | Read at origin/<default branch> at the commit the fetch recorded, never the folder's files | in Rust: settings/src/refsread.rs `commit_read` | refsread.rs
refs | Fetch moves only origin/<default branch> (no HEAD, no work tree, no tags) | in Rust: settings/src/refs.rs FETCH flags | refs.rs
refs | Command line sync/status/ls/show/grep/diff/permalink | in Rust: refsread.rs via `prw read refs ...` (old `refs.py` path replaced) | main.rs line 137
refs | Warning when repo never fetched, last sync failed, or over an hour old | in Rust: refsread.rs OLD=3600 | refsread.rs
refs | refs.json record per folder | in Rust: refs.rs STATE | refs.rs
refs | Failed fetch goes to the Errors panel and recovery is told | unsure: refsync.rs records the error; no errors-crate call found | grep refs in errors/health: none
refs | Files a review session read are kept per session and reused by the private review (changed since) | missing | no refs-reads / reads_of anywhere
refs | One sync at a time (lock) | unsure | no lock seen in refsync.rs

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
reviewask | Network failure -> Errors panel (Ask for reviewers) / step error (Ask again) | unsure: only a log line | ask.rs log::action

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
reviews | Sessions sheet: every session started, live or ended, paged | in Rust: sessions/src/page.rs, view.rs (db, not sessions.log) | page.rs PER_PAGE
reviews | Rogue sessions counted, red row, End it | in Rust: sessions/src/page.rs `of_rogue`, serve/src/sessions.rs; health lists them | page.rs, health/local.rs
reviews | Rogue warning at each check in Errors panel | unsure: only in health problems | health/local.rs
reviews | Session's tool calls judged: every command needs a "why"; hook refuses without | in Rust: features/guard (whole crate), sessions/did.rs | guard/src/lib.rs doc
reviews | Hook rewrites by the person's own tools (rtk prefix) also allowed/denied | missing | no rtk handling in guard
reviews | Opus session that runs alone keeps going (standing paragraph, nudge twice) | missing | no keepgoing equivalent
reviews | Peak memory per running pass, queue average, "how many it needs" | missing | no memory sampling found
reviews | Pass folder: your repo's or prw clone + worktree per pass; .claude kept out of git | in Rust: core/src/checkouts.rs (worktrees) | checkouts.rs
reviews | Claude Code folder trust for prw's folders | in Rust: sessions/src/launch.rs, core/src/session/env.rs | launch.rs
reviews | Window ended: when it closes, card says why; reopened session | in Rust: sessions/src/end.rs, serve/src/terminal.rs (resume) | end.rs
reviews | Queued PR retaken after what held it has gone (Auto review) | unsure: holds + queue recompute each check; no "again" list | act.rs `discover`
reviews | Turning a switch off takes its PRs off the queue | in Rust: reviews/src/act.rs (drops PRs that no longer need a pass) | act.rs doc
reviews | A pass never starts for a head already reviewed with nothing new since | unsure: head-based in claim.rs; "news since the mark" (others since, silent approvals) not found | claim.rs
reviews | A review answering your session (thread review), messages to session by one door | in Rust: fix/src/tell.rs, sessions/src/event.rs | tell.rs
reviews | Story footer (the story's PRs shown under every message to a session) | unsure | grep story footer: none
reviews | Review timer window | unsure | no TIMER in reviews/sessions
reviews | tmux/claude/skill missing -> Errors panel | unsure: host is prw's own; no check in health for claude | health

## selfcheck
selfcheck | "Am I healthy?": green or one line per problem | in Rust: health/src/lib.rs, `prw health`, GET /api/health (serve/src/reports.rs) | lib.rs
selfcheck | Problems: gh login, state folder size, config, failed steps of last check, rogue sessions, open errors | in Rust: health/src/github.rs, local.rs | local.rs
selfcheck | Each line has its time, owner and rule | unsure: Rust Problem has id + text only | health/lib.rs Problem
selfcheck | Open errors only if first seen over an hour ago and seen in last 30 min | unsure: Rust lists every open error/critical at once | local.rs `errors`
selfcheck | Session waiting on PR Watch over 30 minutes | missing | no rule in health
selfcheck | Flow rules: late moves, missed moves, tables vs facts (state-machine.log) | missing | no flow rules in health; engine keeps no move log
selfcheck | No problems while paused for network | unsure | not seen in health
selfcheck | Exit code 0 green / 1 not | unsure: not read | errorwords.rs

## sessions
sessions | Names <job>-<ticket>-<repo>-<pr>, jobs plan/build/review/fix/conflict/check | in Rust: sessions/src/options.rs `name`, guard Kind specs | options.rs
sessions | Second session of same job gets -2, -3; a name is never reused | in Rust: sessions/src/record.rs `claim` (round suffix from db rows) | record.rs 126-137
sessions | tmux-unsafe characters replaced | unsure: only spaces replaced; "." ":" not | options.rs
sessions | Message for a PR goes to the session the table names, not by name | in Rust: record.rs `of_pr`, fix/src/tell.rs | record.rs
sessions | Old-named sessions keep their name until they end | in Rust: features/switch/src/old_files/names.rs, switch/ | switch crate
sessions | Windows that are not jobs (chat, your own "mine") | in Rust: sessions/src/mine.rs, chat/src/session.rs | mine.rs

## settings
settings | config.json with defaults; empty means default | in Rust: settings/src/defaults.rs, check.rs | defaults.rs
settings | Save checks every field as typed (same rules page and server) | in Rust: settings/src/fields.rs, check.rs, pattern.rs, apply.rs | fields.rs
settings | Save writes whole, keeps .bak, logs each change in settings.log | in Rust: settings/src/save.rs | save.rs
settings | Undo last save with preview | in Rust: settings/src/undo.rs | undo.rs
settings | Config that does not parse: app keeps running on last good (.bak) | unsure: file.rs reports "broken" + health line; no fallback to .bak seen | file.rs, health/local.rs
settings | Rules: four groups, resolved per repo and author, most specific wins | in Rust: reviews/src/level.rs, settings/src/rows.rs | level.rs
settings | Rules check while editing + effective grid (POST /api/rules/check) | in Rust: settings/src/rulecheck.rs, effective.rs | rulecheck.rs
settings | Working hours and their words | in Rust: settings/src/switches.rs `hours`, actions.rs | switches.rs
settings | Save, first run and the switch keep every key the form leaves out (groups, rules, reference_repos, each repo's switches, folder, host, short name) | in Rust: settings/src/keep.rs, apply.rs; the switch writes no config | tests settings_keep.rs, first_run.rs
settings | Switch table (names, step, key, words) + flipping by page, panel, command | in Rust: settings/src/switches.rs, serve/data/switch_help.json, prw `<switch>` words | switches.rs
settings | Older config shapes (boolean switches, enabled) moved | in Rust: settings/src/file.rs `moved` | file.rs
settings | Phone may not change risky keys | in Rust: settings/src/apply.rs RISKY | apply.rs
settings | Save only shown after a change; login/repo readable checks on Save | in Rust: settings/src/github.rs; pages JS shared | github.rs
settings | Team presets, permission rules for agents, reference repos list (new/extra) | in Rust: settings/src/presets*.rs, permissions.rs | presets.rs

## settle
settle | Review offers a best fix, your session takes it or counters; better fix wins | unsure: item states Debating/Agreed/YourCall with `pick` exist (pr/src/item.rs); no "best fix checked" step | item.rs
settle | Each round must bring something new; repeated position or 3 rounds goes to you | unsure: Debating has a time limit (30) not a round count | item.rs
settle | Agreed fix built, tested, staged by your session; review marks fixed after reading it | in Rust: item.rs Agreed -> FixedLocally -> Staged -> Pushed -> Done | item.rs
settle | Card shows each finding's state and what is left for you | in Rust: cards/src/status.rs, fix/src/thread.rs | thread.rs

## shortpasses
shortpasses | Conflict pass: short session on others' PR in conflict, one comment with per-file suggestion (switch suggest_conflicts) | missing | switch exists in settings only; no pass, no comment
shortpasses | Failing-check pass on others' PRs: reads logs, says what/why/fix; Failing checks section in triage note | missing | no code besides switch/rule
shortpasses | Short passes wait after full reviews, count toward daily limit | missing | reviews/start.rs has only Kind::Review for others' PRs
shortpasses | For YOUR PRs: failing required check re-run once, then check session | in Rust: merge/src/checks.rs (rerun, sessions) | merge/src/lib.rs doc
shortpasses | For YOUR PRs: conflict gets a solving session instead of a suggestion | in Rust: rebase/src/conflict.rs | differs on purpose

## skills
skills | Review skills installed as your own writable copy, linked in ~/.claude/skills | in Rust: install/src/skills.rs | skills.rs
skills | Update merges your edits with the release's (three-way), clash to Errors | in Rust: updates/src/apply.rs `merge_skills`, install/src/merge.rs | apply.rs 237-255
skills | Ticket board as an extra, ticket-workflow skill switch | in Rust: install/src/board.rs, extras.rs | extras.rs
skills | Channels of older versions closed at sync | in Rust: switch/src/old_files/names.rs removes "channels/" | names.rs
skills | Older install's skill links into a pr-watch copy replaced | in Rust: switch crate | switch/src
skills | Which Claude session made an edit to an installed skill | missing | no skillauthor logic

## statefolder
statefolder | One table of every path written, owner, lifetime | in Rust: core/src/paths.rs ENTRIES, `prw paths` | paths.rs
statefolder | Sandbox test fails and names a path the table lacks | unsure: ENTRIES used by prw paths and old_files; no such test seen | grep

## stuckwatch
stuckwatch | Check awake 10 minutes is stopped | in Rust: loop/src/watcher.rs LIMIT_SECS=600 (PRW_CHECK_LIMIT_SECS) | watcher.rs 120-130
stuckwatch | Says so in actions.log and reports an error (once) | in Rust: watcher.rs log::action + round::reported | watcher.rs
stuckwatch | Saves every thread's stack to watcher-stuck-<time>.txt | missing | file only cleaned by switch/old_files
stuckwatch | Ends the process and its child commands, restarts | unsure: tokio timeout drops the wait; spawn_blocking work may keep running | watcher.rs
stuckwatch | Not counted while paused (network) | unsure | not seen

## teamcomments
teamcomments | Teammate's open line comment shown as finding "From reviewers": from, path:line link, outdated, text | in Rust: check/src/read.rs open_thread, cards/src/team.rs | team.rs
teamcomments | Last 3 comments of a thread (older folded) | unsure: only the first comment of the thread is read | query.rs comments(first: 1)
teamcomments | Your reply last: "answered, waits for X", muted | in Rust: read.rs `answered` | read.rs
teamcomments | Resolved on GitHub: muted "resolved" | unsure: resolved threads are dropped from the card | read.rs line 37
teamcomments | Change request turns card amber "Changes requested by X" | in Rust: read.rs waits "changes requested", cards/src/mergeline.rs | mergeline.rs
teamcomments | Comments in the PR conversation and a review's own text shown as findings | in Rust: pr/src/conversation.rs, check/src/read.rs | teammates_comments.rs
teamcomments | Your reply in the conversation answers only the comment it names (link / quote / @login) | in Rust: pr/src/named.rs, push/src/post.rs | named.rs tests
teamcomments | Skipped: your own, bots, hidden, PR Watch's own posts, short LGTM reviews | in Rust: pr/src/conversation.rs | conversation.rs test
teamcomments | Auto-fix sends each new comment to the ticket's session | in Rust: fix/src/autofix.rs, tell.rs | fix/lib.rs doc
teamcomments | Word `comment <id> fixed / your call / not changed <why> --reply --folder --diff` | in Rust: fix/src/comments.rs (folder; --diff via place) | comments.rs
teamcomments | Under comment: "fixed, staged", "fixed, pushed <sha>", "your call", "not changed" | unsure: note "said" kept; card wording not checked | comments.rs
teamcomments | Draft reply with Post (once, in your name) | in Rust: fix/src/comments.rs `post`, push/src/post.rs | post.rs
teamcomments | Reply posted after the push; Auto-push posts it itself | in Rust: push/src/act.rs, post.rs `due` | post.rs
teamcomments | Re-read the thread right before posting; nothing goes if a newer reply/comment exists | in Rust: push/src/reread.rs | teammates_post.rs
teamcomments | Post every reply switch ("not changed" replies go up too) | different: the key is read by no code (grep 2026-11-03: only settings/defaults.rs and pages/table.rs) | item rust-every-setting-is-read lists it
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
thread | Word on a failing check (`reply ... check:<name>`) kept for the card | unsure: check words are check-staged / check-call | main.rs 145
thread | Tell about a rebase of the PR or its skip | unsure | see rebase

## ticketchat
ticketchat | Chat button on ticket card; chat is the generic chat part with a spec | in Rust: chat/src/spec.rs TICKET | spec.rs
ticketchat | Chat borrows the ticket's own session, starts nothing, ends nothing | unsure: Rust Ticket chat has its own session (started on open, ends after 30 idle min), `"borrowed": false` | chat/src/session.rs line 2
ticketchat | While the session has a question open, typing answers it (same mark as My tickets) | unsure: ask.rs has "answer while its ask is open" for chat's own session | chat/src/ask.rs
ticketchat | Session's ask, step planned, step pr, ticket-needed show as question, plan card (Build it), PR card, Open a ticket / Chat about it / Not needed; unask and build start as lines | in Rust: chat/src/mirror.rs | mirror.rs doc

## updates
updates | Check for updates, Update button, one safe path (app zip swapped, or checkout fast-forward to tag) | in Rust: updates/src/apply.rs, appswap.rs | apply.rs
updates | SHA-256 and signature checked; swap only between two watcher checks | in Rust: appswap.rs | appswap.rs
updates | Automatic update, once per release, notification, retry 30 min later | in Rust: updates/src/auto.rs | auto.rs
updates | Waits only if a running job uses what changes; ask/wait/finish/stop | in Rust: updates/src/hold.rs | hold.rs
updates | Beta updates | in Rust: updates/src/releases.rs, look.rs | look.rs
updates | Look at start and every 6 hours; quick look with ETag | unsure: time.rs rules present; ETag quick look not found | grep etag: none
updates | "Updating to vX" mark while installing | in Rust: updates/src/saved.rs `installing` | saved.rs
updates | What's new opens once after update with every release since last shown | in Rust: updates/src/whatsnew.rs, GET /api/whatsnew | whatsnew.rs
updates | One line per update in actions.log | in Rust: updates (doc) | lib.rs doc
updates | Update lock; stale lock taken over | in Rust: updates/src/lock.rs | lock.rs
updates | A checkout's edited skill files kept in skill-edits/<time> before replacement | unsure: replaced by three-way merge (your edits kept in place) instead | apply.rs merge_skills
updates | prw binary built/prebuilt for a checkout | unsure: binary is the app itself | apply.rs
updates | Release cut (CHANGELOG Unreleased -> release), reapply | unsure: notes.rs cuts sections; release tooling is dev side | notes.rs

## waits
waits | Mark "Waits for <who>: <what>" with link on a PR and the PRs on it, or whole story | in Rust: merge/src/waits.rs, pr/src/waits.rs | waits.rs
waits | `wait` / `unwait` words and card form + Clear | in Rust: merge/src/waits.rs, serve/src/mergepress.rs (/api/waits/set, /clear) | mergepress.rs
waits | Merge holds "held: waits for X"; "held: your go" for a mark on you | in Rust: pr/src/waits.rs `words` | waits.rs
waits | Mark reaches PRs stacked on it (base chain) | in Rust: pr/src/waits.rs `marked` DEPTH 8 | waits.rs
waits | "Your" detection (login, GitHub name, first word) | unsure: only the literal word "you" | waits.rs words()
waits | Mark goes when no open PR of the story / its PR is no longer open | unsure: no cleanup code found | grep waits:: callers
waits | Merges after another PR of its ticket: "waits for web #45 to merge", cleared when merged | in Rust: pr/src/waits.rs `held` AFTER | waits.rs
waits | "#45 closed unmerged" yours to clear | in Rust: waits.rs | waits.rs
waits | Plan's "Merges first" sets the after-mark automatically | unsure: `prw wait --after` exists; the plan session setting it not seen | tickets grep
waits | Each change one line in actions.log | in Rust: merge/src/waits.rs | waits.rs
waits | Command refuses while the subtask's story is not known yet | unsure | -

### Part C: tickets and the loose files of bin/

# Parity C: bin/tickets + loose bin/*.py, *.sh  vs  rust/features/*, rust/core, rust/prw
Format: file-or-folder | behaviour | in Rust: path / missing / unsure | evidence
Paths are under rust/ (features/tickets/src = T). Read by docstring plus grep of Rust; no Rust run.

## Part 1: bin/tickets
tickets/read,search,fields,ticketread | Jira read at each check (all your tickets, done or not, rank, pages, sprint and points fields) | in Rust: T/read.rs, T/lib.rs check() | JQL paging, field lookup, kept in db
tickets/read | Read again when the tab opens with a read older than one check | in Rust: T/lib.rs opened() | rule is 60 s, not "one check"
tickets/read | Failed Jira read goes to the Errors panel and clears when a later read works | in Rust: T/lib.rs failed_read | report/recovered
tickets/view | Tab text: no-login line "Connect Jira to see your tickets.", "Jira refused your login", "Jira did not answer HH:MM" | in Rust: T/view.rs | strings found
tickets/view | Groups: active sprints, Started outside sprint, future/past sprints, Backlog, Done folds, story with subtasks under it, grey rows of others | in Rust: T/view.rs | header comment, place()
tickets/own,card,situation,delivery | Row/card lines of the session's state, owner line "You:" / "Nothing for you now:" | in Rust: T/stage.rs, T/card.rs, T/step.rs | different wording and state set, same idea
tickets/start,starts,storystart | Start on a To Do ticket: pick repo, own checkout, plan session, Resume on stopped | in Rust: T/work.rs start/resume | POST /api/tickets/start, /resume
tickets/pick,repoclues,clonefiles | Repo pick by clues: title tag, components, Deployable line, parent's merged PRs | in Rust: T/pick.rs | own text + parent PRs
tickets/pick,repoclues,clonefiles | Repo pick by more clues: most PRs/branches of parent and siblings, a file name in the title found in the clone, repo search for names the ticket uses, Jira-linked tickets | missing | pick.rs header: "Nothing else is guessed"; plan session names the repo
tickets/start,who,branches | Start refuses when someone is on the ticket (teammate PR, branch on origin, your PR/session/WORK.md) and the row says who | missing | no branch read, no who-check; only "assignee is not you" greys the row (view.rs)
tickets/branches | Branches on origin that name your tickets read after each Jira read | missing | no such read in T
tickets/triage | Unassigned subtasks of an untouched story you own are assigned to you after each read (a Jira write) | missing | no assignee write in T or jira crate (only create.rs for new tickets)
tickets/sprintmove | Start on a future-sprint ticket moves it into the board's active sprint (Agile API) | missing | grep: no sprint write anywhere
tickets/stop | Stop on the card ends session, keeps branch/worktree/plan; row says you stopped it | in Rust: T/work.rs stop | POST /api/tickets/stop
tickets/start | Build it (button) tells the plan session to go on as the build | in Rust: T/lib.rs build_it, T/work.rs | POST /api/tickets/build
tickets/door,click | Click carries the page's version, stale click refused with one line | in Rust: T/click.rs | STALE
tickets/answer,drafts | Answer a session's question on the card with Send; drafts named in the question shown with Copy | in Rust: T/answer.rs, T/draft.rs, T/drafts.rs | long answer into a file: unsure
tickets/dialog,dialogpick | Claude's own question dialog shown on the card, a click presses the keys in its window | in Rust: T/dialog.rs | POST /api/tickets/choose
tickets/storywork | Story card shows questions of the session under its subtasks' keys | unsure | no story-level merge of step/question seen in T; subtask keys have own steps
tickets/flow,autoplan | Plan by itself (To Do, active sprint, nobody on it, no open "is blocked by", Jira rank, working hours) | in Rust: T/auto.rs | header; adds "Sessions at once" cap (new)
tickets/autobuild | Build by itself builds every ready plan inside working hours | in Rust: T/auto.rs | move_step "Build by itself"
tickets/autoplan,view | Row says "Queued · 1st" while Plan is on | missing | no such text
tickets/buildwait | "Builds by itself · waiting since HH:MM", amber after a while, one Errors record | missing | no such text; late.rs is only for finishing
tickets/newkeys | Tickets the New ticket chat created are never planned by itself | missing | auto.rs does not read the created keys
tickets/testing | A ticket in testing stays yours; "Testing statuses" setting names extra ones | missing | setting exists (settings/defaults.rs) but no use in T/read.rs
tickets/reviewers | Ask for reviewers on a PR of a ticket session when GitHub asked nobody (one recent reviewer, once) | in Rust: features/merge/src/ask.rs | general for every PR of yours, not tied to a ticket
tickets/automode,ticketauto,autoswitch | Fully automatic switch (Start dialog and card): its PRs get Auto-fix and Auto-push at first sight, flip reaches open PRs | in Rust: T/autofix.rs | flip(), "never set again"
tickets/instructions,instructionroutes,changes | Settings list of your files/skills/texts: add, edit, remove, per repo | in Rust: T/instructions.rs, T/changes.rs, serve/src/instructroutes.rs | list.json kept in same place
tickets/extraprompt,skillload | At a start your instructions go to the session: instructions.md / instructions-shared.md files, skills.md added to its system prompt before its first call | unsure | T/instructions.rs for_start puts lines in the first prompt only; no files, no skill file
tickets/rules | Private review of the PR reads your rules first and never raises what they rule out | missing | no rules line in reviews crate
tickets/mysession,ticketmine | Row menu "Start in my session" (skill from Settings), opens your own session and claims the ticket; menu "Open terminal" | unsure | skill pick in T/mine.rs and Settings only; row "menu" is [] in view.rs; no /api/tickets/mine route; terminal.rs is general
tickets/jiramoves,move,movepoints | Four Jira moves (start, pr, merge, story): By itself or Ask me, Move / Not now, row question | in Rust: T/moves.rs, T/points.rs | notes jira-move
tickets/jirapath | Shortest transition path, avoids Done/Blocked/Closed | in Rust: T/path.rs | same rules
tickets/qacall | "Can QA test it: No" in the status comment sends a merged ticket to Closed | in Rust: T/moves.rs, features/jira/src/qa.rs | grep found phrase
tickets/jiramoves | Settings page: Jira moves with project statuses and read-again | in Rust: T/statuses.rs, serve/src/tickets.rs | /api/tickets/jiramoves(/read)
tickets/left | Before the push: ticket reassigned, Done or out of its sprint stops the session | in Rust: T/left.rs | reassigned and Done yes; "out of its sprint" not seen: unsure
tickets/claims,ticketclaim | claim-ticket / unclaim-ticket: PR Watch keeps off, session stops before next step | in Rust: T/claims.rs, prw ticketwords | exit 3 behaviour
tickets/finish,delivered | After the merge the session finishes the delivery (QA note), Settings switch "Finish in Jira" | in Rust: T/finish.rs, T/late.rs | late.rs adds an Errors record
tickets/mergedend | Session ends once its PR merged, after the stay-open time | unsure | T/flow.rs ends the session when the PR opens instead; different timing
tickets/subtasks,order,prs,stalled | A story's subtasks go one at a time, next starts when the PR is open/merged/closed; order by needs, blockers, rank; stalled subtask restarts | unsure | T/auto.rs: a subtask waits for a sibling not done; no order by "needs"/blockers, no stalled restart seen
tickets/parts | Session in each other watched repo the plan names, PR order kept | missing | no such code; only repomove.rs (move, not add)
tickets/plan | plan.md read for row/card: Repo, Why this repo, Also needs, Tests not run here, Not run by CI | missing | grep plan.md: none in Rust
tickets/repomove | Move the ticket to another repo (by your yes or the session) | in Rust: T/repomove.rs, T/answer.rs | "Move to <repo>?"
tickets/reminders | One reminder per waiting state (plan ready, stopped, asks you, not yours, waits for GitHub, held, merge refused), after N hours | in Rust: T/remind.rs | tickets.remind_hours
tickets/questions,decisions,questioncopy | Questions for others in parts with copy-for-Jira text; answers become decisions of the story | in Rust: T/others.rs, T/question.rs | copy text forms: unsure
tickets/decisions,selfticket,architectask | Decisions read by the private review; a new one marks the review out of date; an "against" finding is asked of the architect once | missing | reviews crate has no decision lines
tickets/questions | Row "Waits for a decision"; My PRs ready point 5 | unsure | no such text; cards/ready.rs not checked for it
tickets/jiracomments | Story card lists all comments on story and subtasks, oldest first | in Rust: T/comments.rs | GET /api/tickets/comments
tickets/groups | Ticket groups for My PRs | in Rust: T/view.rs groups_of, serve/src/tickets.rs | /api/tickets/groups
tickets/statemap,prkeep,prstates,prstand | State map of a PR (done states, to go), "PRs open · 2 of 5 merged" line | in Rust: features/cards/src/map.rs, T/stage.rs | exact line text: unsure
tickets/states,shadow,statelayout,statepage | Ticket state tables, docs page and picture drawn from them | unsure | tables in T/step.rs, T/question.rs; docs picture not found
tickets/failures | Errors panel records for a failed turn ("My tickets") | in Rust: T/lib.rs, T/moves.rs | source "tickets"
tickets/ticketlabels,ticketroot | Folder labels and story of a key found without Jira or a session (WORK.md titles, XML exports) | unsure | not seen; jira crate has export.rs for the skill
tickets/ticketctl (step, ask, unask, question, decided, repo) | Session's own words, one line why when refused | in Rust: T/words.rs, prw/src/ticketwords.rs | commands listed by prw
ticketdraftctl | ticket-needed, ticket-needed-done: a session asks for a ticket, chat drafts it | in Rust: T/asks.rs, features/newticket | key put under "Waiting on" in the status comment (neededtell.py): unsure
ticketchat, ticketchatmirror | Session's ask/plan/PR/ticket-needed shown in the ticket's chat | in Rust: T/mirror.rs, features/chat | mirror.rs
ticketstart, devhands | Launch: login, git, tmux, own worktree | in Rust: features/sessions/src/launch.rs, T/work.rs | checkout via core/checkouts.rs
ticketgoon | Idle Opus session with steps open gets one nudge naming them, two at most | missing | grep: none
ticketcheckouts | Ticket checkout removed when all PRs done, no session, nothing unsaved | in Rust: T/cleanup.rs | header
(new in Rust) | A teammate's comment brings the ticket's session back | in Rust: T/back.rs | not in old tickets/ (old: teamcarry)

## Part 2: loose bin/*.py and *.sh
prwatch.py | Config file, state folder, shared helpers | in Rust: core/src/settings.rs, core/src/paths.rs | config in db, old files read in place
pr-watchd.py, stepsrun, checksteps | Watcher every 10 s, check due after interval, four steps, no overlap | in Rust: features/loop/src/watcher.rs, features/check | prw check
watch-prs.py, prbatch, reporead, cardread | Look at each repo: which PRs need a pass; per-PR GraphQL batch; cards file | in Rust: features/check/src/{read,repo,query}.rs, features/cards | different store
eventnews, resolvedby, duringpass | News lines once; who resolved threads; news landed during a pass kept | unsure | check/ has reads; no grep hit for "resolved by" news rule (reviews/github.rs only)
background, startfail, preparing, startsoon | Auto review starts Claude in tmux, workers per queue, retry at each check, error shown per reason | in Rust: features/reviews/src/{start,session,queue}.rs | "Get code" stage: unsure
busyfront, queueplace | "All N workers are busy. Start #n now?" and its three answers; place in queue text | in Rust: reviews/src/press.rs, start.rs | header "busy workers"
autohandled, autotakes, reviewsave, minereview, mineevent | Which PRs auto review takes (switch, repo, author, size, daily limit, hours), Auto-review my PRs | in Rust: reviews/src/queue.rs, settings/src/switches.rs | per-author rules: unsure
reviewtools, selftools, fixtools | Allowed and denied tools of each kind of session, don't-ask mode | in Rust: sessions/src/launch.rs, guard | allowed list text: unsure
selfreview, selfstart, selfrecheck, selfmark | Private review of own PRs, nothing posted, recheck by range, mark finding done/not relevant | in Rust: reviews/src, cards/src/ready.rs | not fully traced: unsure
selfnews, selfrefs, selfticket | Private review out of date when PR, title, ticket in Jira or a reference-repo file changed | unsure | settings/refsync.rs syncs refs; no stale-mark found
passapproval, stoppedlock, locksleft, passstop, review-status, review-plan | Reviewing lock on the PR kept current, taken off on stop/death, one retry later, approval put back | in Rust: reviews/src/{lockqa,endpass,claim}.rs | locksleft retry: missing (no "locks left")
passfolder, passfound, passnotes, sessionjob, sessionend, sessionlive | Pass folder at head, found counts for Activity, notifications, live line on card | in Rust: reviews/src, features/activity | live line: unsure
planlimit, limitsaid | Claude plan limit met by a pass: pass stops, says once, waits for reset | unsure | usage/reading.rs and reviews/press.rs mention reset/limit; pass-side stop not traced
netpasses, pausepass, pausedstart, netpause | Network drop pauses the loop, health check every 30 s, paused passes go on | in Rust: features/loop/src/net.rs | pausepass of single running review: unsure
newerreview | Newer review wins over a reopened session | unsure | not found by grep
refusals | Steps Claude refused a background session shown in Errors | unsure | not found
checkpass | Failing check gets a short pass with investigation and fix suggestion | in Rust: features/check, features/fix | exact pass: unsure
shortpass, shorttop, solveconflict, conflictsession, stackhand | Solve conflicts: own session, replay seen solution, stacked PRs handed on | in Rust: features/rebase/src/conflict.rs, prw conflicts-solved/-call | replay of seen solutions: unsure
rebasenow, rebasetell, fixmove | Rebase now/all behind; tell the ticket's session after a rebase; fix worktree moves to new head | in Rust: features/rebase/src, features/push | tell + worktree move: unsure
pushready, pushfixes, pushseen, postreplies, fixplace, localreview | Auto-push when findings settled, one commit, lease; post staged replies; local review before push | in Rust: features/push/src, prw pushwords (post-replies, fixes-staged) | local review of staged fixes: unsure
pullnote | Session on the branch hears once that PR Watch pushed fixes, "pull" | missing | grep: none
handchange, handgrants | Hand a change to the fix session; lend git rebase --onto / cherry-pick in the worktree | in Rust: prw change/change-done (fixwords) | lending of the git command: missing (grep none)
answers, closedpr, answerclock, reviewowes, openlist | ack / not-mine / open; refused on closed PR; unanswered turns red; "open" lists items | in Rust: prw ack, not-mine, open; features/pr/src | red-clock rule: unsure
owners, ownerclash, needsyou, promptwait | Owner line per open item; error when parts disagree on owner; "what waits for you"; session waits on prompt | in Rust: features/pr/src/{items,flow}.rs, cards/src/ready.rs | ownerclash error missing; promptwait unsure
claims | claim / unclaim a PR for a session | in Rust: prw claim / unclaim, fix/src/claim.rs | words listed
commentreport, teamcarry, teamcomments | Session's word on a teammate's comment, carried by code | in Rust: prw comment, fix/src/comments.rs | header
devstart, devtell, devintro, devend, devsession, devcheckouts, takeover, fixsession, ticketsession | Auto-fix starts the ticket's fix session, tells it findings, worktrees per PR, ends it, one session per ticket and repo | in Rust: features/fix/src/{autofix,act,thread}.rs, sessions | devend quick-end rule, takeover: unsure
threadcarry, threadreply, threadreview, threadread, threadsays, threadsender, threadhint, tellcard | Threads carried between your session and the private review, hint at session start, "Tell again" | in Rust: fix/src/thread.rs, prw reply | hint and Tell again: unsure
settlefinding, settle | Review judges your session's answer, each round brings something new | unsure | not found
storystatus, storyfooter, storywake | prs-status.txt line in session window, status added to each message, session woken only for its own job | missing | grep: no prs-status
reporttell | Private review report reaches the story's session in one template line | unsure | prw report exists; routing not traced
claudeupdate | Old-Claude-Code session continues in a new window with --resume | missing | grep: none
clonetidy | git tidy-up of own clone when idle | missing | no gc code
codeswap, updaterestart, reapply | After update processes use new code; LaunchAgent/app re-applied | unsure | updates/apply.rs; no hit for these
update, updatestep, updatetop | Look for release, announce, automatic update, fast-forward | in Rust: features/updates, prw update | -
skillsync, skillclash, skilltaken, skilltalk | Writable skill copies, clash with release kept next to yours, settled with the editing session | in Rust: features/install/src/{skills,merge}.rs | settling with session: unsure; skilltaken unsure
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
heldmine | Open in my session on a review the usage limit holds | unsure | not found
buildwait | Wait until no build runs on the Mac | in Rust: core/src/macwait.rs, prw mac-waits | -
follow.py | Follow log files from saved offsets for a Monitor | in Rust: prw/src/follow.rs | -
nowhook, session-start.sh, watch-events.sh | Stop hook, SessionStart hook, events watch | in Rust: install/src/hook.rs, prw session-start | nowhook: unsure
sessiongrants, sessionguard | Guard as PreToolUse hook, per-session grants refreshed each check | in Rust: features/guard, sessions/src/launch.rs | refresh each check: unsure
rogue, fixname | Rogue sessions listed and ended; PR record vs window name check | in Rust: sessions/src/page.rs, health/src/local.rs | fixname unsure
oneturn, mergefacts, closedpr | One thread turn at a time; merge facts (private review open findings, local-only fixes) | unsure | merge/src checks not traced
errors: jobfiles, jobwait, readsnow, reviewstop, queuetop, firstprompt, updatetop, nowhook | Old-name shims | n/a | no behaviour
pr-watch-ctl.sh | status, run, events, log, notify-test, shutdown commands | in Rust: prw status, run, shutdown, notify-test | -
build-app.sh, release.sh | Build desktop app and DMG; cut a release | unsure | not in Rust crates (dev tools); other slice

### Part D: the page's components, addresses and Settings

# Parity D: page components and Settings, old Python app vs Rust

Method: every address the page calls (grep of api.get/api.post/fetch/EventSource in dashboard/) against the routes in
rust/features/serve/src and rust/features/pages/src; then the fields each component reads against the keys the Rust
code builds (grep of the field name, camelCase and snake_case, in rust/ outside tests). The old Settings page is gone
from the tree; its fields come from `git show c8f28b730^:dashboard/index.html` (FIELDS, repoLine, drawConfig) plus
bin/settings/*.py. Checksteps (bin/checksteps) not listed, as agreed.
Tags: `in Rust` / `missing` / `unsure`. "shape" = covered by rust/prw/tests/shapes/*.json (a test reads those fields).

## 1. Addresses (all of them exist)

- in Rust: every /api address the page calls has a route: /api/status, summary, map, map/review, map/diagram,
  map/review/diagram (serve/src/cards.rs); chat family + ticketchat + newticket/{draft,create,update,unlink,needed,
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
- missing: GET /api/health answers {green, at, problems[{id,text}]}. The Health list reads `checks[]` with id, level
  (green/amber/red), name, text, fix. Without `checks` the page throws and shows "The dashboard did not answer". The
  `fresh=1` parameter (Check again) is also ignored. (reports.rs health(), rust/features/health/src/lib.rs json())

### Activity (ui/activity, ui/modelweek)
- missing: /api/activity has no `models` (lines: kind, label, model, passes, found, missed, units, share). "Models
  this week" never draws. items/kinds/repos/page/pages/path are there. (rust/features/activity/src/sheet.rs)

### Live stream and toasts (ui/api.js, index.html HEARD)
- missing: the stream sends only {"kind":"pr"} and {"kind":"ui"}. The page's `session` event (patch a reviewing card's
  lock in place) and `errors` event (state.errors, state.notices: the toast for a new error) never come. The page falls
  back to a full re-read, so cards still update; the error toast does not appear. (serve/src/stream.rs)

### Repos column and cards of others' PRs (index.html, ui/repos, ui/cidot, ui/stalemain)
- missing: repos[].mainCi: the CI dot before each repo name (ui/cidot, redSince, readAt). Nothing builds it.
- missing: pr.staleMain: the "Base moved / update the branch" pill (ui/stalemain).
- missing: pr.changesUrl: the link on the "Changes requested" pill (opens nothing).
- missing: pr.liveLock and pr.readyAt: "Reviewing now" fallback and the Ready count in ui/stageline (pr.live exists).
- missing: state.configProblem: the "typo in config.json, showing the last good settings" bar.
- unsure: pr.levelWhy (the level pill's tooltip, e.g. which rule gave it): not built; pr.level is.

### Review queue note (pr.queued; ui/queuerow, ui/minecard, ui/minesay, index.html)
- missing: queued.folderBusy ("starts after X: one review at a time in its own folder").
- missing: queued.waitingSince ("waited 12 min, goes first").
- missing: queued.windowOpen ("waits for the review's window to close").
- missing: queued.quietUntil and queued.pushes (private review waits for the quiet time after a push).
- missing: queued.retried (retry count line).
- unsure: queued.planUntil: Rust gives queued.usageWait {limit, until, prompt} instead; minesay reads both, queuerow
  reads only planUntil, so "waits: your plan's limit" shows only if usageWait is wired there. Built: place, asked, placed,
  private, order, held, holds, why, at, usageWait. (rust/features/reviews/src/view.rs queued())

### Running review line (pr.background; ui/sessionline, ui/reviewline)
- missing: background.endsAt ("stopped at HH:MM if still running") and background.passEndedAt (end time on the review line).

### My PRs cards: the private review (pr.review; ui/mineparts, ui/criteria, ui/findings, ui/mineitems)
- missing: review is built as {findings, text:""} only (cards/src/status.rs). The page also reads review.reviewedAt,
  previousHead, recheck ("recheck since abc1234: 2 fixed, 1 new"), noTicket (" · no ticket"), acs, acs_from, acs_key,
  acs_numbered, noCriteria (the criteria fold). All absent; review.text is always empty.
- unsure: review.head, review.fixed, review.carried, review.ticket: the keys exist elsewhere in Rust but not on this object.
- missing: behindMain.forked ("the branch's base is X", ui/rebase).
- missing: conflict record `suggestions` and `suggestedAt` (the "Suggested resolution" box under a conflict, ui/rebase).
- unsure: thread.owners/tell are filled by fix/src/thread.rs on_cards; owner.nudged ("nudged at HH:MM" on a Stuck line)
  is not built (missing for that one word). myPrs[].calls/handed/unpushed/settle/solve/edited/changedSince/startsByItself
  are fixed stubs in status.rs (null, [] or false): unsure whether another layer fills them.

### Merged lists (ui/merged, ui/mergedlist)
- missing: merged[].mergedBy and merged[].byYou: the "who merged" word and the "by you" split read undefined.
- unsure: merged[].newCommits, usedBy and refused are always empty ([], [], null) in cards/src/merged.rs: the list of new
  commits on a branch and the "branch still used by" warning never show.

### Team comments (ui/teamcomments)
- missing: waits[].unsure (without it a posted reply always reads "replied").

### Stages map (ui/statemap)
- missing: map rows `rounds` (the grey lines under "Reviewing now" in a review's map) and `notRecorded` ("not recorded"
  for a stage PR Watch did not keep). Rest of /api/map, /api/map/review, mapticket: in Rust (shape).

### My tickets (ui/mytickets, ticketcard, questions)
- missing: row.onPrs (the jump from a ticket row to its card on My PRs), question.unsent (a draft kept after a reload),
  card.untested (the "untested" note under Steps).
- unsure: top-level `questions` ("Questions for others") is `[]` in tickets/src/view.rs base; words.rs builds questions
  with parts but the fields pickWhy, case, copies, role are not confirmed in the answer.
- unsure: ui/cover reads g.triedAt (last try of the page's own health); not built.
- unsure: ui/workers reads `costs[]` of the answer to a worker-count change; no `costs` key in Rust.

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
- in Rust: /api/later parts mytickets, reviewmap, mapzoom (+ mapstates, rowstates, buttonstates) (serve/src/files.rs).

## 4. Settings (rust/features/pages/src/table.rs, sections.rs, rules.rs, presetedit.rs; rust/features/settings/src)

Section list: in Rust, 14 sections: General, GitHub, Checking, Automation, Reviews, Usage, My PRs, Tickets, Repos &
rules, Jira, Updates, Claude Code, Phone, Advanced; search box, per-section Save/Undo, fold, Re-run setup, Tour,
Uninstall.

### General / GitHub / Checking
- in Rust: title, ui.theme (12 looks), ui.motion, merged_keep, keep_logs_days, github_host, me, GitHub access check
  button, check_interval, notifications.on, working_hours on/from/to, after_hours_interval, errors.still_failing_minutes.
- unsure: check_interval, after_hours_interval, merged_keep, update_check_interval, auto_review.max_wait are fixed pick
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
- missing: Model per review as the old page had it: one row per kind of session (full, recheck, mine_first,
  mine_recheck, description, conflict, checks, answers, planning, building), each a model list and an effort list with
  the /model names. Rust has one free-text Model and Effort pair (auto_review.model/effort); auto_review.models.<kind>.*
  is checked on Save but has no field. (bin/reviews/models.py KINDS; table.rs "Model per review")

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
- missing: per-repo row details: the Auto review switch per repo, Short name, Host, Local folder, Auto-rebase check
  command. In Rust a repo is one owner/name line; a new repo gets no short name, host or folder from this page (the
  preset editor does take name, host and off, one line each). (old repoLine(); bin/settings/rows.py repo_name/repo_host)
- missing: "Add a repo: search yours" (the list of the user's GitHub repos with a search box). Rust has a plain textarea.
- unsure: the repo's built-in rule shown inside the Rules list (old rulebuiltin, rank 1 line per repo). The grid shows
  the result but I found no built-in row in settings_rules.html.

### Jira / Updates / Claude Code / Phone / Advanced
- in Rust: jira_site, jira_team, work email, API token, Test, tickets_dir; auto_update, update_beta,
  update_show_whats_new, update_check_interval; skills (review skills, waiting PRs hook = session_list,
  ticket-workflow, ticket board), Permission rules (Add them for me + copy); phone_access switch; update_branch.
- missing: Phone state under the switch: the address, Copy button, QR code and the lines that say what blocks it
  (GET /api/phone gives them; no Settings template draws them).
- unsure: `label` (LaunchAgent name, old Advanced field) has no row; likely retired with the LaunchAgent, but it is still
  in defaults and checked on Save.
