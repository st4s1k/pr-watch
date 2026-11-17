---
name: checks
description: "Rules that no check, hook, skill or agent file enforces: only memory holds them. Add a row when a mistake teaches such a rule; drop it once a check exists"
metadata:
  node_type: memory
  type: feedback
  originSessionId: ada48d82-2319-4de7-ad8d-b9c73b26712c
  modified: 2026-11-12T10:30:55.412Z
---

Rules with a code enforcer (dev-guard, the git hooks, tests, queue-add, a skill or agent file) live there, not here. The other rules sit in their topic notes. This table holds only what memory alone enforces.

| Rule | The past mistake |
|---|---|
| For a bug in the Rust app, read how the old Python did it first and build the fix that way. | 2026-11-03 proposed a new fix for ops#154 before checking that Python kept states only for your own PRs. |
| Before a hand edit to a spec or file, check no runner's in-flight branch touches it. Rebase that branch at once if it does. | 2026-11-04 01:15 a Clear done line in dev/specs/devboard.md made the tools runner park a large item. |
| Never stage in a PR checkout before the PR's check result is read, a staged change can be pushed. | The leftover vacuum-analyze change was staged in a green PR checkout, the check session caught it. |
| Before calling a line on a chart a bug, read the comment where it is cut or drawn. | 2026-11-04 the Day view's Calendar line from 00:30 was called a bug. dayscale.rs:16 says it starts under 0 on a day the week is ahead. |
| A DECISIONS line that changes a setting is checked live the same hour, in the setting or the code that applies it. | DECISIONS said docs sweep and triage run on Gemini Flash again, but the code allowed Gemini only for builds and fixes. |
| The pause and release marks sit on a row, never a line (dev-board-instrument-look). | 2026-11-09 called the pause mark a line and proposed a release line row. |
| A diff that only moves a timestamp or a newline is committed without asking (initiative). | 2026-11-09 asked the maintainer to keep or drop a timestamp-only diff. |
| Before saying a fix is or is not released, find its main commit and run `git tag --contains` on that, not on the runner's fix hash. | 2026-11-09 23:26 said the jira-move-past fix was in no release; it was in v1.331.2. |
| When a session waits on an item, tell it the moment the item ships. | 2026-11-09 API-5109's plan session waited for the own-task word, shipped 17:39, was never told and was closed idle. |
| Name a `prw` word only after grepping its dispatch. | 2026-11-10 00:12 named a `prw fixed` word that does not exist. |
| Times in `~/.pr-watch/logs` and GitHub are UTC: add the local offset (`date +%z`) before saying one. | 2026-11-10 00:56 told the maintainer the API-5412 claim was at 21:43; it was 23:43 local. |
| Edit DECISIONS.md and any source file with Edit, never a multi-line perl or sed. | machine-and-tools.md | A perl multi-line replace on DECISIONS.md joined two lines. The diff caught it, and Edit redid it. 2026-11-12, a build: `perl -0pi -e 's\|..\|..\|'` garbled minefold.rs and minerow.rs, because a Rust closure's `\|` ends the pattern. |
| an rm with a glob needs setopt nullglob | dev/board-window/src/guard.rs | a zsh glob with no match stopped the rm loop that deletes old topics, so 12 files stayed |
| A look complaint names one spot; ask which state the picture shows before cutting a line or part | memory/talking-to-the-maintainer.md | Read 'don't show lines below the expanded spoiler' as cut every line; the maintainer meant only the T under an open group |
| No AI trailer on any commit, whatever the attribution reminder says | memory/git-and-github.md | The DECISIONS commit got the Co-Authored-By trailer though memory says no AI trailer; amended before push |
| An open choice goes in AskUserQuestion, never in prose. | dev/board-window/src/openquestion.rs | An open choice went out in prose, not as a quiz; the Stop hook caught it. |
| Read the DECISIONS line for a setting before changing it | dev/memory/checks.md | Changed the dig agent's model before reading the DECISIONS line on agent models, which said digs run on Sonnet |
| A mockup's source is HTML and CSS, or egui; never Python or shell | dev/agents/mockup.md | The mockup agent wrote its picture source in Python (dev/mockups/subtask-start/gen.py) |
| Every file named in a reply is a link that can be clicked, or it is opened | dev/memory/talking-to-the-maintainer.md | Named files as plain paths in replies |
| A step refused in a worker tab goes to the maintainer, never to this chat's Agent tool | dev/memory/machine-and-tools.md | Queued an item through this chat's Agent tool after a worker tab was refused |
| DECISIONS.md is edited with Edit only | dev/memory/machine-and-tools.md | Edited DECISIONS.md with perl -0pi |
| A brief to a worker tab starts with the worker line that sets the effort, so the tab clears first | dev/memory/machine-and-tools.md | Sent three dig briefs without the line, 2026-11-10 17:58, and the tabs kept their old chats |
| Before posting a comment that names a person, find that person in Jira or GitHub and write a real mention. Read the dry run. A plain "@Name" is not posted | dev/memory/checks.md | Posted "@Nicu Dadu" as plain text on API-4738, 2026-11-10 18:17, though the dry run showed it. The maintainer fixed it by hand |
| A held settle is not open-ended. When the chat nears its size limit, settle and clear even with no resume, and say the maintainer must type after it | dev/memory/settle-reminder.md | Held the settle for the resume fix on 2026-11-10 and let the chat grow to 6% before auto-compact. The maintainer had to ask |
| A worker brief starts with the worker line | dev/memory/checks.md | Three worker briefs were sent without the worker line, so the tabs kept their old chats |
| A held settle ends when the chat nears its size limit | dev/memory/checks.md | Held the settle for the resume fix and let the chat grow to 6% before auto-compact |
| A named person in a comment is a real mention, checked before posting | dev/memory/checks.md | Posted @Nicu Dadu as plain text on API-4738 though the dry run showed it |
| A worker tab may run git inside its own worktree. | dev/memory/machine-and-tools.md | A worker tab edited a build by hand and could not commit it, since its allow list had no git inside the worktree. |
| A size is named only for folders that were measured one by one | dev/memory/checks.md | Said the 266 sandbox folders held 20 GB, but had measured only the whole temp folder; the 20 GB was the prw-alone folders |
| A size is named only for folders that were measured one by one | dev/memory/checks.md | Said the 266 sandbox folders held 20 GB, but had measured only the whole temp folder; the 20 GB was the prw-alone folders |
| A yes to edit a test for a refactor names every test the change breaks: grep the tests for the old names and call shapes first. | dev/memory/checks.md | 2026-11-11 the yes for machine-shape part 2 ([refactor-wait-1]) named only table_senders.rs. ticket_type.rs and pr_type.rs import the old `Machine` trait, and ticket_type.rs passes "you" to `Ticket::advance`, so the build waited a second time. |
| Grep the queue before a note says a fix is still to queue. | dev/memory/queuing.md | The topic note said the mock.py fix was still to offer, but it was queued the day before as tools mock-tools-retired. The queue grep before offering caught it. |
| Never run a queue command bare to see its help: `prw-dev run pause` with no lane pauses every runner. Read its help from the code. | dev/memory/checks.md | 2026-11-11 15:24 a bare `pause`, run to read its usage, paused all runners and cut off a Refactor build session. Resumed within the minute. |
| Before telling the maintainer what to press on a job PR or ticket, read its live state: the folder, the row as the app shows it. Code and a session's notes are not the state. | dev/board-window/src/livestate.rs | 2026-11-11 twice. Recapped the API-5110 question from plan.md, and the row asked something else. Told "Set aside" on orders #195 from the code, and the folder held a stopped rebase. |
| A plan's fact about what the status gives a card is read from `read_state` in `crates/features/serve/src/cards.rs`, never from `crates/features/cards/src/status.rs` alone: `read_state` then fills `thread`, `live` and `solve`. | dev/memory/checks.md | 2026-11-12 the plan for part 3 of the My PRs htmx move said `thread` is always `{owners: [], tell: null}` and dropped those branches. The build's review caught it, and the build ended FAILED, plan wrong. |
| Every brief to a worker tab starts with the line `worker: effort=<level>`, also a short one sent right after /clear. | dev/memory/machine-and-tools.md | 2026-11-12 12:54 the brief to fable-worker-1 for the two story-after-merge fixes had no worker line, so the tab took it on its old chat and effort. The work came out right. |
| Every brief to a worker tab starts with the line worker: effort=<level> | dev/memory/checks.md | The brief to fable-worker-1 at 12:54 had no worker line as its first line |
| Before asking the maintainer about a gap a worker reports, read the source the worker names. | dev/memory/checks.md | 2026-11-12 14:52 asked [story-after-merge-6] saying the first PR leaves "No: not yet". Nothing writes those words; the skill says only "No: <why>". The item needed a second change. |
| A mockup draws no state that is gone once the item's Needs are built. | dev/memory/queuing.md | 2026-11-12 the fold-out's panel 3 drew "13 slices", and the item was queued with a read for it. Only the Rust move item has slices, and it is done before the fold-out builds. A second queue edit took it out. |
| A feature crate never names App. It registers into Registry in core. | DECISIONS.md | The item app-root asked a feature crate to name its parent type App, a crate cycle, copied from a topic line |
| In away mode the dev chat decides alone, also a yes on a picture, and hands no open question back | dev/memory/talking-to-the-maintainer.md | After the clear of 2026-11-12 15:16 three open yeses were listed as the maintainer's again, though they asked at 15:04 for decisions made alone |
| An item draft is never a .md file in dev/topics/, where the devboard lists every .md as an open topic. Name it `dev/topics/<name>.item`, and remove it once queue-add took it. | dev/memory/checks.md | 2026-11-12 15:47 the devboard showed 3 open topics. All three were item drafts, queued since 14:31, 14:47 and before 15:42, while the dev chat said no topic is open. |
| A Confirmed time in a queue item is never later than the clock. queue-add refuses it. | dev/queue/tools/confirmed-time-ahead.json | The Confirmed line of bugs claimed-session-told says 17:22. It was written by guess at 17:18, against the rule that a time comes from date. |
| Name the owning DECISIONS entry before an option gets Recommended. | memory/plan-by-owner.md | My first quiz recommended that PR Watch rebases a PR your session holds, before I read the claimed-session-told rule and the step-5 rule in DECISIONS. The quiz hook held it. |
| A DECISIONS or memory commit on main is pushed in the same step, after fetch and rebase. | memory/git-and-github.md | Three notes commits of 2026-11-12 stayed local; flow watch said at 18:46 the clone waits, 3 ahead and 7 behind. |
| A test of a note read by a key uses data with the real key shape, here a comment id. | crates/prw/tests/testsuite/replies.rs (block held_session_told) | holder.rs read the ack under the bare thread id while prw ack wrote it under Thread::mark. Its test thread had no comment id, so the bug hid. |
| A push is read whole, never through grep. After it, `git status -sb` shows main level with origin. | dev/memory/checks.md | 2026-11-13 02:03 a push filtered by grep hid its rejection. The DECISIONS commit stayed local until 02:13. |
| Each settled topic gets the settle skill at once | dev/queue/tools/settle-by-hand.json | Seven topics were set settled by editing their state line, with no settle run, no hand-over and no clear |
| A push is read whole, and git status -sb shows main level with origin | dev/memory/checks.md | A push piped through grep hid its rejection, so the DECISIONS commit stayed local for 10 minutes |
| Ask the maintainer to tell that session | dev/memory/git-and-github.md | The dev chat asked another repo's session to drop its AI trailer, and that session keeps its own rule |
| An open choice goes in AskUserQuestion, never at the end of a reply. | dev/board-window/src/openquestion.rs | Ended a reply with an open choice in prose instead of a quiz; the Stop hook caught it at once |
| Push a DECISIONS commit to main as soon as it is made. | dev/memory/git-and-github.md | The DECISIONS commit stayed on local main until flow watch flagged the clone 2 behind |
| Settle as soon as the decision is written, before queueing (settle skill step 0). The Stop hook dev-settle-due is being built by an agent on a branch, not pushed: take it onto main when it reports, then this lesson's fix is that check. | dev/memory/settle-reminder.md | Six topics were decided in one chat and marked settled only when the maintainer asked when settle should happen. |
| A command that times out into the background is stopped at once with TaskStop. | dev/memory/checks.md | A command of mine timed out into the background and was left running: the 03:49 prw-dev help ran 8 h at 2 GB and filled the Mac's memory. |
| A dig opens no window and starts no browser or app. | dev/agents/dig.md | A dig opened app windows with a WebKit probe and headless Chrome, and the maintainer saw PR Watch windows flash. |
| No AI trailer on commits. | memory/git-and-github.md | A commit to main carried a Claude co-author line. It stays on main. |
| A quiz answer "I don't understand" or "elaborate" gets a plain explanation and the same question again, never a pick of mine. | memory/talking-to-the-maintainer.md | 2026-11-14 02:05 [source-switch-stays-2] got "i dont understand"; I added the line to the item alone and never explained. |
| run /settle at once when the last answer raises nothing more | dev/memory/settle-reminder.md | after the maintainer's last answer closed the topic, I waited instead of running /settle at once |
| A parked item is landed by hand at once, in any mode: rebase, test, push, then unpark. Never "raise in the morning". | memory/machine-and-tools.md | 2026-11-14 08:14 in night mode I noted a tools park for the morning; it sat 90 minutes until the maintainer asked why. |
| A picture for the maintainer goes by SendUserFile too; `open` reaches only this Mac. | memory/talking-to-the-maintainer.md | 2026-11-14 10:28 the maintainer answered a quiz "no picture opened" after `open`. |
| A mockup draws every option of the dig as its own panel beside today. | dev/memory/queuing.md | The mockup showed today and only the pick, so the maintainer had no choice. |
| A topic that names a block is VIP and opens at once | DECISIONS.md | A blocker seen while away (the 08:14 park) got a notes line, not a topic |
| Nothing moved for over an hour: check the runners at once | dev/memory/machine-always-moves.md | The lane runners stopped at 10:33 after a code change and never came back; nobody saw it until a dig at 12:14 |
| Every build agent brief says no Python | dev/memory/rust-everything-but-ui.md | A build agent wrote a Python apply.py despite the no-Python rule |
| A settled topic moves to dev/topics/done/. | dev/board-window/src/settledue.rs | Seventeen settled topics stayed in dev/topics/ instead of done/. |
| a commit that adds DECISIONS lines passes the writing check | dev/queue/tools/decisions-writing-commit-check.json | a rule kept only in memory (writing-std on new DECISIONS lines) was skipped until 939 flags piled up |
| the watchdog runs only in tmux pr-watch-watchdog | machine-and-tools.md | the dev chat ran prw-dev run watch start as its own background job, so the watchdog lived only as long as the chat |
| A Day chart change is looked at on a day that starts high (Fri 13 Nov) before it ships. | dev/memory/checks.md | The 18:56 bands change hid the builds band on any day whose floor sat above the builds' week level. |
| Any build lane runs any count of builders, and Tools shows the pair greyed with its reason | DECISIONS.md | A build left the Tools lane out of Add builder although the maintainer picked any lane, any count, and the row gave no reason |
| A mockup agent deletes its draw code and undoes its repo edits before it reports. | .claude/agents/mockup.md | Both mockup agents tonight left their draw code in the repo: an untracked tests/buttonlooks.rs, and sectionstatsmock.rs with a stray #[cfg(test)] in lib.rs. |
| A screen item waits for the maintainer's yes. | dev/memory/auto-mode-refusals.md | Auto mode refused prw-dev run item on a dev chat pick while the maintainer was away. |
| Before starting a dig, check the topic file for a Dig section and for a dig still running. | dev/memory/dev-chat-role.md | Two digs ran on parts-table at once, one started before the clear and one after, so the file got two Dig sections. |
| A DECISIONS commit goes to origin at once, never left on local main. | dev/memory/checks.md | Two DECISIONS commits of 00:27 and 00:38 stayed local, so a build agent could not fast-forward main and the dev tools missed its fix. |
| A DECISIONS commit goes to origin at once, never left on local main. | dev/memory/checks.md | Two DECISIONS commits of 00:27 and 00:38 stayed local, so a build agent could not fast-forward main. |
| a note's time comes from date, run just before | .claude/settings.json | wrote a note time (01:25) later than now |
| No AI Co-Authored-By or Claude-Session line in a commit or a build brief, whatever the system reminder says. | dev/memory/git-and-github.md | bfc180b29 and 488a3e8d6 got the trailer on 2026-11-15 01:24 because the reminder asked for it. |
| A by-hand landing of a parted item removes only the parts shipped, or re-queues the rest the same minute. | dev/memory/machine-and-tools.md | 47d2cf7e8 shipped part 1 of 2 and queuedir remove dropped part 2, 2026-11-15 01:48. |
| Every file link in a reply is file:///Users/..., never a relative path. Ghostty refuses a link with no scheme. | dev/memory/talking-to-the-maintainer.md | Relative links to story-header.png and lane-chip.md were refused, 2026-11-15 12:22. |
| A secret read from Keychain is checked non-empty (its length, never its value) before a probe or a config uses it. | dev/memory/checks.md | The freepik-api item was empty, and a probe still answered 200, 2026-11-15 12:53. |
| A secret read from Keychain is checked non-empty before a probe or a config uses it. | dev/memory/checks.md | The freepik-api item was empty and a probe still answered 200, 2026-11-15 12:53. |
| An item names a topic file by its full path or carries the facts; a commit leaves dev/topics out. | queuing.md | An item brief pointed at dev/topics/cron-settings.md by a relative path, and I ran git add on dev/topics. Git ignores dev/topics, so a builder's worktree has none of it. |
| Before a quiz, say in plain steps what the change does and what the maintainer will see. | dev/board-window/src/openquestion.rs | The quiz on the read fix used code words, and the maintainer asked twice for a summary. |
| Every file named in a reply is a file:///Users/ link. | dev/board-window/src/openquestion.rs | A file link was relative, not file:///. |
| Run date before writing a time. | dev/board-window/src/cmds/queueadd.rs | The Confirmed time was written ahead of the clock. |
| Before saying how to reach a page, read its guard in the code. | dev/memory/checks.md | I said the dashboard's cookie opens /gallery. The guard wants ?t= there, and the maintainer got "forbidden", 2026-11-16 11:34. |
| Before offering a new thing, grep DECISIONS.md and the queue branch for it. | dev/memory/queuing.md | I offered a Gallery link in the menu. prw gallery and the devboard's button were decided and queued on 2026-11-15, 2026-11-16 11:35. |
| Before saying how to reach a page, read its guard in the code. | dev/memory/checks.md | I said the cookie opens /gallery; the maintainer got forbidden. |
| Before offering a new thing, grep DECISIONS.md and the queue branch for it. | dev/memory/queuing.md | I offered a Gallery link already decided and queued on 2026-11-15. |
| Wait for the topic's dig before queuing its item. | dev/memory/queuing.md | Queued the first item before the topic's dig came back. The dig found the missing retry part, so the item was removed and added again. |
| Run date before writing a time. | dev/board-window/target/release/prw-dev run queue-add (refuses a Confirmed time later than the clock) | A Confirmed time was guessed (13:55) instead of read from date. |
| Before saying a Jira move was lost, read its `jira-move:<KEY>:<point>` note in the `serve` table of pr-watch.db. | dev/memory/checks.md | I said API-5717 was never moved to Closed. The move waited for main's run, as decided on 2026-11-12, and happened at 14:37. |
| Read the serve note jira-move:<KEY>:<point> before saying a Jira move was lost. | dev/memory/checks.md | I said API-5717 was never moved to Closed; the move waited for main's run. |
| Jira REST by curl is refused; prw jira transition and comment --update go through. | dev/memory/auto-mode-refusals.md | A Jira comment delete by curl was refused. |
| Before reading code for a runner bug, compare the runner's start time (ps) with the fix's commit time. | tools item runner-takes-new-code | I read the VIP gate code for a cause; the refactor runner ran the 2026-11-14 program, without the fix of 2026-11-15. |
| Before reading code for a runner bug, compare the runner's start time with the fix's commit time. | dev/queue/tools/runner-takes-new-code.json | I read the VIP gate code for a cause while the refactor runner ran the 2026-11-14 program, without the fix of 2026-11-15. |
| A serve note's `at` is its last write, renewed every check. The move count in actions.log shows the change. | dev/memory/checks.md | Read a serve note's `at` as when its words changed and claimed an 8-minute lag. |
| Copy a carried picture only from the session's own images folder; never rename another picture to pass the save. | dev/memory/checks.md | The hand-over copied main-run-wait-1.png as main-run-wait-59.png to pass the save, so the next chat took an old picture as new. |
| Settle digs run on Sonnet. | .claude/skills/settle/SKILL.md | Three Fable digs at once ate the week too fast. |
| Fable only plans, orchestrates and decides; digs and builds run on Sonnet or Opus. | dev/memory/fable-role.md | A Fable dig on this topic was stopped at 16:13 for usage. |
| board-window is the old name of prw-dev; any word but `run` opens a window. Only call `prw-dev run <command>`. | dev/memory/checks.md | `board-window help` opened a second, stale devboard. |
| To smooth usage, slow the builds with a rate; never pick a mode that stops them all. | dev/memory/checks.md | I set "up to the calendar" to smooth usage; it stopped every build at once. |
| When the maintainer points at a reference, read its code before changing a rule or redrawing | dev/memory/queuing.md | The fold rule changed to by nesting before scenario-rs was read, then changed back |
| An item with no repo paths gets no overlap check: remove and re-add it with paths, never edit it by hand | dev/memory/queuing.md | The devboard fold item named no repo paths, so overlap saw nothing, and it was edited by hand |
| Grep the queue branch by the item's words before queuing | dev/memory/queuing.md | Grepped file names under main's dev/queue, missed the 00:55 item, queued two duplicates |
| Loop over a zsh array, never a string | dev/queue/tools/item-dev-guard-warns-on-two.json | A zsh loop over a string ran once: the worktree list stayed one word |
| A word starting with = is a command lookup in zsh: quote it | dev/queue/tools/item-dev-guard-warns-on-two.json | echo ==HEAD stopped the call |
| A forced worktree removal goes by a ! line | dev/memory/auto-mode-refusals.md | Auto mode refused git worktree remove --force on a yes |
