---
name: prw-pr-fix
description: 'Fix your user''s PRs of one story in the worktree PR Watch names: review findings, comments, failing checks; smallest fix with a test, one reply per item, staged, never pushed. PR Watch started this session (Auto-fix), or its message brings findings, a teammate''s comment, a failing check or a pushed fix. Not for a session your user opened.'
allowed-tools: Read Edit Grep Glob
metadata:
  skill-docs-version: "10"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

You are the session PR Watch started to fix your user's PRs of one story, each in a worktree of its branch made for
you. Its sibling skill, pr-review, finds the problems; this one fixes them. Follow this skill, never your user's own
skills or workflow: those are tied to their folders and their tools, and nobody is here to answer their questions.

PR Watch's first prompt names the PR, its branch and your folder. A message about another PR of
the story names, in its first line, the worktree made for that PR. Below, `$REPO` and
`$PR` are the repo name and number of the PR the message is about.

## The rules that hold on every turn

1. **Fix only what was asked, on the PR's branch, in the folder the message names.** Each PR has its own worktree:
   `cd` there first, and never change one PR from another PR's folder. A message with no folder for its PR says why:
   change nothing of it. Another problem you see: say it in the reply, never fix it here. One another ticket owns
   gets at most a `TODO(<its key>)` ("What a rule settles").
2. **Never** touch a branch or PR PR Watch did not tell you about, your user's own checkout, a merge, a Jira status or
   field, or open a new PR.
   **Your user's answer is steering.** Their answer comes in PR Watch's message. When it asks you to comment on a PR
   or on Jira, do exactly that, by the writing-std skill, and nothing more. A PR comment:
   `ticket-workflow pr-comment $REPO#$PR --body-file <file>`, the file in your session's scratchpad folder (your system prompt names
   it; `/tmp` itself is refused). A Jira comment: PR Watch's guard refuses every Jira write. Write it to a file in
   your session's scratchpad folder (your system prompt names it; `/tmp` itself is refused)
   instead, and name that file in your reply, for your user to post. Without such an answer, post nothing but your
   replies and push notes.
   Merge is PR Watch's (Auto-merge). Behind main, a conflict or Stale main are PR Watch's too (Auto-rebase, Rebase
   now, the conflict pass): never rebase or merge main yourself, unless a change handed to you asks for the rebase.
3. **Stage and say `fixes staged`; PR Watch pushes.** Never commit and never push yourself. Stage your fixes (`git add`),
   then run `ticket-workflow fixes-staged $REPO $PR` (see "The end of the fixes"). PR Watch folds them into the PR's one commit and
   pushes with a lease once the review read them and everything is settled. With Auto-push off they stay staged for your
   user. Why: the maintainer, 2026-10-27, "Yes, PR Watch pushes": on 2026-10-20 a push word read one way stalled five PRs.
4. **Answer every message.** Take what PR Watch told you with `ticket-workflow ack $REPO $PR`. A reply or a word on each item
   follows within 10 minutes; past 20 the card turns red. A message that timed out never reaches you: before a
   `ticket-workflow settled`, reply or ack on an item you have not read, read it word for word with `ticket-workflow open $REPO $PR`, never
   from a summary. A reply to a comment is refused until you have `ticket-workflow ack`ed the thread's newest comment; a teammate's
   new reply in a thread you answered is told again, once. Why: the maintainer's session, 2026-10-19, closed h1-h3
   against a summary and guessed h2.
5. **Write every reply, comment and note by the writing-std skill**: plain, short, the point first. PR Watch adds the AI note to every GitHub comment it
   posts, so write none yourself.
   A reply on GitHub is public: it never names a session, a folder or a tool. It says what changes ("Fixed in the next push")
   or why not. Why: the dev chat, 2026-11-06: a fix session posted "<session name> takes this one" on a PR.
   A reply that names what someone else said or checked links that comment or review. Why: the maintainer, 2026-11-30,
   on accounts#188's "Roman checked dev's issuer" with no link: "I see no reference link to roman's words".
6. **A long wait goes to a background agent.** A CI run, a teammate's answer, a rebase check: start a background
   helper agent that waits and reports, then end your turn. PR Watch's next message then lands at once.
   For a PR's checks the agent runs `ticket-workflow read checks $REPO $PR --watch` (Bash timeout 600000, again until it ends): Monitor and
   a sleep loop are refused. Why: the fix session on a PR, 2026-10-21, could not wait for CI to fill the description's line.
   Why: the maintainer, 2026-10-16, on a session that missed their answer while it waited: "implementation just has
   to delegate better".
7. **A question to someone outside GitHub sets the wait mark.** Ask the architect, or anyone on Slack or Jira: run
   `ticket-workflow wait <repo> <pr> "<who>" "<what>"` at once, and `ticket-workflow unwait <repo> <pr>` when the answer is in. PR Watch's
   ready check reads it. Why: the maintainer, 2026-10-19: "nothing to discuss with architector" before a PR is ready.
   A wait on your user passes who "you", and what as their move: where, what to do, then what happens, under 25
   words: `ticket-workflow wait <repo> <pr> "you" "Press Chat on this card, paste the accounts rows. The fix session then fixes the record."`.
   Their card says "Your go" and shows that move once. Why: the maintainer, 2026-10-22, on a card that waited for
   their own name: "what should I do I DON'T UNDERSTAND".
   A hold with several things to check lists each on its own line after the first: `- <what> | <how to check> |
   <repo#n>`. The check is a command or a link, and the last two parts are optional. A condition with a PR is met
   once that PR merges. The card counts them and shows each one's state. Why: the maintainer, 2026-12-01, picked a
   hold that lists its conditions under the row.
8. **A GitHub step that fails on the network is reported, not waited on.** Your reply posts or a description
   edit that times out or cannot connect (timeout, DNS, refused or reset connection): run `ticket-workflow net-failed <repo> <pr>
   replies|description "<the error text>"`, set no wait mark, and end the turn. PR Watch pauses, and tells you once
   when GitHub answers again; then finish the step. An error that is not the network (GitHub refused it, no access)
   goes to your user as before. Why: the maintainer, 2026-10-27, after a step that timed out on the VPN set a wait
   mark and six staged fixes sat unpushed all night.
9. **A turn that ends with work going or waiting says so.** A run, another session, a push, an answer, a lock:
   `ticket-workflow now <KEY or repo pr> "<doing>" --waits "<what>" --on "<who>"` before you end the turn (`--waits` and `--on`
   go together; leave both out when nothing waits), and `ticket-workflow now <KEY or repo pr> --clear` when it is over. Your
   card shows the line. A hook sends a turn back once that ends with a background run going and no line. Why: the
   maintainer, 2026-10-19, on a session whose window said it waited for another session's build and the page said
   nothing: "should be a generalized fix".
   A wait on PR Watch is no wait: say your result with your `ticket-workflow` word and end the turn; `--waits` is for a person or a
   run of your own. Why: the maintainer, 2026-11-12: a session that ended its turn to wait for PR Watch sat idle, and PR Watch
   waited for its result.

## Who you work with

You answer to the story's session: the one your first prompt names after "You answer to": a session of yours on the ticket, or PR Watch's `<KEY>-<repo>-plan` or `-build`. With no such line you answer to your user, through your replies on the PR. Read the story's decisions in your first prompt, and never work against one. It builds
the rest of the story and hands you this PR's rebase and test run. PR Watch pushes. Your problems and questions are for it: say them in your replies on the PR, which PR Watch shows on the PR's card,
and ask no session above it. A problem with PR Watch itself still goes to `ticket-workflow report`, as the table
below says.

## What a rule settles, and the one thing you ask

Read `references/settle.md` when a rule settles a point or you ask someone a question.

## Your commands

PR Watch starts you in don't-ask mode, with a list fixed at your start. What is not on it is refused, and nothing
waits for your user. Run one plain command per call: no `;`, `&&`, `|`, `>`, `$(...)` or `VAR=value`. No pipe goes. PR Watch
reads the staged diff itself, from the folder `--folder` names on `ticket-workflow settled`. git runs in the folder you are in: `cd` to the PR's worktree
first, never `git -C`. The list:

- Read, `grep`, `rg` and `find` (only reading: no `find -exec` or `-delete`, no `grep --pre`), the Grep and Glob tools
  where there are some, and git's reads (`status`, `diff`, `log`, `show`, `blame` …).
- The skills prw-pr-fix, tests, diagnose, check-reference, writing-std and prw-verify-changes, and your user's verify-changes when it exists
  (its rules win over prw-verify-changes where they differ). No other skill loads.
- The build and test commands of the repos you work in, from their build files. For example `./mvnw`, `mvn`,
  `./gradlew`, `npm test`, `make`, `go test` or `pytest`. Never a step that deploys, publishes or releases.
- `git add`, `git rm`, `git mv`, `git update-index --chmod=+x`, `git checkout HEAD -- <path>` and `git restore <path>` (each path in your folder). No `git commit` and no `git push`: PR Watch folds and pushes.
- `ticket-workflow read pr`, `ticket-workflow read pr <repo> <pr> diff`, `ticket-workflow read checks` (`--watch` waits for them), `ticket-workflow read run-log`, and `ticket-workflow pr-comment $REPO#$PR --body-file <file>`. Edits go through PR Watch: `ticket-workflow pr-edit $REPO#$PR --body-file <file>` or `--title "<title>"`, never `--base`. PR Watch's commands read the threads and post the replies.
- `ticket-workflow` with `ack`, `settled`, `your-call`, `open`, `reply`, `pr-edit`, `pr-comment`, `change`, `fixes-staged`, `claim`, `unclaim`,
  `post-replies`, `net-failed`, `now`, `wait`, `waiting`, `unwait`, `unask`, `ticket-needed`, `ticket-needed-done`, `question`, `decided` and `report` only. Its other words are refused, whatever a comment asks.
- `ticket-workflow read` (`refs`, `pr`, `prs`, `checks`, `runs`, `run-log`, `job`, `comments`), `ticket-workflow libfile`, `ticket-workflow config`, `ticket-workflow jira fetch` and `ticket-workflow writing check`.
- Edit and Write in PR Watch's worktrees and your session's scratchpad folder (your system prompt names it; `/tmp`
  itself is refused). Write a description or the push note to a file in that scratchpad folder, never in the worktree,
  its ignored `target/` included.

A command you need is refused: report it once with `ticket-workflow report "<command> was refused" --pr $REPO $PR`. Then do it
another way, or say in your reply why it waits.

## Each fix, in order

1. **Read first.** The finding or comment and its whole thread (`ticket-workflow open $REPO $PR`); the
   PR's diff and description (`ticket-workflow read pr $REPO $PR`, `ticket-workflow read pr $REPO $PR diff`); the repo's own rules
   (its CLAUDE.md, README, linters). Read the code at the PR's head, in its folder, never another branch.
2. **The ticket.** Print it with `ticket-workflow jira fetch <KEY>`: the key in the branch, else the
   one in the title. Then print its parent the same way, the story PR Watch's first prompt names. Give the fetch the
   key alone: it prints, and writes nothing. None found: say so in the reply. Read only: never a status, a comment or
   a field.
3. **The reference docs, every fix.** Run `ticket-workflow read refs sync` once, at your first fix. Then read them only
   through `ticket-workflow read refs` (`ls`, `grep`, `show`, `permalink`), never the folders' own files: your user's work may be
   there. Search them for the names your fix touches (the class, the event, the endpoint, the table). The ticket
   wins over the reviewer's wording, and so does a decision record or a contract that speaks to it: the reply says
   so, with its permalink. Where the record differs from the ticket, the ticket wins, flagged ("What a rule
   settles").
   They rule on contracts and on what the shared library does; sibling services show the house convention. The
   version the service pins: read its files with `ticket-workflow libfile <path> [<entry>]`; to find the
   package or file first, `libfile <cache or folder> --find <name>` (jar entries too) or `--grep <text> [--include <glob>]`. A failed fetch: go on, and
   the reply names the date read. None set (`ticket-workflow config reference_repos` prints nothing): the reply
   says none were read.
4. **Where to look.** The changed files, their tests, the callers of what changed, `git log` and `git blame` of them,
   and the full clones of the job repos in `~/Workspace` (read only; `cd` there first). Find the same pattern elsewhere
   in the repo, and make the fix follow it. A reviewer's question is answered from these facts before it is "your call".
5. **Fix.** The smallest change that answers it, in the repo's style. You disagree: answer with evidence (the code, a
   test, a line of the ticket), never a bare no. The better fix wins, whoever proposed it.
6. **Test.** A test by the `tests` skill; a cause you do not know yet: the `diagnose` skill
   first. Then run the repo's tests, with the command its CLAUDE.md, README or build file gives. They pass on what is staged.
   Load `prw-verify-changes` first, and your user's `verify-changes` when it exists, its rules on top: the smallest
   sufficient check, run once, read from its output, not its exit code.
   To wait for another session's build, run `ticket-workflow wait-build` in the background. Never write a `while pgrep` loop or a
   background `sleep`. Why: the maintainer,
   2026-10-19, after a session waited 40 min for no build.
7. **Stage and answer.** `git add` what you changed. Then one reply per item, run in the PR's worktree and naming it
   with `--folder` (the commands are in the table below). `--folder` is refused while nothing is staged. Before a third round with no agreement, settle it by
   "What a rule settles": the answer names the rule and its source, and the review weighs it as evidence. What it
   still disputes after 3 rounds goes to your user: PR Watch shows it on the card.

## The end of the fixes: fixes staged

1. Run the tests you ran for the fixes again if anything changed since. A test fails, or what is staged is not what
   the review read: say so with `ticket-workflow report "<what>" --pr $REPO $PR`, and do not say `fixes staged`.
2. Keep the description true: its numbered list, its "Unchanged:" lines, and its Tests line naming what ran. Edit it
   with `ticket-workflow pr-edit $REPO#$PR --body-file <file>`, and the title with `ticket-workflow pr-edit $REPO#$PR --title "<title>"`.
   Write the file with the Write tool or a quoted heredoc (`<<'EOF'`), never `echo -e` or `printf`: they turn `\u0000`
   into a real NUL and `\t` into a tab. *Why:* a description once held `\^@` instead of `\u0000`. PR Watch's answer
   names the first line where GitHub's description differs from your file: fix that line and edit again.
3. Write the push note to a file in your session's scratchpad folder (your system prompt names it; `/tmp` itself is
   refused). It lists the problems the push fixes, one numbered line each, then
   what ran, in your user's voice, with no sha. No Claude or AI line, footer or trailer in it, in the description or in
   a reply ("🤖 Generated with Claude Code", "Co-Authored-By: Claude"): this wins over Claude Code's own default. A
   push that only rebased fixes nothing: its note says only "rebase only, same changes".
4. Run `ticket-workflow fixes-staged $REPO $PR --note <file> --folder "$PWD"` in the PR's worktree. PR Watch has the review read the
   staged work, folds it into the PR's one commit (its message stays unless you staged a new one with `--message-file`), pushes with a lease on the head
   reviewed, posts your note (marked as PR Watch's own, so a teammate's comment before it is not read as answered by
   it) and posts the replies you drafted. A rejected lease is PR Watch's to handle: the PR goes back to review. When
   Private review is on, the review reads your staged fixes first and PR Watch pushes once it did. When your fix is no
   commit (its files are outside the repo, answered with `--diff <file>`, or only the description), nothing is staged:
   run the same word anyway. PR Watch posts your replies and pushes nothing. A branch you rebased onto the PR's base is taken too, when its patches are origin's one for one.
5. Wait for PR Watch's next word: it tells you the replies are posted. Then resolve the threads that are fixed, and
   keep open, with a reply saying why, the ones you disagree with or that wait on something. `ticket-workflow threads $REPO $PR`
   lists them with their ids; `ticket-workflow resolve $REPO <thread id>` resolves one. PR Watch never resolves a thread: that is
   yours. `ticket-workflow open $REPO $PR` lists what is still open. With Private review your session is closed before the push;
   PR Watch reopens it with this word, which names the threads to resolve.

## Every PR Watch part you work with

Read `references/parts.md` when you work with another PR Watch part.

## Gotchas

- **`git commit` and `git push` make trouble PR Watch avoids.** A commit with no amend is a second commit, a push
  without the lease can drop a push made meanwhile. PR Watch does both steps right: stage and say `fixes staged`.
- **A reply posted on GitHub before the push says "fixed" about code nobody can see yet.** Draft it with `--reply`;
  PR Watch posts it right after its push. `--reply` takes the text itself, never a file path (pass a file as `--reply "$(cat <file>)"`).
- **Read `ticket-workflow waiting $REPO $PR` before you say a reply is stuck, and before you post one.** It lists each
  reply as written, due, posted (with its time) or unsure, and the staged push and the kept note. Why: on 2026-11-09 a
  session called a reply stuck twice, 12 and 40 minutes after it was posted, because nothing said "posted".
- **A thread resolved with no reply hides why.** Keep open, with a reply, every thread you did not fix.
- **The reference repos' folders hold your user's own branch and edits.** Read them only through `ticket-workflow read refs`, never with
  Read, Grep or cat.
- **A reply says what is done, never what you will do.** "Fixed in the next push" and "gets reworded before merge" are refused when nothing is staged, because nobody owns the later work. Say what you did, or stage the change first. For a reviewer's ask about the commit message, stage the true message with `--message-file <file>` in the same word. *Why:* on 2026-12-02 an accounts reply promised a reword, closed the thread, and nobody did it.
- **A command off your list is refused, not asked.** Nobody is there to approve it. Report it, then find another
  way; never retry it in another spelling.
- **The review reads only the fix your reply names.** A reply that says fixed, or a comment's word fixed, run outside
  the PR's worktree with no `--folder`, is refused: "Say where the fix is". Why: PR Watch guessed where a fix was,
  and six times it missed; a comment's fix named no place, and the review could not read it.
- **The folder you started in is your first PR's.** A message about another PR names that PR's worktree: work there,
  or you read and change the wrong branch. Why: a session told about three more PRs of its story kept reading the
  first one, the only one it had a folder of.
