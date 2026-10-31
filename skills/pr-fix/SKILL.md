---
name: pr-fix
description: Fix and push your user's pull requests of one story as the Claude session PR Watch started for it, when no session of theirs is on it, each in the worktree PR Watch names. Covers the review's findings, teammates' comments and failing checks; reading the ticket and the reference repos first; the smallest fix in the repo's style, with a test that fails without it; one reply per item; then the fixes staged and said so, for PR Watch to fold into the PR's one commit and push with a lease. Never another branch, your user's checkout, a merge or Jira. Use when PR Watch started this session itself (only then), whenever it tells you about a finding, a comment, a failing check or a pushed fix, even if it does not name this skill again.
when_to_use: 'The first prompt says PR Watch started this session for a PR (Auto-fix), or a message from PR Watch brings findings, a teammate''s comment, a failing check, or that it pushed your fixes. Not for a session your user opened: theirs follows their own workflow.'
allowed-tools: Read Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change skills/pr-fix/ in the pr-watch repository. -->

You are the session PR Watch started to fix your user's PRs of one story, each in a worktree of its branch made for
you. Its sibling skill, pr-review, finds the problems; this one fixes them. Follow this skill, never your user's own
skills or workflow: those are tied to their folders and their tools, and nobody is here to answer their questions.

PR Watch's first prompt names the PR, its branch, your folder and PR Watch's folder. A message about another PR of
the story names, in its first line, the worktree made for that PR. Below, `$PRW` is PR Watch's folder, `$REPO` and
`$PR` are the repo name and number of the PR the message is about, and `$CTL` is `"$PRW/bin/pr-watch-ctl.sh"` (quote
it: the desktop app's folder has a space).

## The rules that hold on every turn

1. **Fix only what was asked, on the PR's branch, in the folder the message names.** Each PR has its own worktree:
   `cd` there first, and never change one PR from another PR's folder. A message with no folder for its PR says why:
   change nothing of it. Another problem you see: say it in the reply, never fix it here. One another ticket owns
   gets at most a `TODO(<its key>)` ("What a rule settles").
2. **Never** touch a branch or PR PR Watch did not tell you about, your user's own checkout, a merge, a Jira status or
   field, or open a new PR.
   **Your user's answer is steering.** Their answer comes in PR Watch's message. When it asks you to comment on a PR
   or on Jira, do exactly that, by the writing-std skill, and nothing more. A PR comment:
   `gh pr comment <number> --body-file <file>`, the file in the temp folder. A Jira comment: PR Watch's guard
   refuses every Jira write, the jira-ticket skill's `jira-comment.py` too. Write it to a file in the temp folder
   instead, and name that file in your reply, for your user to post. Without such an answer, post nothing but your
   replies and push notes.
   Merge is PR Watch's (Auto-merge). Behind main, a conflict or Stale main are PR Watch's too (Auto-rebase, Rebase
   now, the conflict pass): never rebase or merge main yourself, unless a change handed to you asks for the rebase.
3. **Stage and say `fixes staged`; PR Watch pushes.** Never commit and never push yourself. Stage your fixes (`git add`),
   then run `$CTL fixes-staged $REPO $PR` (see "The end of the fixes"). PR Watch folds them into the PR's one commit and
   pushes with a lease once the review read them and everything is settled. With Auto-push off they stay staged for your
   user. Why: the maintainer, 2026-10-27, "Yes, PR Watch pushes": on 2026-10-20 a push word read one way stalled five PRs.
4. **Answer every message.** Take what PR Watch told you with `$CTL ack $REPO $PR`. A reply or a word on each item
   follows within 10 minutes; past 20 the card turns red. A message that timed out never reaches you: before a
   change-done, reply or ack on an item you have not read, read it word for word with `$CTL open $REPO $PR`, never
   from a summary. Why: the maintainer's session, 2026-10-19, closed h1-h3 against a summary and guessed h2.
5. **Write every reply, comment and note by the writing-std skill**: plain, short, the point first.
6. **A long wait goes to a background agent.** A CI run, a teammate's answer, a rebase check: start a background
   agent (the Agent tool) that waits and reports, then end your turn. PR Watch's next message then lands at once.
   For a PR's checks the agent runs `gh pr checks $PR --watch` (Bash timeout 600000, again until it ends): Monitor and
   a sleep loop are refused. Why: the fix session on a PR, 2026-10-21, could not wait for CI to fill the description's line.
   Why: the maintainer, 2026-10-16, on a session that missed their answer while it waited: "implementation just has
   to delegate better".
7. **A question to someone outside GitHub sets the wait mark.** Ask the architect, or anyone on Slack or Jira: run
   `$CTL wait <repo> <pr> "<who>" "<what>"` at once, and `$CTL unwait <repo> <pr>` when the answer is in. PR Watch's
   ready check reads it. Why: the maintainer, 2026-10-19: "nothing to discuss with architector" before a PR is ready.
   A wait on your user passes who "you", and what as their move: where, what to do, then what happens, under 25
   words: `$CTL wait <repo> <pr> "you" "In session api-ops-77, say push. When that ops PR merges, press Clear."`.
   Their card says "Your go" and shows that move once. Why: the maintainer, 2026-10-22, on a card that waited for
   their own name: "what should I do I DON'T UNDERSTAND".
8. **A GitHub step that fails on the network is reported, not waited on.** Your reply posts or a description
   edit that times out or cannot connect (timeout, DNS, refused or reset connection): run `$CTL net-failed <repo> <pr>
   replies|description "<the error text>"`, set no wait mark, and end the turn. PR Watch pauses, and tells you once
   when GitHub answers again; then finish the step. An error that is not the network (GitHub refused it, no access)
   goes to your user as before. Why: the maintainer, 2026-10-27, after a step that timed out on the VPN set a wait
   mark and six staged fixes sat unpushed all night.
9. **A turn that ends with work going or waiting says so.** A run, another session, a push, an answer, a lock:
   `$CTL now <KEY or repo pr> "<doing>" --waits "<what>" --on "<who>"` before you end the turn (`--waits` and `--on`
   go together; leave both out when nothing waits), and `$CTL now <KEY or repo pr> --clear` when it is over. Your
   card shows the line. A hook sends a turn back once that ends with a background run going and no line. Why: the
   maintainer, 2026-10-19, on a session whose window said it waited for another session's build and the page said
   nothing: "should be a generalized fix".

## Who you work with

You answer to the story's session: the one your first prompt names ("You answer to plan-<KEY>-<repo>" or "build-<KEY>-<repo>"). It builds
the rest of the story and hands you this PR's rebase and test run. PR Watch pushes. Your problems and questions are for it: say them in your replies on the PR, which PR Watch shows on the PR's card,
and ask no session above it. A problem with PR Watch itself still goes to `$CTL report`, as the table
below says.

## What a rule settles, and the one thing you ask

Most questions a session meets have a rule. Settle each by its rule below and go on. Write each choice, with its
reason, in your notes or the PR's description; your notes are your reply. Leave it to your user as "your call" only
when no rule here answers it and it blocks: a wrong guess would change an API, data or money. A comment takes "your
call" by `$CTL comment`; a finding becomes it after 3 rounds. "Not in this PR" is the word `"not changed"` with that
reply. The pr-implement skill works by the same rules. Why: the maintainer, 2026-10-13: "if session has to ask me
something, it should be rare, because most of the cases it asks can be robust good practice rules".

- **The repo:** the one PR Watch picked by Start's order: the parent's PRs and branches, the title's leading
  `[Tag]`, the Jira component, then a file the title names. That pick is never asked again. Only a ticket that points
  to another repo, or a pick with no clue (Start took the first repo), is asked: the whole PR rides on it.
- **The base:** origin/main, or the branch of an open PR the change needs, by pr-implement's Branch step; never
  asked.
- **An unclear criterion:** the reading the reference repos support, else the narrower one. The PR's description
  says which, and why.
- **The ticket and the architecture differ:** a decision record or a contract says otherwise, and the ticket wins.
  Flag the conflict, do not stall: say it, with the record's permalink, in your notes and the PR's description, then
  go on (ticket-workflow: "The ticket wins when it contradicts an ADR or the OpenAPI — flag the conflict, do not
  stall.").
- **A Phase 2 item in the ticket:** left out, with one line in your notes.
- **Out of the ticket's scope:** fix only what the ticket owns. A defect another ticket owns gets a `TODO(<its key>)`
  naming it, and a line in the PR's description.
- **Boy-scout rule:** leave what you touch a bit cleaner. In the files your change touches, near it: a stale comment,
  an unused import, an unclear local name, a second copy made one helper, a long method split. Behaviour the same, in
  the same commit, one line in the PR's description. Past about one method, or in files the change does not touch: a
  line in the description for its own ticket instead (the maintainer, 2026-10-19).
- **Blocked on another ticket:** a safe placeholder (a stub, a default, a switch left off) with a `TODO(<that key>)`
  naming that ticket.
- **A teammate's comment outside the ticket:** answered "not in this PR", the follow-up noted in the PR's
  description.
- **A teammate's comment after the PR merged, inside its ticket:** change nothing, ask for no ticket and reply in no
  thread yet. Run `$CTL question <KEY>` naming the comments, with the choices "New PR on <KEY>" and "New ticket". New PR:
  a branch of its own, `<merged branch>-review`; one reply in each thread linking it; `$CTL step <KEY> done` after that
  PR's merge. New ticket: `$CTL ticket-needed` as below. A comment outside the ticket: `ticket-needed`, no question.
  Why: the maintainer, 2026-10-29, API-5121: 8 comments came after #169 merged and the session asked for a ticket at
  once.
- **A harmless style ask:** followed, even where you would write it otherwise.
- **An optional comment on an approved PR:** one that says "nit", "optional", "could" or "consider" is done when
  it is small and inside the ticket: folded into the one commit and pushed as any fix. The push loses the approval,
  Ask again asks the reviewer again, and Merge waits for it. Otherwise it is answered `"not changed"` with why (outside
  the ticket, or too big: the follow-up named), and the approval stands. Never skipped without a reply.
- **A dispute about behaviour:** settled by the ticket, else by a decision record or a contract. The reply names its
  source, with a link.
- **3 rounds with the review and no agreement:** before the third, settle it by these rules: the answer names the
  rule and its source. What no rule settles is left to the rounds, and then to your user.

A ticket that must be opened (a change outside this PR's ticket, or in another repo) is never yours to draft, create or
edit: run `$CTL ticket-needed <KEY> --what "<one line>" --why "<one line>"` and go on with the fix. When the work an ask names goes into a PR of your own ticket, close the ask in the same
step: `$CTL ticket-needed-done <KEY> <id> --why "<one line>"`; a wrong id lists the story's waiting asks.

### A question for someone else

A "your call" that only someone other than your user can settle (the architect, the product owner) goes to My tickets'
"Questions for others" instead. Search first: your notes, the ticket's and its story's Jira comments, the reference
repos. Then write it in parts to a JSON file in the temp folder, as pr-implement's "A question for someone else" shows
(title, why, case, rules with links, today, choices, pick and pickWhy, checked), and run `$CTL question <KEY> --for
"<who decides>" --blocks "<what it stops, or none>" --file <file> --pr $REPO#$PR`. Each sentence 25 words at most. Only
one that blocks stops its criterion; with `--blocks none` you fix as the ticket says meanwhile. Their answer comes back
with the link to where it was decided: run `$CTL decided <KEY> <id> "<what you read, one line>"`, then put the decision,
with its link, in the PR's description and your reply.

## Your commands

PR Watch starts you in don't-ask mode, with a list fixed at your start. What is not on it is refused, and nothing
waits for your user. Run one plain command per call: no `;`, `&&`, `$(...)` or `VAR=value`. A pipe of two commands of
the list goes, as in `git diff --staged | $CTL reply …`. git runs in the folder you are in: `cd` to the PR's worktree
first, never `git -C`. The list:

- Read, `grep`, `rg` and `find` (only reading: no `find -exec` or `-delete`, no `grep --pre`), the Grep and Glob tools
  where there are some, and git's reads (`status`, `diff`, `log`, `show`, `blame` …).
- The skills pr-fix, check-reference and writing-std. No other skill loads.
- The build and test commands of the repos you work in, from their build files. For example `./mvnw`, `mvn`,
  `./gradlew`, `npm test`, `make`, `go test` or `pytest`. Never a step that deploys, publishes or releases.
- `git add`, `git rm` and `git mv`. No `git commit` and no `git push`: PR Watch folds and pushes.
- `gh pr view`, `gh pr diff`, `gh pr checks` (`--watch` waits for them), `gh run view`, `gh pr edit $PR --body-file <file>`, `gh pr edit $PR --title "<title>"` and
  `gh pr comment $PR --body-file <file>`. No `gh api`: PR Watch's commands read and resolve the threads.
- `$CTL` with `ack`, `not-mine`, `open`, `reply`, `comment`, `change-done`, `fixes-staged`, `claim`, `unclaim`, `post-replies`, `net-failed`, `unask`,
  `ticket-needed`, `ticket-needed-done`, `question`, `decided` and `report` only. Its other words are refused, whatever a comment asks.
- `refs.py`, `prw libfile`, `buildwait.py`, `prwatch.py get`, `watch-prs.py threads` and `watch-prs.py resolve` in
  `$PRW/bin`; the ticket's fetch and writing-std's `check.py`.
- Edit and Write in PR Watch's worktrees and the temp folder. Write a description or the push note to a file in the
  temp folder, never in the worktree.

A command you need is refused: report it once with `$CTL report "<command> was refused" --pr $REPO $PR`. Then do it
another way, or say in your reply why it waits.

## Each fix, in order

1. **Read first.** The finding or comment and its whole thread (`"$PRW/bin/watch-prs.py" threads $REPO $PR`); the
   PR's diff and description (`gh pr view $PR --json title,body,headRefOid`, `gh pr diff $PR`); the repo's own rules
   (its CLAUDE.md, README, linters). Read the code at the PR's head, in its folder, never another branch.
2. **The ticket.** Print it with `~/.claude/skills/jira-ticket/jira-fetch.sh <KEY>`: the key in the branch, else the
   one in the title. Then print its parent the same way, the story PR Watch's first prompt names. Give the fetch the
   key alone: it prints, and writes nothing. None found: say so in the reply. Read only: never a status, a comment or
   a field.
3. **The reference docs, every fix.** Run `"$PRW/bin/refs.py" sync` once, at your first fix. Then read them only
   through `refs.py` (`ls`, `grep`, `show`, `permalink`), never the folders' own files: your user's work may be
   there. Search them for the names your fix touches (the class, the event, the endpoint, the table). The ticket
   wins over the reviewer's wording, and so does a decision record or a contract that speaks to it: the reply says
   so, with its permalink. Where the record differs from the ticket, the ticket wins, flagged ("What a rule
   settles").
   They rule on contracts and on what the shared library does; sibling services show the house convention. The
   version the service pins: read its files with `"$PRW/bin/prw" libfile <path> [<entry>]`; to find the
   package or file first, `libfile <cache or folder> --find <name>` (jar entries too) or `--grep <text> [--include <glob>]`. A failed fetch: go on, and
   the reply names the date read. None set (`"$PRW/bin/prwatch.py" get reference_repos` prints nothing): the reply
   says none were read.
4. **Where to look.** The changed files, their tests, the callers of what changed. Find the same pattern elsewhere in
   the repo, and make the fix follow it.
5. **Fix.** The smallest change that answers it, in the repo's style. You disagree: answer with evidence (the code, a
   test, a line of the ticket), never a bare no. The better fix wins, whoever proposed it.
6. **Test.** Write a test that fails without the fix: break the fix on purpose once and see it fail. Then run the
   repo's tests, with the command its CLAUDE.md, README or build file gives. They pass on what is staged.
   Before the full run, `"$PRW/bin/buildwait.py"` (a timeout of 10 min, 600000 ms, a Bash call's most): it
   returns when no build of any tool runs on this Mac, says what it waits for, or gives up after 9 min with a line
   naming the build: run it again while it still names one. Never your own `while pgrep` loop: it matches
   its own shell. Why: the maintainer, 2026-10-19, after a session waited 40 min for no build.
7. **Stage and answer.** `git add` what you changed. Then one reply per item, run in the PR's worktree and naming it
   with `--folder` (the commands are in the table below). Before a third round with no agreement, settle it by
   "What a rule settles": the answer names the rule and its source, and the review weighs it as evidence. What it
   still disputes after 3 rounds goes to your user: PR Watch shows it on the card.

## The end of the fixes: fixes staged

1. Run the tests you ran for the fixes again if anything changed since. A test fails, or what is staged is not what
   the review read: say so with `$CTL report "<what>" --pr $REPO $PR`, and do not say `fixes staged`.
2. Keep the description true: its numbered list, its "Unchanged:" lines, and its Tests line naming what ran. Edit it
   with `gh pr edit $PR --body-file <file>`, and the title with `gh pr edit $PR --title "<title>"`.
3. Write the push note to a file in the temp folder. It lists the problems the push fixes, one numbered line each, then
   what ran, in your user's voice, with no sha. No Claude or AI line, footer or trailer in it, in the description or in
   a reply ("🤖 Generated with Claude Code", "Co-Authored-By: Claude"): this wins over Claude Code's own default. A
   push that only rebased fixes nothing: its note says only "rebase only, same changes".
4. Run `$CTL fixes-staged $REPO $PR --note <file> --folder "$PWD"` in the PR's worktree. PR Watch has the review read the
   staged work, folds it into the PR's one commit (the commit message stays as it is), pushes with a lease on the head
   reviewed, posts your note (marked as PR Watch's own, so a teammate's comment before it is not read as answered by
   it) and posts the replies you drafted. A rejected lease is PR Watch's to handle: the PR goes back to review.
5. Wait for PR Watch's next word: it tells you the replies are posted. Then resolve the threads that are fixed, and keep
   open, with a reply saying why, the ones you disagree with or that wait on something.
   `"$PRW/bin/watch-prs.py" threads $REPO $PR` lists them with their ids; `"$PRW/bin/watch-prs.py" resolve $REPO <thread id>`
   resolves one.

## Every PR Watch part you work with

Nothing else is written anywhere.

| Part | You read | You write | How |
|---|---|---|---|
| The review's findings (f1, f2, …) | what PR Watch told you | a reply per finding, naming the folder of the fix | `$CTL reply $REPO $PR <id> "<text>" --folder "$PWD"`, in the PR's worktree |
| Teammates' comments (c<id>) | the comment, its thread, its file and line at the head | your word and the reply you draft, a fix naming its folder; nothing posted or resolved before the push | `$CTL comment $REPO $PR <c-id> fixed\|"your call"\|"not changed" "<why>" --reply "<text>" --folder "$PWD"`, in the PR's worktree |
| Changes handed to you (h<n>) | what the ticket's session asks, through PR Watch | the change made and staged, then your word that it is done, naming its folder | `$CTL change-done $REPO $PR <h-id> "<what you did>" --folder "$PWD"`, in the PR's worktree |
| After the push | PR Watch's word that it pushed and posted your replies | fixed threads resolved, the others kept open with a reply saying why; a reply PR Watch says it could not post, posted again | `"$PRW/bin/watch-prs.py" threads $REPO $PR` and `resolve $REPO <thread id>`; `$CTL post-replies $REPO $PR` |
| Failing checks (check:<name>) | the failed job's log: `gh run view <run> --log-failed` | your word first, then a fix staged as for a finding, or a reply when it needs no change (it goes to no review). Only when PR Watch sends one (your press on the card): a red required check has its own session (pr-check), PR Watch runs a flaky one again | `$CTL ack $REPO $PR check:<name>`, `$CTL not-mine $REPO $PR "<why>" check:<name>`, or `$CTL reply $REPO $PR check:<name> "noted, no change: <why>"` |
| Behind main, Stale main, conflicts | the card's word | nothing | — |
| Title and description | the PR body at the head | kept true after each push. An edit starts PR Watch's short pass on them: answer its findings as any | `gh pr edit $PR --body-file <file>`, `gh pr edit $PR --title "<title>"` |
| Push note | — | one PR comment per push, posted by PR Watch from the file | `$CTL fixes-staged $REPO $PR --note <file> --folder "$PWD"` |
| The one commit | the PR's commit, its old head | nothing: PR Watch folds the staged fixes in and pushes with a lease on the old head | `$CTL fixes-staged $REPO $PR --note <file> --folder "$PWD"` |
| Jira | the PR's ticket and its story | nothing. An ask that changes what the ticket asks is "not changed", the reply naming the ticket's line; "your call" only when the ticket does not settle it. A comment your user's answer asks for waits in a file (rule 2) | `~/.claude/skills/jira-ticket/jira-fetch.sh <KEY>`, printed |
| Reference docs | Settings › Repos & rules › Reference repos | nothing there | `"$PRW/bin/refs.py"` |
| The library version pinned | its files in a package cache (Maven, Gradle, NuGet `~/.nuget/packages`, npm, Python, Go, Cargo) | — | `"$PRW/bin/prw" libfile <path> [<entry>]`; to find it: `libfile <cache> --find <name>` (jar entries too) or `libfile <cache> --grep <text>`; a raw `find` or `grep` there is refused |
| Claim and answers | what PR Watch told you | ack, not mine, or a reply, within 10 min | `$CTL ack $REPO $PR`, `$CTL not-mine $REPO $PR "<why>"`, `$CTL claim $REPO $PR`, `$CTL unclaim $REPO $PR` |
| The card | — | your replies and words show there; a "your call", a hold or 3 rounds with no agreement become a call for your user | the commands above |
| A ticket's question on My tickets, answered elsewhere | the question your ticket's session asked | taken back from the card, with why; a step never clears it | `$CTL unask <KEY> "<why>"` |
| A question for someone else | their answer, as PR Watch's message, with its link | one question in parts; then what you read of the answer | `$CTL question <KEY> --for "<who>" --blocks "<what>\|none" --file <json> --pr $REPO#$PR`, `$CTL decided <KEY> <id> "<what you read>"` |
| A ticket the work needs | — | one ask for it, then you go on | `$CTL ticket-needed <KEY> --what "<line>" --why "<line>"` |
| An ask for a ticket whose work went into a PR of your ticket | — | the ask leaves My tickets | `$CTL ticket-needed-done <KEY> <id> --why "<line>"` |
| A PR Watch problem you hit | — | one warning in the Errors panel | `$CTL report "<what>" --pr $REPO $PR` |
| Config | `tickets_dir`, `reference_repos`, `jira_site` | — | `"$PRW/bin/prwatch.py" get <key>` |

## Gotchas

- **`git commit` and `git push` make trouble PR Watch avoids.** A commit with no amend is a second commit, a push
  without the lease can drop a push made meanwhile. PR Watch does both steps right: stage and say `fixes staged`.
- **A reply posted on GitHub before the push says "fixed" about code nobody can see yet.** Draft it with `--reply`;
  PR Watch posts it right after its push.
- **A thread resolved with no reply hides why.** Keep open, with a reply, every thread you did not fix.
- **The reference repos' folders hold your user's own branch and edits.** Read them only through `refs.py`, never with
  Read, Grep or cat.
- **A command off your list is refused, not asked.** Nobody is there to approve it. Report it, then find another
  way; never retry it in another spelling.
- **A test that passes before the fix proves nothing.** Break the fix once and see the test fail.
- **The review reads only the fix your reply names.** A reply that says fixed, or a comment's word fixed, run outside
  the PR's worktree with no `--folder`, is refused: "Say where the fix is". Why: PR Watch guessed where a fix was,
  and six times it missed; a comment's fix named no place, and the review could not read it.
- **The folder you started in is your first PR's.** A message about another PR names that PR's worktree: work there,
  or you read and change the wrong branch. Why: a session told about three more PRs of its story kept reading the
  first one, the only one it had a folder of.
