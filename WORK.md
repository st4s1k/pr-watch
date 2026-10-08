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

Next: Long bands fold to one-line rows by themselves.
Next bug: test_decisions.FailureLog.test_once_then_every_30_min_then_recovered_once fails on v1.115.0.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **test_decisions.FailureLog.test_once_then_every_30_min_then_recovered_once fails on v1.115.0.** *(S · bug)* Found by the tests job, the full suite on release v1.115.0 (2026-10-08 14:14), and it fails alone too. First error: AssertionError: Lists differ: ['202[76 chars]om', "2026-10-08T11:03:29Z paused:…. Alone: `tests/run.sh test_decisions.FailureLog.test_once_then_every_30_min_then_recovered_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
2. **The check for personal or company words fails on the writing-std skill.** *(S · bug)* Every full suite since v1.112.0 fails "no personal or company strings in tracked files" at skills/writing-std/SKILL.md:248: the rule on writing in a colleague's language lists "…" among its domain words, and that word is on the check's list. The tests job never queued it: each run had more than 8 failures and this one came after the first 8. Replace the company's domain words in that rule with neutral ones (an example that keeps the point: domain words stay as the team says them, never translated), and look for others the check would catch in skills/. The skill is also installed and edited by other sessions: change the installed copy the same way, or the next take-in brings the word back.
3. **A private pass may not list a repo's CI runs with gh run list, so it cannot check a description's claim about past runs.** The private review's list has gh run view but not gh run list, so a text pass was refused the read it needed to check "failed 3 of the 8 CI runs since #79". *(S · bug)* Errors record c21e1bcb0985 (2026-10-07 15:29, filed as "Background review of … #74", https://github.….com/…-…/…-svc-…/pull/74): "a step was refused: gh run list --repo <owner/repo> --limit 30 --json databaseId,headSha,headBranch,event,status,conclusion,createdAt,attempt". The session was the private text pass on your own PR ("Check the title and description of your own PR 74 … in private mode", session 399ac983-baa0-4d18-9c85-44613a3fd0a1, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/399ac983-baa0-4d18-9c85-44613a3fd0a1.jsonl). The call had its " — to <why>" description ("List recent CI runs — to check \"the test has failed 3 of the 8 CI runs since #79\""); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". The pass went on and recorded 0 findings, so that claim went unchecked. Where: allowed_tools() in bin/selfreview.py (gh pr view/diff/checks/list and Bash(gh run view *), no gh run list) and its prompt line "Only read-only GitHub commands are allowed (gh pr view, diff, checks and list, gh run view)". Per DECISIONS "A background session's allowed list stays tight": add the exact read, Bash(gh run list *), to the list and the prompt line. The "Background review of" label is item "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's." (refused() in bin/background.py), not this one. Test: selfreview.allowed_tools() covers `gh run list --repo <owner/repo> --limit 30 --json <fields>`; no Errors record for it.

4. **The review cannot answer your session about a teammate's comment fixed locally: threadreply.py takes only its own finding ids.** When your session fixes a GitHub comment locally, pr-watch asks the review to read that work, but the review's one answer command refuses every id it has, so its "ready to push" never reaches your session. *(S · bug)* Errors record 4c59192c842e (2026-10-07 18:19, reported by the reopened review of trading PR 190, https://github.….com/…-…/…-trading/pull/190): "threadreply.py refuses every id when the PR's private review has no findings (all: 'no finding all; its findings: none'; f2, fixed: 'no finding f2'), so the review cannot send 'ready to push' to the branch session after localreview.py read of a staged fix for a GitHub comment". What happened (talk.json, trading#190): at 18:18:39 ask_review() in bin/teamcarry.py sent the review READ_IT, "fixed locally c14628, jordan-park's comment on GitHub at …KafkaTestHelper.java:299 (not one of your findings) … read the local work again before the push", with ids []; the review reopened, ran localreview.py read (record "local" at 18:18:46), and could not reply; at 18:19:07 Auto-push's offer (bin/fixpush/words.py OFFER) still went out, so the push was not blocked, only the review's own words were lost and an Errors record was raised. Where: ids_of() in bin/threadreply.py knows only the private review's "findings" ("all": open ones only, None when none), while RULES in bin/threadreview.py tells the review to answer with "{reply} {repo} {pr} <id>" and say "ready to push" with the reply. Fix: let threadreply.py take the comment's id (c<n>, the ids teamcarry tells) or reply with no id on a message that names none, and say in RULES how to answer a comment fixed locally. Test: reply() with a told comment id, and with the private review's findings empty, keeps the message and returns 0; an unknown id still exits 1.

5. **A reopened review window may write the push threadread.py start handed it, though a review of that push waits in the queue.** threadread.py start gives a reopened review's window a newer push to read and its file to write, then the Write hook refuses that file because a review of the same push is queued, so the reading the window was told to do cannot be saved. *(S · bug)* Errors record 09868bfc4b67 (2026-10-08 13:24:52, warning, reported by the review session pr-watch-…-90-reopened): "… PR 90: threadread.py start … 90 handed this session the push 754590f and the file 90.talk.new.json to write, but the Write hook (background.py why) then refused that file: a newer review of 754590f is queued and this session is about b24e6ce. The two disagree on who reviews the p…", https://github.….com/…-…/…-svc-…/pull/90. The window was opened for b24e6ce (reopened.json); threadread.py start let it read 754590f (it refuses only while a private review runs, not while one is queued), and once recorded that reading is meant to take the queued pass for 754590f off the queue (drop_queued()). But newer_refusal() in bin/background.py counts that same queued pass as "a newer review" and refuses every change from the reopened session, its own <pr>.talk.new.json included. Where: start() and runs() in bin/threadread.py, newer_refusal() in bin/background.py (its queue.json branch), the hook call near line 2301. Fix: the two agree on one rule: a reopened window that threadread.py start handed a push may write its own thread files (readsnow.THREAD: <pr>.talk.start.json, <pr>.talk.new.json) while the only newer review is the queued one for that same head; or threadread.py start refuses (exit 3, with why) when the hook would refuse. Test: a reopened session at head A, a private review of head B queued, threadread.py start hands it B; its Write of <pr>.talk.new.json is not refused, threadread.py end records it and the queued pass for B leaves the queue; a change to any other file from that session stays refused.

6. **A background review may not read a file inside a dependency jar, so it cannot check the platform library version the service uses.** The review's list has no read of a jar in the local Maven folder, so `unzip -p <jar> <entry>` is refused and the review goes without what that pinned library version really ships. *(S · bug)* Errors records dcdc3ca0d14e (2026-10-08 13:22:51, background reviews: "Background review of … #91: a step was refused: unzip -p /Users/…/.m2/repository/acme/api/common-cloudevents/1.6.0/common-cloudevents-1.6.0.jar META-INF/spring/org.springframework.boot.autoconfigure.AutoConfiguration.imports") and 66586cc07140 (13:22:44, reported by the review session pr-watch-…-91: "Background pass could not read a dependency jar: 'unzip -p <jar> <entry>' is not on the allowed list, so the platform library version the service uses could not be checked"), both https://github.….com/…-…/…-svc-…/pull/91; one refusal filed twice. The session was the review of … #91 (session 893a6e01-fde7-44d8-b8b3-a3f93123664c, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-91/893a6e01-fde7-44d8-b8b3-a3f93123664c.jsonl). It found the jar with Glob in ~/.m2/repository (allowed), then ran the unzip with its " — to <why>" description ("Read the auto-configuration list inside the platform cloudevents 1.6.0 jar — to see which configurations the service's version registers"); Claude Code refused it in don't-ask mode. The review approved at 325436f but told the author it could not confirm that point. The reference repos are read at latest main, so they cannot answer for an older pinned version (1.6.0 here); the jar is the only source. Where: allowed_tools() in bin/background.py (Skill, Read, Grep, Glob, gh, git, its scripts; no unzip) and the review prompt. Fix, per DECISIONS "A background session's allowed list stays tight": a plain read-only pr-watch command (e.g. jar-entry <jar under ~/.m2/repository> <entry>, printing one entry, or listing entries with no entry given) on the list and named in the prompt, or the exact spelling Bash(unzip -p <home>/.m2/repository/* *) in each spelling of the home path (no unzip that extracts). Test: allowed_tools() or a pr-watch command covers `unzip -p ~/.m2/repository/<group>/<artifact>/<version>/<artifact>-<version>.jar <entry>`; a path outside ~/.m2/repository and unzip without -p stay refused; no Errors record for it.

7. **The answer clock reads your session's old replies as owed on the review's new findings of the same id.** A new review numbers its findings from f1 again, and the clock matches your session's replies by id only, so replies about earlier, fixed findings make the new ones "wait for the review's answer", remind the review with no message text, and turn red at once. *(S · bug)* Errors record 991e73be23d4 (2026-10-08 13:48:12, warning, reported by the review session pr-watch-…-90): "… PR 90: Message brought to the review window says the dev session's message on f1, f2, f3 waits since 09:33 UTC, but the message text itself is not included, and neither 90.json nor localreview.py read shows it; the review cannot answer what it never saw. 09:33 UTC is also before the revie…", https://github.….com/…-…/…-svc-…/pull/90. What happened (talk.json and actions.log, …#90): at 09:33:28 your session replied on f1 and on f2, f3, f4 (old findings, all fixed by 13:27:47, "Fixed: f1, f8"); at 13:47:21 a title-and-description pass at 754590f gave three new findings, again f1, f2, f3; at 13:47:26 the clock logged "reminded the review of f2, f3 and f1 (no answer in 10 min)" and "stuck, the review has not answered f2, f3 and f1" five seconds after they were made, and sent the nudge "f2, f3 and f1: the dev session's message wait for your answer since 09:33 (UTC). Answer it with the reply command, as before." The review answered each "Your message did not reach me. Please send it again", and those replies went to your session as noise. Where: waiting() in bin/thread/record.py keys the last reply per finding id over the whole log; open_now() and tick() in bin/answerclock.py keep the ids open now, so a reused id brings old replies back; REMIND_REVIEW carries no message text. Fix: a reply counts as waiting only for the finding it was about (a reply older than the result that made the finding open now, or than the finding's own first telling, is not owed on it); the nudge to the review quotes the waiting message (or says where to read it). Tests: replies on f1–f3, those fixed, then a new pass gives new f1–f3: nothing is owed, no nudge, no red; a reply on the new f1 left unanswered 10 min is nudged with its text.

8. **The card's session line says a closing time already past while the review's window waits to answer your session.** *(S · bug)* Found by the build of "A review's window never closes while it owes your session an answer" (2026-10-08): since that build, a finished private review's window that owes your session an answer stays open past `stay_open_minutes`, but its card's session line (dashboard/ui/sessionline/, `closesAt` from bin/background.py and dashboard/sessionsheet.py) still says "review done · open for questions until 10:30" at 12:00. Fix: while the window owes an answer (bin/reviewowes.py, sessionend.owes()), the line says "review done · open until it answers your session", and the Sessions sheet's row says the same instead of a time. Tests: a held window's card line and Sessions row name no past time; one that owes nothing keeps its time.

9. **test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme fails on v1.117.2.** *(S · bug)* Found by the tests job, the full suite on release v1.117.2 (2026-10-08 17:33), and it fails alone too. First error: AssertionError: Lists differ: ["rules · the mockup's rule…. Alone: `tests/run.sh test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

10. **A background review may not read a public spec page with WebFetch, so it cannot quote the rule it cites.** The review's list has no WebFetch, so a review that wanted the OpenAPI page's exact words was refused and posted its finding from memory, asking the author to confirm. *(S · bug)* Errors record a4d83c6e8301 (2026-10-08 14:37:43, warning, background reviews): "Background review of auth #225: a step was refused: WebFetch" (https://github.….com/…-…/…-auth/pull/225). The session was the review of auth #225 (session 40a92243-ccbb-4722-a97b-c9dd913aaee1, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-auth-225/40a92243-ccbb-4722-a97b-c9dd913aaee1.jsonl). At 14:35:22 it called WebFetch on https://swagger.io/docs/specification/v3_0/describing-parameters/ ("Quote exactly what this page says about header parameters named Accept, Content-Type or Authorization in OpenAPI 3.0, and what to use instead"); Claude Code answered "Permission to use WebFetch has been denied because Claude Code is running in don't ask mode". It said "Can't fetch the web from here, so I'll rest the finding on the OpenAPI spec text and ask the author to confirm in Swagger UI", and posted one comment (use a bearer security scheme instead of an Authorization header parameter). The record's detail is only the tool name, not the URL, so Errors cannot show what was looked up. Where: allowed_tools() in bin/background.py (Skill, Read, Grep, Glob, gh, git, its scripts; no WebFetch) and the review PROMPT there (says nothing about the web); refused_steps() in bin/sessionfile.py, which names a non-Bash step by its file_path or path only, so a WebFetch is the bare tool name. Fix, per DECISIONS "A background session's allowed list stays tight": either the exact spellings for the few public spec sites a review cites (WebFetch(domain:swagger.io), WebFetch(domain:spec.openapis.org)), or the prompt says plainly the web is off and a spec rule is cited by its section, so the session does not try; and refused_steps() names a WebFetch by its url and a WebSearch by its query. Test: allowed_tools() covers a WebFetch of the swagger.io page above and refuses another domain, or the prompt names the rule; a refused WebFetch's record detail carries its URL; no Errors record for it.

11. **A My PRs card says which check still runs and since when.** *(S · bug)* The maintainer (2026-10-08): "the PR I
    have is not showing the CI status, all looks green and auto merge is on, but not merged". … #89: its
    required `test` ran 17:24–17:39 and the card showed nothing; only Merge's muted "waits for checks" hinted at it.
    The card's ci keeps only a count of running checks ({"running": 1}). Build: keep each running check's name, its
    start (startedAt) and whether it is required. While a required check runs on a PR of yours, the card's state
    words say "Waits for test" (two or more: "Waits for 2 checks", the names under it), the second line "running
    since 17:24", plus "· then Merge merges it" with Merge on and nothing else open, else "· approved" when approved;
    a blue mark (something moves, nobody acts). Opened: the sentence "Merge merges it when test passes" and one line
    per running check: its name, "running since 17:24", "required", "<n> other checks passed", and Details on GitHub
    (the check's page). Merge's line names it: "waits for test (running since 17:24)". A check that is not required
    and still runs changes nothing (Merge does not wait for it). A failed check shows as today. Today's card gets the
    same words (the line under its title and the merge line) until look A ships; look A's rows follow the mockup.
    Docs and the tour say it. Tests: one required check running gives the words and the merge line; two name both; a
    running check that is not required changes nothing; Merge on and off; a failed one shows as today.
    Confirmed: "yes" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/ci-running/ci-running.png).

12. **A skill clash right after an update runs the new skilltalk against the old messenger, and fails after the message went.** pr-watchd runs check_for_update(), which swaps the code, and then imports skilltalk in the same process, so the new skilltalk.py meets the messenger module loaded before the swap. *(S · bug)*
    Errors record 062031f6deb1 (2026-10-08 18:35, warning, updates): "Skill jira-ticket: kept both versions of SKILL.md", yours /Users/…/tickets/.pr-watch/skills/jira-ticket/SKILL.md, the update's SKILL.md.new; no link. The record itself is the expected line (DECISIONS "The installed skills are your copy"), and the clash settled at 18:36. The defect is in actions.log next to it: at 15:35:11Z v1.118.0 -> v1.118.1 swapped the app (this release added messenger.MISSED and its use in skilltalk.py, commit a75005b4); at 15:35:27Z "skill clash jira-ticket/SKILL.md@d6053501c3a8 not followed: module 'messenger' has no attribute 'MISSED'". The message had already gone (the channel file channels/SKILL-jira-ticket-SKILL.md-d6053501c3a8.md has it and the session's SETTLED), so the step failed after send() and before it recorded the ask: the clash was not marked asked, and a session that answered slower could have been asked a second time. Same kind, 2026-10-06 21:21 and 22:01: "background failed: No module named 'channeljoin'" / "'talkcarry'" right after updates (check whether the same path).
    Where: the end of the start in bin/pr-watchd.py (check_for_update() at about line 502, then `import skilltalk` and skilltalk.follow(CONFIG)); messenger is imported earlier in that process. Fix: after an update that swapped the code, this process runs no more steps: it ends (or re-execs, as Check now does with os.execv) and the next start runs skilltalk.follow on the new code throughout. Test: a start whose check_for_update() swaps the code does not call skilltalk.follow in that process; the next start does; a start with no update still follows the clash.

13. **A step a private pass is told not to use, such as git grep, is filed in Errors as a gap in its list.** git grep is kept off a private pass's list on purpose and the prompt points to the Grep tool, yet each try is a warning that says the list lacks the step and to send it to whoever keeps pr-watch. *(S · bug)* Errors records d47fc566c3f9 and 449b705bec80 (2026-10-08 16:18:09, warning, background reviews, https://github.….com/…-…/…-trading/pull/192): "Background review of trading #192: a step was refused: git grep -n -A1 -E "DATASET_(FUTURE_MAPPINGS|UNCHANGED_FUTURE_MAPPINGS|ENDED_AND_LIVE_COMPETITION_MAPPINGS) =" ce76410f0… -- src/test" and "… a step was refused: grep -n -i -E "authoritative|scope|mappings|usage|competitionCount|future|later" <tickets_dir>/…-trading/API-39/API-4424/API-4424.xml"; fix hint REFUSED_HINT ("pr-watch's list of what a background review may run lacks this step: Copy details and send it to whoever keeps your pr-watch"). The session was the private text pass on your own PR trading #192 ("Check the title and description of your own PR 192 … in private mode", session d3d46f0a-b6c8-4d74-a8da-6cff35703523, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-trading-192-d3d46f0a/d3d46f0a-b6c8-4d74-a8da-6cff35703523.jsonl). Its prompt said "not git grep: the Grep tool, or git show <commit>:<path>" and "reading files"; both calls had their " — to <why>"; Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". Within seconds it read the ticket with Read and the datasets with git show, so nothing was lost. Nothing is missing from the list: git grep stays off because its -O<pager> runs a command (bin/gitreads.py's READS comment, commit 39a6a724), and a Bash grep of a file outside the pass folder is what the Grep tool does. The wrong part is the record: a warning (so the runner's errors loop takes it for triage) whose hint asks to add the step. The "Background review of" label on a text pass is "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.", not this item. Where: refused() in bin/background.py (every refused step is a warning with REFUSED_HINT), sessionfile.refused_steps(), and the private PROMPT in bin/selfreview.py (names git grep, not a Bash grep of the ticket or record files). Fix, per DECISIONS "A background session's allowed list stays tight" (the list does not grow): refused() tells a step kept off on purpose (git grep; a plain grep, cat, ls or find where the Read, Grep and Glob tools do the same) from a gap, and files it as info with a true hint ("off on purpose: the prompt names the Grep tool; nothing to add"), so Errors still shows it but no one is asked to change the list; the private prompt says "grep: the Grep tool, also for the ticket and the record files". Test: refused() on a log with a refused git grep and a refused Bash grep writes info records with the new hint; a refused step that is a real gap (e.g. gh run list in a private pass) stays a warning with REFUSED_HINT; the private prompt names the Grep tool for grep.

14. **post-replies can post a reply twice: it trusts the last read, not GitHub, for a reply of yours already there.** After Auto-push's push, pr-watch told your session to post its drafted replies though the session had already replied on GitHub, and post-replies would have posted them again because it checks only the last check's read. *(S · bug)* Errors record 5ea7a4e805ed (2026-10-08 16:30:05Z, warning, reported by API-4424-trading, https://github.….com/…-…/…-trading/pull/192): "trading PR 192: Asked to run post-replies for c14681 after the replies were already on GitHub (r14682 under c14681, r14683 under c14680); running it would have posted them twice. post-replies should check GitHub for an existing reply first." Nothing was posted twice: the session did not run it. actions.log: 16:26:34Z the push offer ("… Any PR comment follows your own rules"); 16:29:25Z "your session pushed 7bf0499 as Auto-push told it: fixes c14681; it is told to post its replies to c14681"; 16:29:45Z the message "Now post the replies you drafted …" sent. The session replied by its own rules (words.THREADS: "After the push, reply to each comment that has no reply of yours on GitHub yet") between its push and pr-watch's message, so the cached read still showed the threads unanswered. Where: bin/teamcomments/post.py post() (refuses only on thread.get("answered") from the last read), bin/postreplies.py run() (teamcomments.replies() from said.json), bin/pushseen.py seen() (asks for post-replies without a fresh read). Fix: before the write, post() reads the thread fresh from GitHub (one GraphQL read of its comments) and posts nothing when a reply of yours is newer than the teammate's last comment, marking it answered and saying "a reply of yours is there already"; pushseen's message names only the threads still without a reply of yours at that read. Test: post-replies on a thread whose cached read says unanswered but GitHub has your reply posts nothing and says so; a thread with no reply still posts once; Post on the card takes the same check.

15. **A PR found at a repo's first look says its review starts at the next push, not "review: auto".** *(S · bug)* The
    maintainer (2026-10-08), after adding a repo whose two open PRs a rule gives Comments only: "with ... disabled
    autoreview, why it is not starting, if higher overrides?". The rules were right (a new push gets an automatic
    Comments only review); the first look at a newly watched repo reviews nothing by itself (events.log: "review:
    notify only (first look)"), but the card said "review: auto". Build: a PR whose last event is the first look, with
    no push since, says "review: from the next push (repo just added)" where it said "review: auto", and its Review now
    stays as it is. Once a push or a new event comes, the card says what the rules say, as today. Tests: a first-look
    PR's card line; after a push the line follows the rules; Review now on a first-look PR still starts a pass.
    Confirmed: "ok" (2026-10-08, to: "the card says 'review: from the next push (repo just added) · Review now starts it'").

16. **localreview.py read skips a folder whose branch holds your session's fix but has another branch checked out, and reads a stale folder as "no change".** When your session commits its fix on the PR's branch in your clone and that clone then moves to another branch, the review reads PR Watch's own dev worktree, still at the head reviewed, says "no change" and must trust your session's word. *(S · bug)* Errors record 474174b61011 (2026-10-08 16:50, warning, reported by the review session pr-watch-trading-193, https://github.….com/…-…/…-trading/pull/193): "localreview.py read trading 193 reads .dev/trading-193 and says 'no change', but the branch session committed its fix dc87fa8 on feature/API-4673 in ~/Workspace/…-trading (now checked out on feature/API-4672). The review could not read the local fix and had to trust the diff". What happened: talk.json trading#193 "folders" is [your clone ~/Workspace/…-trading, <state_dir>/checkouts/.dev/trading-193]; the clone's refs/heads/feature/API-4673 is dc87fa8 (an amend of 617e8bb on 5abb8b5) but its worktree is on feature/API-4672, so checkout() in bin/localreview.py dropped it ("is on feature/API-4672, not on the PR's …"); .dev/trading-193 is on feature/API-4673 at 617e8bb, clean, so read() printed "no change against the head reviewed"; actions.log 16:49:56 "I mark it once I can read dc87fa8; it is not in .dev/trading-193". Where: checkout() and read() in bin/localreview.py (folders() order, the branch check via devsession.branch_of()). Fix: in each known folder, a local branch of the PR's name whose tip is not the head reviewed is the work: read it with `git diff <head> refs/heads/<branch>` (committed work only) when that branch is not checked out there, and prefer a folder whose branch moved over one still at the head; when no folder has the work, say which folders were looked at and where each branch sits, never a bare "no change". Test: a clone with the branch amended but another branch checked out, plus a clean worktree at the head: read returns the amended diff and its patch id; only the clean worktree: "no change" names it.

17. **Settings' Groups show each group's whole name, not its first 70 px.** *(S · bug)* The maintainer (2026-10-08),
    a screenshot of Settings › Repos & rules › Groups: "…-dotnet" and "…-java" show as "…-d" and
    "…-ja". The name is an input with `width: 70px; min-width: 70px; field-sizing: content`
    (dashboard/ui/rulegroups/rulegroups.css): an explicit width wins over field-sizing in every engine, and the app's
    WebKit view may not support field-sizing at all. Build: the names take one column as wide as the longest name
    (at least 70 px, at most about a third of the row; past that, an ellipsis and the whole name on hover), set from
    the names themselves (no field-sizing), and it follows a rename as you type; the member line and the opened member
    list start at that column. Tests: a 14-letter name shows whole; the longest name sets the column for all; a long
    rename widens it; a name past the limit ends in an ellipsis with the whole name on hover.

18. **A rule's word pickers open their list as wide as the widest name in it.** *(S · bug)* The maintainer (2026-10-08),
    on Settings › Repos & rules: "also dropdowns for the rules cut off names, should be to the width of the widest
    name". A rule reads as a sentence whose words are pickers (dashboard/ui/wordpick/): a typed word (a login or a
    group, "PRs by ___") is an input as wide as the word it shows ("anyone"), with a datalist taken on focus, and the
    app's WebKit sizes that list to the input, so longer logins and group names are cut. Build: while a picker is open
    or being typed in, its box, and so its list, is as wide as its widest choice (measured in the page's font, capped
    at the row's width); closed, the sentence shows the word as today. The same for the select pickers (repo, level,
    approval) wherever their menu comes out narrower than a choice. Tests: a picker with a 22-letter login opens a list
    that shows it whole; closed, the word keeps its width; a phone-width row caps the list at the row.

19. **test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small fails on v1.120.5.** *(S · bug)* Found by the tests job, the full suite on release v1.120.5 (2026-10-08 21:06), and it fails alone too. First error: AssertionError: 'bin/devtell.py' not found in {'app/PRWatch.swift': 1…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

20. **A new finding can take the id of a fixed one, and the fixed one's talk shows under it.** *(S · bug)* Found by the review of "The review cannot answer your session about a finding it has already recorded as fixed." (2026-10-09). Where: merge() in bin/selfreview.py counts the ids taken (`used`) from the earlier record's "findings" only, not its "fixed". Example: f2, the highest id, is fixed; the next pass names its new finding f2, and the replies about the old f2 in talk.json show under the new one on the card and count as its thread. bin/localreview.py already counts both lists. Fix: `used` also counts the ids in the earlier record's "fixed". Test: a record whose highest id f2 sits in "fixed", then a pass with one new finding: the new finding is f3.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Long bands fold to one-line rows by themselves.** *(M · feature)* The maintainer (2026-10-08) picked it from the
   layouts investigation (~/Workspace/pr-watch-tools/specs/layouts.md, "Unanimous" 3), then "yes" to panel 3 of the
   mockup `~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png` (right side). Builds on the one-look item (rows on one surface): after it ships. Build: Your turn and
   Ready for your approval keep their two-line rows. Reviewing, Author's turn and Quiet show one line per PR (title,
   repo #, state, time) when the band has many PRs or the window is narrow; a click opens the card. Each band folds
   at its heading (blue caret, a "Fold" link on the right; folded: the count, a short "nothing needs you" where true,
   "Show <n>") and stays as you left it across reloads. No density switch. Docs and the tour say it. Tests: a band
   over the limit shows one-line rows; Your turn never does; a fold survives a reload; a click on a one-line row
   opens its card.
   Confirmed: "yes" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png panel 3, right side).
   Pinned: after "One look across the app: each section one surface, PRs as rows, slim switches."
2. **The pulse page: a view-only page for a second screen, live.** *(M · feature)* The maintainer (2026-10-08) picked
   panel B of ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png ("B, I want main's CI"), after round 3 of the layouts
   investigation (~/Workspace/pr-watch-tools/specs/layouts.md, "Round 3"). Builds on the two items before it (the
   pulse log, main's CI) and on look A (rows on one surface). Build: the dashboard at #pulse, wide, no buttons,
   updated live by the page's stream. On top "Since 09:10: 3 new · 5 pushed · 4 reviewed · 2 merged · 1 went red"
   (since your last visit to the dashboard on this Mac; the first visit of the day counts from the working hours'
   start); each word lists its PRs. Left, Today: one row per move from the pulse log, newest first, icon, "orders
   #312 approved by you", time. Right, Repos: one line per repo, "main green · 2 open · oldest 4 h", "main red since
   14:02 · 4 open · 1 red" in red; then Waiting longest: the 3 PRs with no move for the longest, "auth #225 · author's
   turn · no move 3 d". A click on a line opens its card in the dashboard. On the phone the parts stack in one column.
   A link to it in the dashboard's header. Docs and the tour say it. Tests: each part from a fixed log and cards;
   the counts since a visit; live update on a new log line; a click opens the card; the phone's one column.
   Confirmed: "B, I want main's CI" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png panel B).
   Pinned: after "One look across the app: each section one surface, PRs as rows, slim switches."
3. **The tour runs in chapters, shows an example wherever a part is empty, and each card is one short line.** *(M · feature)*
   The maintainer (2026-10-09): "the tour needs an improvment, it jumps around, doesn't show Your turn example item,
   should go over the whole main page, and don't start me on the text in those tour cards, what are you writing
   romances? did you even use writing-std? ... those are explanation tooltips not manuals", then "the settings tour
   doesn't cover everything", "doesn't cover the whole app", and "go, queue them" to five chapters. Today (TOUR in
   dashboard/index.html) cards run 15 to 143 words; the order goes header, PR list, My PRs, review queue, Settings,
   then "More" back in the header; only Next and Merged show an example. Build the frame the next five items fill:
   TOUR becomes chapters, in this order: Main page, My PRs, Panels and menus, Settings, Menu-bar panel. Today's stops
   move into their chapter as they are, their words rewritten to the rule below. The first run (#tour after setup)
   starts chapter 1; a chapter's last card has "Next: <chapter>" and Done; its count says the chapter ("My PRs · 3 of
   7"). The Tour button in Settings' footer and the app menu's tour entry open a menu of the chapters (no pills),
   each starting its own. Any stop whose part is empty shows an example (tourExample, as Next does), never a bare
   heading. Words: a title of up to 4 words and one line of up to 15 words, plain, to skills/writing-std (screen
   text); a tooltip, not a manual. DECISIONS' "The tour follows the page" says chapters, the word limits and the
   page order. Docs say it. Tests: every stop's title is 4 words or fewer and its text 15 or fewer; inside a
   chapter, each stop's element is below, or on the same row right of, the one before (a stop inside a panel or
   menu the tour opened counts in that panel); the chapter menu starts each chapter; an empty part's stop shows an
   Example.
   Confirmed: "go, queue them" (2026-10-09, to the five chapters and the word limits, in the maintainer's session).
   Pinned: right after "The pulse page: a view-only page for a second screen, live."
4. **The tour's Main page chapter walks the whole page in reading order.** *(M · polish)* The maintainer (2026-10-09):
   "it jumps around, doesn't show Your turn example item, should go over the whole main page", then "go, queue
   them". Build: chapter 1 of the tour (the item before this one) in the page's order: the header left to right
   (the title, the status and its ring, Check now, the interval, Update when shown, the version, Support, Themes,
   Notifications, Power), the tabs (All, a repo's tab, My PRs), then the PR column top to bottom: Your turn (an
   Example card when it is empty), one card (its title opens GitHub, the right side says why it is here, its bar:
   Skip, Open on GitHub, Next), Ready for your approval (Approve), Reviewing now (its steps), Author's turn, Quiet,
   Not reviewed, Merged today; then the side column: Review queue (− and +), Repos (the Auto review switches),
   Recent (‹ and ›); last the link row (Logs, Check for updates, Activity, Sessions, Errors), each named in a line
   (the Panels and menus chapter opens them). Every part that is empty shows its Example. On a phone: the same
   order in its one column. Each card a title of up to 4 words and a line of up to 15. Tests: the order check of the
   item before passes on the sandbox page; with no PR in Your turn its stop shows an Example card; each band has
   its stop.
   Confirmed: "go, queue them" (2026-10-09, to the chapter list: header, tabs, every section top to bottom with
   examples, the card's buttons, the side column, the link row).
   Pinned: right after "The tour runs in chapters, shows an example wherever a part is empty, and each card is one short line."
5. **The tour's My PRs chapter walks a PR of yours from top to bottom.** *(S · polish)* The maintainer (2026-10-09):
   "doesn't cover the whole app", then "go, queue them". Build: chapter 2 of the tour opens the My PRs tab and
   walks, in its order: the tab and its count, one row (its state sentence first, who owns each open item), its
   steps, its findings and what each one waits for, Review now, Auto-rebase, Fix, the Merged list. You with no open
   PR: an Example row with findings. At the end the tab you were on comes back. Each card a title of up to 4 words
   and a line of up to 15. Tests: the chapter's order check passes; with no PR of yours it shows the Example row;
   the tab you started on is back after Done.
   Confirmed: "go, queue them" (2026-10-09, to: "My PRs: a row, its steps, its findings, Review now, Auto-rebase
   and Fix").
   Pinned: right after "The tour's Main page chapter walks the whole page in reading order."
6. **The tour's Panels and menus chapter opens each one, walks it and closes it.** *(M · polish)* The maintainer
   (2026-10-09): "doesn't cover the whole app", then "go, queue them". Build: chapter 3 of the tour opens, in the
   header's and the link row's order, each panel and menu, lights its parts one stop each, and closes it before the
   next: Logs, Activity, Sessions and one session's own view, Errors, Check for updates and What's new,
   Notifications, Themes, the interval menu with its working hours, Power (shown, never pressed). The tour presses
   nothing that acts: no check, no update, no shut down, no setting saved. A panel with nothing in it shows an
   Example (a session, an error, a notification). Each card a title of up to 4 words and a line of up to 15. Tests:
   each panel opens and is closed again after its stops; nothing is sent to the server but reads; the order check
   passes inside each panel.
   Confirmed: "go, queue them" (2026-10-09, to: "the tour opens each one, walks it, then closes it", the list above).
   Pinned: right after "The tour's My PRs chapter walks a PR of yours from top to bottom."
7. **The tour's Settings chapter has a stop for every setting.** *(M · polish)* The maintainer (2026-10-09): "the
   settings tour doesn't cover everything", then "go, queue them". Today Settings has one stop per section with one
   field lit (DECISIONS "The tour follows the page"), so most of about 30 settings have none. Build: chapter 4 of the
   tour opens Settings and walks every setting in the order on screen, section by section (General, Checking,
   Reviews, My PRs, Repos & rules with the rules grid, Jira & references, Updates, Claude Code, Phone, Advanced), then
   Search, the Save bar and the footer; it saves nothing and closes Settings at the end, as today. On a phone: the
   section list, then each section. Each card a title of up to 4 words (the setting's own label) and a line of up to
   15 saying what it does. DECISIONS' entry says every setting has its stop. Tests: every field Settings draws has
   a stop (a new setting without one fails); the order check passes; nothing is saved.
   Confirmed: "go, queue them" (2026-10-09, to: "every setting gets a stop, in the order shown on screen").
   Pinned: right after "The tour's Panels and menus chapter opens each one, walks it and closes it."
8. **The menu-bar panel has its own short tour.** *(S · polish)* The maintainer (2026-10-09): "doesn't cover the whole
   app", then "go, queue them". Today startTour() returns at once in the panel (PANEL). Build: chapter 5 of the
   tour, in the desktop app only: in the panel, its tiles, their lists, the header's buttons, one stop each in the
   panel's order, its card inside the panel's frame. The panel's look stays as accepted (specs/panel-accepted.png):
   the tour only lays its dim and card over it. Started from the chapter menu (the app menu's tour entry) and once
   at the panel's first open after an install. Each card a title of up to 4 words and a line of up to 15. Tests: in
   panel mode the chapter walks the tiles in order and its card stays inside the panel; it is not offered in the
   browser.
   Confirmed: "go, queue them" (2026-10-09, to: "Menu-bar panel: its own short walk, shown only in the desktop app").
   Pinned: right after "The tour's Settings chapter has a stop for every setting."
9. **Move-out: health into a plugin.** *(S · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Health (the health check, bin/claudelogin.py, presence.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

10. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Your PRs' private reviews and Auto-fix (bin/selfreview.py, selfstart.py, selfrecheck.py, selfcriteria.py, selfdescribe.py, selfcarry.py, passfound.py, behind.py, autofix.py, localreview.py, dashboard/mine.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

11. **Move-out: rebase into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Auto-rebase and conflicts (bin/rebase.py, rebasenow.py, rebasestack.py, localbranch.py, rangediff.py, pushcarry.py, conflicts.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

12. **Move-out: cards into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The cards' read of GitHub (bin/cardread.py, authors.py, ticketkey.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

13. **Move-out: settings into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Settings, rules and switches (bin/listrules.py, switchhelp.py, the settings parts of setup.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

14. **Move-out: updates into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Updates (bin/update.py, ghreleases.py, jobfiles.py, jobwait.py, skillsync.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

15. **Move-out: reviews into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The background reviews (bin/background.py, review-status.py, passloop.py, passcard.py, passmark.py, reviewsteps.py, reviewactions.py, readsnow.py, startsoon.py, switchoff.py, sessionend.py, rogue.py, sessionhistory.py, sessionmemory.py, reviewmodels.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

16. **Move-out: the watcher into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The watcher (bin/pr-watchd.py, watch-prs.py): its cycle becomes the host's check hook, its parts the features' becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

17. **Move-out: the server's routes into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/server.py: each feature's routes in its folder (routes.py), the server a router that mounts them becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

18. **Move-out: the dashboard's pages into a plugin.** *(L · feature)* The plugin architecture's next step (spec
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
