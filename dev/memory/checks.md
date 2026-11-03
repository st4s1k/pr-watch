| Rule | Enforced by | The past mistake |
|---|---|---|
| Look before asking: check what a thing is and who uses it, dry-run first, then act or ask with a pick | dev/memory/talking-to-the-maintainer.md | asked whether to delete an inbox draft that was a log line of a shipped item |
| After a stack switch, every lane builds into what ships | DECISIONS.md:6320 | the app lane, bug runner and tests runner built into the dead Python app for two days; I resumed the tests runner at 07:02 |
| A yes that changes a rule or passes DECISIONS.md's bar: DECISIONS.md the same day | dev/memory/queuing.md | the 11-01 Linux and Windows release gate lived only in linux-test-command |
| zsh loops need arrays, not a space-separated string | dev/memory/machine-and-tools.md | the first VIP reorder changed nothing |
| A tools push that says Live after dev/setup.sh <part> gets that part run right after | dev/memory/devboard-restart-is-theirs.md | /settle shipped 12:01, live only at 12:55 |
| A new lane or stack follows the machine-load rules from its first build: one full suite at a time, builders run only their own tests | DECISIONS.md:4017 | the Rust lane ran full cargo suites side by side against The Mac stays cool; 7 of 9 Rust checks failed on 2026-11-02 |
| Grep the code that writes a file for its path before searching folders; never glob ** over ~/Workspace | dev/memory/machine-and-tools.md | a ** glob for the cargo check logs ran past 2 min and was stopped |
| Discern a new topic yourself: a message about another thing (a new bug, screen, setting or question) opens one, even without the word topic; /settle first, carrying it | .claude/settings.local.json | 2026-11-02 the keychain prompt, auto-approve and build-lock questions each opened a new topic; /settle ran only when the maintainer wrote 'another topic' |
| Stop a finished agent once its report is checked | dev/memory/dev-chat-role.md | the Settings fold agent resent the same report four times before TaskStop |
| A ref delete on origin is refused by auto mode: give the maintainer the ! line or wait the 30 min | dev/memory/auto-mode-refusals.md | freeing the stale build lock (refs/runner/lock) by hand was refused as Git Destructive |
| A pointer's mark on an egui_plot chart is painted over the plot frame, never added as a plot item: an item joins the auto bounds and the chart grows with the pointer | dev/board-window/tests/usage.rs | 2026-10-31 I clamped the week chart's pointer line to 0..100 (d8234c75e) instead of taking it out of the plot's bounds; the maintainer, 2026-11-02: don't lock it at 100, let it cover all visible range |
| While the maintainer drives (backpack mode), no quizzes: take my Recommended pick when it can be undone and report it in one line | dev/memory/talking-to-the-maintainer.md | I sent a Ship it quiz in backpack mode; the maintainer: no quizzes, ship what you can |
| A cd stays for the next Bash call: start each call at the repo's absolute path, or cd in a subshell | dev/memory/machine-and-tools.md | cd dev/runner/ts in one call stayed; the next call's git -C dev/queue found no such folder |
| Never edit a queued item's file while a runner builds it | dev/memory/queuing.md | edited the keychain item while its build ran; restored it from the queue branch |
| A UX opinion needs the picture: when it was cleared, ask for it again before answering | dev/memory/talking-to-the-maintainer.md | answered from the hand-over's description of Image #324; half the findings changed once Image #325 came |
| Check a button works before asking the maintainer to press it | dev/memory/talking-to-the-maintainer.md | Asked for Stop on auth #279, merged at 21:09; Stop refused it |
| Every pick on a proposal page reaches the quiz, or DECISIONS names it as dropped | dev/memory/queuing.md | three picks in the 11-01 skills page's tables never reached the quiz and were not queued until the maintainer asked |
| A merged source keeps every rule with all its examples; a rule both have keeps the stronger wording | DECISIONS.md:6339 | the unslop item said 'without repeating rules writing-std has' and 'one example each', which would have cut its word lists |
| queuedir replace keeps personal strings: no username path in an item's text | dev/memory/queuing.md | the unslop item's first replace put a username path into the queue branch's history |
| Pasted pictures are copied to dev/topics/images before a clear | dev/queue/tools/settle-save-keeps-pictures.json | Image #324 was lost to the session after the 11-02 clear; the maintainer asked again on 11-03 |
| An open choice at the end of a reply goes in a quiz, never in prose | dev/queue/tools/stop-hook-open-question.json | four replies in this topic ended with a prose 'Yes?' instead of a quiz |
| No git stash without a message, no stash pop (the stash is shared) | dev-guard stash (board-window/src/guard.rs) | a bare stash pop took another session's changes |
| No pkill/pgrep -f with a pattern that matches its own command line | dev-guard pkill-self | the pattern was in the calling shell's own command, which was killed |
| Say "GitHub not reachable", not "no Wi-Fi"; check with curl, not the airport command | dev-guard airport | 2026-10-21 I told the maintainer for hours "Wi-Fi off" while GitHub was the one unreachable |
| No ** glob over the whole Workspace | dev-guard wide-glob | a ** glob for the cargo check logs ran past 2 min and was stopped |
| No edit of a file under dev/queue/ by hand: use run-queue.sh queue-add | dev-guard queue-edit | 2026-11-02 I edited the keychain item while its build ran and restored it from the queue branch |
| An agent names its model (sonnet, or opus for a hard bug) | dev-guard agent-model | 94 Opus agents, mostly queue edits, took 8.4 % of the week of 2026-10-19 |
| No Co-Authored-By or "Generated with Claude Code" line in a commit | dev/git-hooks/commit-msg | two spec commits carried the harness's trailer (2026-10-15) |
| No personal or company string in a commit | dev/git-hooks/pre-commit (tests/strings.sh) | company words sat in old commits the public copy would have had to filter out |
| Suggest /clear when a session grows big, after saving the topic | `dev/run-queue.sh session-size-reminder` (UserPromptSubmit hook) | a session reached 23 MB, rereading its transcript at every reply |
| A new topic runs /settle first | UserPromptSubmit topic check (.claude/settings.local.json) | 2026-11-02 new topics opened without /settle |
| A queued item has a Confirmed line with the maintainer's words | `run-queue.sh queue-add` | items were queued on a guess of what the maintainer had said |
| One full Rust test suite at a time on this Mac | ~/.cargo/prw-test.lock (04bfd1281) | 7 of 9 Rust checks failed on 2026-11-02 under side-by-side full suites |
| No new .py or .sh files (pre-commit): judgement, no check | judgement (dev/memory/least-code-same-features.md) | Python twins grew beside TypeScript for two weeks |
| An item that changes a flow is checked against DECISIONS.md before it is queued | dev/memory/queuing.md | fix 1 for the hung re-reviews kept a session resume that DECISIONS.md:542 rules out; the check came back after its build started |
| A Confirmed line holds the maintainer's words for that item only | dev/memory/notes-in-my-words.md | a queuing agent copied a sibling item's VIP yes into the new-session item |
| A setting the app shows is read by its code: a setting no code reads fails a test | dev/queue/rust/rust-every-setting-is-read.json | the Rust app showed a 30 min time limit per pass that no code read; reviews hung for hours on 11-02 and again on 11-03 |
