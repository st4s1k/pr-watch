## 11. Hand over

*Stage the work for the user, open and keep true the PR and Jira texts, and report what is left ranked by what is wrong.*

- **Never commit or push new work.** The user optimises imports, reviews, and pushes. Soft-reset the branch and say what is
  staged. Only push when told to. Standing exceptions: rebasing a dependent branch whose commit is unchanged when PR
  Watch does not (§7), and PR Watch's flow below.
- **Run `ticket-workflow writing check <file>` on every Jira comment before posting it.** Never name PR Watch,
  `pr-watch`, `ticket-workflow`, or AI tools or sessions (Claude, Claude Code, Antigravity, `Co-Authored-By`) in any
  Jira comment, ticket, PR description, or GitHub reply.
- **On a PR PR Watch covers, follow its flow without asking the user.** Build and stage each fix, answer the finding or
  comment with `ticket-workflow settled` (or `ticket-workflow reply` for a teammate's thread), then push the fixes, folded into the one commit with a lease, only
  after PR Watch's "push the fixes" message. Auto-push on is the user's yes, so don't ask. Right after that push run
  `ticket-workflow post-replies <repo> <pr>`, then resolve the fixed threads. A "not changed" reply waits for the
  user's Post on the card in the PR Watch window, or for the user telling you to post that reply, then in its thread. A yes to the decision behind it (open the ticket) is not a yes to posting it. **An open "your call"
  holds PR Watch's push message for the whole PR**, so put a question for the user (a new Jira ticket, a scope call)
  to them first, and push only after PR Watch's message. A push PR Watch did not ask for only moves its review, and
  `post-replies` then has nothing to post: post those replies with `ticket-workflow review reply` yourself. Rebase and retarget pushes are PR
  Watch's (§7). All of Jira stays this skill's. Why: asking permission every time makes PR Watch's automatic fix, rebase, push, and merge useless. A "your call" on a ticket request once held the push message, and the drafted replies never went up.
- **The stack pass, bottom PR first.** For each PR in the stack:
  1. Soft-reset: check out the branch, `git reset --soft <base>`. The base is `origin/main` for the bottom PR,
     otherwise the parent branch. The whole change is now staged. If `origin/main` moved past the branch's merge
     base, rebase first: a soft reset onto a newer main stages a revert of main's new commits.
  2. The user optimises imports and formats in the IDE. Then Claude checks the staged code against
     the team's code-style rules (main and test rules), fixes only what is new, and restages. **This check is Claude's
     job every time, unasked**: read every staged file in full against the rules (rule by rule), before handing the
     branch over for the IDE pass and again after it. A grep for literals is not the check.
  3. Compare with the pushed head: `git diff <pushed head>` (the staged tree, `git diff --cached <pushed head>`).
     No difference: `git reset --soft <pushed head>`; no commit, no push, CI does not rerun. Different: commit with
     the same subject, `git push --force-with-lease=<branch>:<pushed head>`, update the description's "Tests:" line,
     post a push note; if the hash changed, `git rebase --onto <new> <old> <next branch>`.
  4. Next branch: its base is now the branch just finished.
  **A stack stops at the first staged subtask.** The next branch needs the lower one committed, so hand the
  lower one over staged and draft the next subtask in the ticket folder (`draft-<KEY>/`, with a README
  saying where each file goes), not in the repo tree. Never bypass git hooks (`core.hooksPath`, `--no-verify`)
  to make a commit go through: a commit made with hooks off is audit tampering.
  **Build and test the draft before calling it done**, in a throwaway clone in the scratchpad
  (`git clone --local --no-checkout`, fetch `origin/main` and the lower subtask's stash from the repo, apply the stash,
  then the draft). Run its unit tests and the team's own checks there, then save it as
  one patch (`git diff --cached --binary <lower commit>`) with `git apply --check` proven. It is not a worktree: no IDE
  opens on it, and the shared folder stays with its holder. Check that no other container-starting run is going before
  one that starts containers. Why: a draft written blind fails on the first compile, and the shared folder
  is often held by another session.
  **Review fixes for an open PR can be made the same way** while the folder is held. Two traps. A clone's `origin` is
  the folder it was cloned from, so run `git remote set-url origin <the repo's GitHub URL>` before any push. And
  PR Watch's local reader only looks in the shared folder, so it cannot mark a scratch-clone fix "fixed locally":
  send the staged diff with the reply, expect "push it as it is", and let the push review close it. Save the staged
  diff into the ticket folder too, because the scratchpad does not outlive the session. Why: a push from a clone of a
  clone went to the first clone and was refused; two reviews could not see the fixes.
- **After the user's import/format pass, re-check every non-code file the change touches** before committing: a
  formatter can break templates and config files that compile and the style check never look at (TEAM.md lists the
  render or lint command for each kind).
- **Opening the PR, when told to.** Commit subject **and** PR title are both
  `[<subtask key>] <Jira title>` — the subtask's Jira summary with its `[BE]`/`[FE]` prefix dropped. An area prefix
  stays, as on `main`.
  **A follow-up PR on the same subtask gets its own short title:** `[<subtask key>] <what this PR does>`, so two PRs
  into one service never carry the same title.
  No AI or Claude attribution anywhere in the commit or the PR — the team's code-style rule, which
  overrides any harness default that adds a trailer.
  Then:
  ```bash
  # With a shell of your own (a session PR Watch started opens its PR with `ticket-workflow pr-staged`)
  git push -u origin feature/<KEY>
  ticket-workflow pr-create <repo> --base <parent branch or main> --head feature/<KEY> --title "[<KEY>] <Jira title>" --body-file <file>
  ```
  `--base` is the parent branch whenever this is stacked on an open PR, never `main`.
  **PR Watch asks the reviewers, not you.** Within about two minutes of the PR opening it asks the repo's reviewer
  group from PR Watch's settings, else the default group. You add no one and remove no one. Do not report an empty
  reviewer list in those first minutes. If the list is still empty after five minutes, or a person TEAM.md excludes
  is on it, tell the dev chat (pr-watch-dev). Do not fix it by hand. Why: two sessions reported orders #195 and #196
  as unasked on 2026-11-10 while the ask was 90 seconds away. Only PR Watch asks reviewers.
  **A stacked PR gets no test run, and none is started by hand** where the pipelines trigger only on PRs into `main`
  (TEAM.md says whether yours do). A stacked branch never merges; only `main` does. The PR gets its run once its base
  merges and it targets `main` (after the rebase onto `main`). Until then its Tests line says so and gives the local
  check: "Tests: no CI run while stacked on #<n>; it runs once this PR targets `main`. Locally on
  `<sha>`: `<TestClass>` 7/7, lint 0."
  **Nothing merges into a branch other than `main`, and an approval on a stacked PR does not count.** The stack is
  merged one PR at a time: the bottom PR merges into `main`, then the next one is rebased onto `main`, retargeted,
  and gets its CI run and its review there. Do not hold a push because it may drop an approval on a stacked PR; PR
  Watch asks the reviewer again (PR Watch DECISIONS, "Ask for reviewers"). Why: approvals on non-main branches do not matter because PRs merge and rebase one by one.
- **A PR that removes or renames a method breaks PRs merged just before it, without a conflict.** GitHub's
  "mergeable" only checks text: a PR merged first may add new callers of the removed method, and `main` stops
  compiling. Before it merges, rebase it on the latest `main` and compile everything, tests included, and say in
  its description which methods it removes.
- **A merge to `main` may be a deploy to dev** (TEAM.md says how your pipeline deploys). Then an ordering note never
  says "deploy after X", because nobody deploys separately. A flow blocker (see step 5) is a heads-up line saying what
  dev does until the other service catches up, never "Do not merge".
- **A story's text that no longer matches what was built by agreement gets a Jira comment, not an edit.**
  The story belongs to whoever wrote it; our own subtask texts we update. Put it in the status comment's
  "Differs from the ticket" section (next rule), not in a comment of its own.
- **The story gets one status comment, always in the same shape, kept up to date.** Post it once the first PR of
  the story is open, then edit that same comment after each change (a PR opens or merges, a blocker clears); never
  add a second one. PR Watch does this for its own tickets: it keeps the rows and Waiting on true. Write it from [JIRA-UPDATE-TEMPLATE.md](JIRA-UPDATE-TEMPLATE.md) to `JIRA-COMMENT.md` in the
  story folder. The sections are always in this order: Summary, Pull requests (a table), Differs from the ticket,
  Not changed, Waiting on, For QA. Leave out "Differs from the ticket", "Not changed" and "Waiting on" when there is
  nothing to put there. "For QA" is always there, saying "No" with the reason when nothing can be tested.
  **Every AC built differently from its Jira text goes under "Differs from the ticket" without asking**: what the AC
  says, what was built, and why its goal still holds or who agreed. Never mention PR Watch, `pr-watch`,
  `ticket-workflow`, or any AI tool or session in the status comment or in any Jira or GitHub write. Post it with
  `ticket-workflow jira comment <STORY> JIRA-COMMENT.md`, then edit it with `--update <comment id>`. Keep the id
  in `WORK.md`, and open the comment in the browser. A Jira file is Markdown: `ticket-workflow jira` refuses Jira wiki markup (`# ` lists, `{{code}}`, `[text|url]`) and names the Markdown to write. A task with no story is its own story here.
  **PR links come from `ticket-workflow read pr <repo> <n>`, never typed.** A typed link to the wrong host leads
  nowhere (TEAM.md names the team's GitHub host).
  **QA can use whatever TEAM.md lists** (the HTTP API, the database, the message topics). Every step is a call ready to
  send (method, path, header, body), a query that runs as given, or a topic, key and the records expected in order.
  Check the table and column names against the code, and add whatever setup a query needs (TEAM.md lists it). A query you put in the status comment is run once in the team's database console before it is posted: post it only when it ran as written and returned the values you name. In a session PR Watch started that cannot reach the console, post the query with the mark "Not run in dev", as prw-pr-implement says. Each
  Expected line names its AC and shows real values. Whatever none of these show goes under "Not visible to QA", with
  the automated test that checks it. A case that needs a write QA cannot make goes there too, with the automated test that covers it. TEAM.md says what QA can write; a read-only database is the usual case. Why: a note gave a case whose rows only a write could set up, and the tester had to ask the developer for test data.
  "When" names the merge that puts it in dev and any other team's ticket a step
  still needs. A message that is deleted right after it is sent is checked on its topic, not in the database.
  **Every id a step uses says where it comes from**, and a step that must hit the same thing again says so ("the same
  id"). **Bodies are complete**: every selection of the call, the first call and the correction both written out; a
  shortened body can send QA's call to another record. **Expected gives the API values QA reads too**, not only the
  query.
- **Subtasks close as their PRs merge; the story goes to Ready to Test with the comment for QA.** A subtask whose
  PRs all merged moves to the closed status (`ticket-workflow jira transition <KEY> <move> --words <file>`, the file with the status comment's changed sections, or
  `--words none`; TEAM.md names the status and its move), unasked, with a short comment first saying why it is done: what merged, what it delivered, where it is (dev
  deploy running, in dev, a release). The story is never closed: once its last PR merged and the dev deploy succeeded,
  move it through the statuses TEAM.md names, to the one QA picks up, yourself (print the moves first), with the status
  comment's For QA section up to date: that is the comment for QA. A ticket whose For QA says "Can QA test it: No"
  goes to the closed status (TEAM.md names its move), never to Ready to Test. Say the story's status in the reply.
  In a session PR Watch started, PR Watch makes these moves and the session writes no close comment.
- **A merged PR's branch is deleted, unasked, in the same step.** `git fetch -p`, then for the PR's branch:
  `git cherry -v main <branch>` must print only `-` lines (squash merges need this; `git branch -d` refuses them),
  not checked out in any `git worktree list` entry, then `git branch -D <branch>` and say its old sha in the reply.
  GitHub deletes the remote branch on merge; delete it with `git push origin --delete` only when it is still there.
  Why: a merged PR once left its local branch behind, and the maintainer asked to clean up merged branches automatically.
- **Private review findings live on the My PRs page; the session hears them only when told.** After a push, PR
  Watch's private pass files its findings on the card. It sends them to the session on the PR's branch only with that PR's Auto-fix on, or
  when the person presses Send to my session. Answer a finding with `ticket-workflow settled <repo> <pr> <id> <outcome> "<why>"`.
  Before saying a PR's review is clear, read its open items (`ticket-workflow open <repo> <pr>`): a later pass may have
  filed a new finding after you replied "fixed".
  Before saying a reply is stuck, or posting one, read `ticket-workflow waiting <repo> <pr>`: it says which replies are
  written, due, posted (and when) or unsure, and what push or note is staged. Why: a reply posted at 15:08 was called
  stuck at 15:20 and 15:48 because no word said "posted".
- **With a PR's Auto-push on, PR Watch pushes the staged fixes.** The user turned that switch on so the settled fixes
  go up without them. Stage them and say so with `ticket-workflow fixes-staged <repo> <pr> [--note <file>]`: PR Watch
  folds them into the PR's one commit, pushes with a lease and posts the push note and the replies. Never push them
  yourself. With Auto-push off, the push waits for the user as any other.
  Why: a PR once sat with fixes staged and settled while Auto-fix, Auto-push, and Auto-merge were on, surprising the maintainer who expected automatic resolution. On 2026-10-27, the maintainer confirmed PR Watch pushes fixes.
- **Every push to an open PR gets a PR comment: what changed and why.** Name the commit, then one numbered line
  per change, led by the problem it fixes, then what was run. Post it in the same step as the push, not when asked.
- **A follow-up PR on a merged subtask opens with why it exists.** Name the earlier PR that merged, then what
  was decided after it, by whom and when (Slack, Jira), in two or three plain sentences. Without it a reviewer sees
  the same ticket key twice and can't tell what changed.
- **The description stays true after every push.** A review fix that changes behaviour adds its numbered line
  to the description's list, not only a PR comment; a "merge X first" note is rewritten the moment X merges, or a
  reader holds the PR for nothing.
  The "Tests:" line names the commit it ran on, or links the CI test run; a local count from before later pushes
  is out of date. A run that is still going is written "running, result to follow" and then filled in (green with the
  count, or red with where) the moment it ends. Never set a build from an older head next to the new one: it reads as
  covering commits that added tests since. A numbered item says only what this PR changes; something kept as it was
  starts with "Unchanged:", or a reviewer looks for code that isn't there.
  Anything that depends on another open PR says it is open and that both must merge ("#<n> (still open) adds
  the alert; it can fire once both #<n> and this PR are merged"), never "starts firing once this merges".
  When the Tests line cites older commits, say why the head needs no rerun (what the later commits touch).
  "Same change" holds only when range-diff marks every commit `=`: a local count from before an amend (even a
  one-word fix) or a rebase over another PR's newer commit goes, and the CI run on the head stands alone.
  A claim that a test fails without the change ("fails with main's config") must be one the committed test can show:
  a test that needs a bean the old code lacks cannot even start there.
  "Tests:" is a list: each test by `Class.method` with the numbered items or AC it backs, then the CI run line last.
  A run alone tells the reader nothing about which test proves what.
  **When a PR the story depends on merges, fix every open PR of the story in the same step, not only the one in
  hand.** Read each open PR's body, one command per PR: `ticket-workflow read pr <repo> <n>`. Look in each for the
  merged PR's number and for "still open", "publishes when", "merge … first".
  The Jira status comment is part of the same sweep.
- **The description is minimal, blunt and stupidly clear.** Follow `writing-std`: short words,
  short sentences, numbered items, each one led by its conclusion as a flat fact. It is read by
  people who were not in the session and may not be native English speakers, and a long body means
  the one line that matters — usually "do not deploy this yet" — gets skipped. Cut anything that
  does not change what the reader does: no narrative of what was investigated, no list of every
  file touched, no restating the diff. The mechanism lives in `WORK.md`, not in the body.
  What earns a place: what it adds in one line, the base branch if it is not `main`, anything that
  will go wrong if someone merges or deploys it in the wrong order, why CI is red if it is, and the
  test result in one line.
- **Commentary goes in the description, measurements go in one comment.** Everything posts from your
  account, so commentary on a PR you authored reads as leaving notes for yourself. What changed,
  why, what they must decide and follow-ups all belong in the body (`ticket-workflow pr-edit <repo#number> --body-file <file>`).
  Timings, CI job durations and per-class tables go in a single **"Measurements"** comment naming the
  commit they refer to — they are evidence for one commit, and keeping them out of the body stops the
  description churning on every re-measurement. Update that one comment rather than adding more.
  Move any other posted commentary into the description and delete it:
  `ticket-workflow comment-delete <repo> <id>`.
- **Keep the description true after every push.** Re-read the body and fix anything it now states
  wrongly — a description that describes the previous commit is worse than a short one. Numbers
  measured before a later commit must be re-measured or removed, not left standing.
- Update `WORK.md`: tick what is done, move what is left, record decisions taken, each with the link to where it
  was taken.
- When your user decides something about the story in this chat, keep it on the story at once with
  `ticket-workflow decision <KEY> "<decision>"`, with `--link <url>` when it was decided somewhere else. PR Watch's fix and review
  sessions read the story's decisions, but never see this chat. Why: on 2026-11-12 a story's pick ("no jq, the
  integrity test in LocalStack") lived only in its chat, and the fix session pushed a PR against it.
- **A decision someone took is cited with a link to it, never with a name and a date alone.** In a PR description,
  a PR or Jira comment, a ticket text: "the architect decided in [this Slack thread](…)", not "the architect decided on <date>".
  Link the thread, or the one message when the thread is long. When the notes have no link for it, ask the user
  for the link before writing the line, and do not post the text without it. Record the link in `WORK.md` next to
  the decision the moment it arrives. On every sweep, a posted line that cites a decision with no link gets one.
  Why: a name and a date cannot be checked later. A reader cannot find the message, and the line becomes our word
  against someone's memory.
- Report: what changed, test counts, what is still blocked and on whom.
- **Triage what is left, do not just list it.** The goal is delivery, not perfection. Say which of
  the remainder means the work is **wrong** — a business rule missed, an ADR or data-model conflict,
  an operational consequence, or an AC the subtask claimed to prove and does not — and which is a
  follow-up for the story. Never report that the build passes or that nothing stops a merge; that is
  already visible and says nothing. An unranked list of everything imperfect reads as "not done" and
  stalls the hand-over. Same split the `pr-review` skill applies to review findings (section 4.5).

### The sweep: comments and descriptions, GitHub and Jira, every time something moves

Comments and descriptions on the PRs and on the tickets are part of the delivery, not an afterthought: review comments
left unanswered for hours, and replies that overclaim, both cost a reviewer's trust. Run the whole sweep, unasked, on
each of these: work on the story resumes; a push to any PR of the story; a PR of the story opens or merges; a review
lands (GitHub or PR Watch); a blocker's ticket or PR moves; before reporting a PR as "waiting for approval" or the
story as done; and when asked to "update Jira" or "check the comments".

**GitHub, every PR of the story that is open or merged since the last sweep:**
1. **Others' comments.** Read inline threads, reviews and PR comments:
   `ticket-workflow read comments <repo> <n>` and `ticket-workflow read pr <repo> <n>`. Every thread
   someone else opened ends with an answer from us: after the fix is pushed, reply in the thread
   (`ticket-workflow review reply <repo> <n> <thread-id> <file>`) with what changed, or why not. A comment
   an earlier change already settled gets a reply naming that change. Then **resolve the threads that are fixed**
   (GraphQL `resolveReviewThread`; thread ids from `reviewThreads`). **Keep open** every thread we disagree with
   (e.g. a name kept against the ask) or that waits on something (a follow-up ticket), so it stays visible; a
   waiting thread gets a reply saying what it waits on.
2. **Our own replies and push notes.** Check each claim against the code at the head. "X covers it" names the test
   that does, and only if that test really fails without the line. Not answered yet: edit it in place
   (`ticket-workflow comment-edit <repo> <id> --body-file <file> --inline`); answered: add a short reply that corrects it.
3. **The description**, by the rules above: the Tests list with the CI result filled in, every numbered item true at
   the head, no "still open" or "merge X first" left after X merged. Every decision the change rests on is linked to
   its Slack thread as a named link ("[owner thread](…)"), only the threads relevant to that PR's change, and PRs of
   one change in other repos link each other. This holds for the PRs other sessions open for us too: tell them which
   thread belongs in which PR.
4. **PR Watch's private review findings** for the PR (rule above), and the one Measurements comment if there is one.

**Jira, the story and every subtask, fetched fresh** (`ticket-workflow jira fetch <KEY> <out>`, never the folder's
XML, which can be hours old):
1. **Status and assignee.** A ticket with an open PR is in the team's "pending" status (TEAM.md names it); a subtask
   whose PRs all merged is closed. A mismatch is said in one line and moved on the user's word (`jira-ticket` §4c:
   moves only when they ask).
2. **Others' comments** (QA, product owner, architect). Each gets a reply, never an edit of theirs:
   `ticket-workflow jira comment <KEY> <file> --reply-to <id>` (`jira-ticket` §4b). Re-check every claim in it first.
3. **The status comment** (rule above): PR table states, "Waiting on" (re-fetch each blocker's status), "When", "For
   QA". PR Watch does this for its own tickets. Edit it with `--update <id>`. "In dev" only once the deploy run on `main` for the merge commit has
   succeeded (TEAM.md names the workflow; `ticket-workflow read runs <repo> --branch main --workflow <name>`); until then "Merged, dev
   deploy running".
4. **Our other comments** (one per follow-up PR on a closed subtask, `jira-ticket` §4c). Reread each; one that is out
   of date is edited in place (`--update <id>`), unless a reader has reacted to it: that one stays as it is and gets
   a short threaded reply under it (`--reply-to <its id>`) saying what changed (`jira-ticket` §4b). When several of
   ours moved together, one plain comment covers them all, each named by a link to it ("Both follow-ups are merged
   and in dev: [#<n>](…?focusedCommentId=<id>), [#<m>](…<id>)").
5. **Descriptions.** A subtask we wrote is kept true to what was built: edit its Jira text ourselves with
   `ticket-workflow jira description <KEY> put <file>` (`jira-ticket` §4d: change only the blocks that must change, keep the backup),
   and keep its ticket file (`<KEY>.md`) in step. The story belongs to its author: a difference goes in the status
   comment's "Differs from the ticket", never an edit (rule above).
6. **QA reads one message: the status comment's For QA.** When changes land on a story QA already has (follow-ups,
   new ACs), add them to that section as scenarios, never as a comment of their own: QA steps spread over several
   comments get missed. A table (scenario, AC, PR), the calls and the query once, then per scenario numbered steps
   with real values and an Expected line per step, and "Not visible to QA" naming the test for each effect QA cannot see.
   "When" says what is in dev now and what waits for which merge; update it when that merge lands. Same QA rules as
   above (verify every endpoint and column in the owning repo). The follow-up notes (one per
   follow-up PR, step 4) keep their decision text but carry no QA steps.

**Record and report.** One `WORK.md` line: when, what changed, the comment ids. Then one line per PR and per ticket:
changed, nothing to change, or waiting on whom.

### When someone asks how much work something is

Never quote a number before these checks:
1. **Split it into pieces a subtask would be**, one line each, per repo.
2. **Compare each piece with a similar Jira subtask**: its original estimate and time spent
   (`timeoriginalestimate`, `timespent`, `aggregatetimeoriginalestimate` through the REST search).
   Name the ticket you compared with.
3. **Read what the consumer does today** in its own repo. The expensive surprises live there: a consumer that
   silently drops a second message turns a small change into a large one.
4. **Pick the comparison closest in shape, and prefer our own recent actuals.** A full end-to-end suite
   is not a one-change test subtask; a comparable that is still in progress is a floor, not an estimate.

Sizes of a day or more are written as days with the hours after them: `1d (8h)`, `1.5d (12h)`, `about 4d (30h)`;
under a day stay in hours (`6h`).

5. **Work Claude will do is sized from measured time, not from Jira.** Jira comparables are a human
   developer's hours. For our own pieces, measure recent subtasks from "you do it" to the PR (the session
   transcript has the timestamps) and give that, with the team-scale number beside it when others need
   to compare. A suite a developer would size in days can take Claude about an hour.
6. **Size every option, "do nothing" included, from today's code.** Trace it to the message the
   consumer gets. An option sized at zero can turn out to lose data the consumer never sees.

Other teams' pieces are "not ours to size": give the range of their similar tickets and say so.
Put it in a file (`<THING>-ESTIMATE.md`: the case, a table of pieces with hours and comparisons, what
makes it bigger than it looks, our recommendation). A guess dropped into a Slack draft can be off by a factor of
several once checked.

### After a correction or a review round: learn, in the same turn

Every correction from the user and every review comment we accept is checked for a **general rule**
before the work moves on. Ask: would this bite again in another ticket, another service, another
reviewer's PR? If yes, write it into the skill that governs that kind of work, with the reason:

| The lesson is about | Skill |
|---|---|
| main code: layering, naming, money, singletons, ports | the team's code-style skill |
| test code | the team's code-style skill (its test rules) |
| running checks, reading build output | the team's verify skill |
| delivering a ticket: branches, hand-over, commits, PRs | this skill |
| the team's own facts: repos, people, statuses, the dev environment | `TEAM.md` |
| messages to people: architect, Slack, Jira comments | `writing-std` |
| ticket text | `write-ticket` |
| reviewing someone else's PR | `pr-review` |

Then say in the reply which skill changed and how, so the user can veto it. A fix without the rule means the
same comment comes back on the next PR. `pr-review`, `writing-std`, `jira-ticket` and
`check-reference` ship with PR Watch; the app keeps edits made to them, so edit them the same way.

---
