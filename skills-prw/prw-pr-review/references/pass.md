# Steps 1 and 2: the gates, picking a PR, how a pass runs

Read before step 1 of SKILL.md.

## 1. Gates: before reading a line of the diff

*Check that the PR may be reviewed at all before reading its diff.*

```bash
gh pr view "$PR" --json number,state,mergedAt,isDraft,author,headRefOid --jq '"PR \(.number) \(.state) merged=\(.mergedAt) draft=\(.isDraft) author=\(.author.login) head=\(.headRefOid[0:8])"'
```

**Author.** `$ME` (the reviewer) → stop. The reviewer reviews their own work; `gh` runs from their
account, so anything posted there reads as them leaving notes for themselves. Their corrections go in the PR
**description**; measurements go in one "Measurements" comment
naming the commit. Replying inside a thread someone else opened is fine.

**State.** `MERGED` / `CLOSED` → stop. Findings that are real go into the ticket folder as a
follow-up; say they are on `main` now. A PR can merge *while* you review it — that is what the
re-check before posting is for. If you already left comments on a PR that then merged, resolve their threads
(§7) and keep the findings in the record.

**Another pass already running or done.** Two sessions can still meet on one PR (a pass asked for by
hand while another pass reviews it). The claim comes first (§2, "How a pass runs"); this
check is the second guard. `start-pass` (§5) checks the live lock itself, after its claim. Look for a record of this
head before it: `grep -rn "PR <pr>" <tickets_dir> --include=WORK.md`. A live `reviewing` lock of your account on the
current head means another session holds the pass; a record of the same head means it is done, unless
`pass: a full review`: the person pressed Review now for the whole PR again (§5). Why: two sessions once claimed the same PR twenty seconds apart; the second lock sat on a PR the first had already approved and had to be dismissed by hand.
If you find this only after claiming, end the pass with `--no-mark` (below): the lock comes off with its final body,
and check `reviewDecision` is unchanged.

**Every stop after the claim releases it.** A gate above, the re-check before a post, an error: once
`pr-watch review start-pass` (or `claim`) said yes, end the pass before you stop: `pr-watch review end-pass <repo> <pr> --head <head>
--no-mark` (the lock off, the claim released), or `pr-watch review release <repo> <pr>` when no lock went up. Why: a claim left behind blocks every pass on that head, also one the person asks for, for 3
hours.

## 2. Pick one PR: the smallest, unless a stack says otherwise

Review one PR at a time: take it to posted comments, its verdict and a written `WORK.md` before
opening the next. Never mix findings of two PRs in one pass.

When the ask covers several PRs ("review all open PRs"), go through them one after another in the
same run **without stopping to ask** between them, and report once at the end. Why:
"I said review all means sequentially but without me in the loop" — stopping for a "go" after each PR
was the wrong reading. Stop only when the ask names a single PR.

```bash
gh pr list --state open --limit 500 --json number,title,author,additions,deletions,changedFiles,baseRefName --jq 'map(select(.author.login != "<me>")) | sort_by(.additions + .deletions) | .[] | "\(.additions + .deletions)\t\(.changedFiles) files\tPR \(.number)\t\(.author.login)\t->\(.baseRefName)\t\(.title)"'
```

Smallest first is what gets the most PRs reviewed before usage runs out. Two overrides: **a stack's
base before its children** (a base finding often deletes a child finding, and the child may rebase
away from under you), and **re-measure after a base merges** — the child was probably rewritten.

When a base merges, GitHub retargets the child to `main` and **dismisses its approvals** ("The base
branch was changed"), even with the head unchanged. On a recheck, read `reviewDecision`, not just the
head SHA, and re-approve by the approval rules in §5 (seen once). The retarget
does not start the checks either, so a child that was pushed while stacked has still never been
tested by CI; run it locally or wait for the next push.

### How a pass runs

PR Watch starts a session of its own for each PR that needs a pass: one session, one PR, one pass at a time,
smallest first, in its working hours. Its first prompt names the repo and the PR, and the commands it may run are its
list: a tool off the list is refused, and nobody is there to answer. Review only that PR. Why: "reviews run in the
background" was chosen over a session the person opens and keeps open, which uses usage while it waits. A session you
open yourself reviews only on request. After the pass, say it is done in one line and wait for questions; a pass over
its time limit is stopped, its claim freed and its lock taken off.

**One session per review pass.** Why: two sessions once reviewed the same PR 20 s apart. `start-pass` (§5) takes the
claim before it posts the lock and refuses (exit 1, one line naming the holder) when another session holds the PR or a
live lock of yours is on this head: skip it and post nothing; a pass the person asked for: tell them who holds it and
stop. Any other non-zero exit (a wrong call, something broken): stop and say why, never read it as "skip". A claim
lasts 3 hours and is then taken over. Release it at the end of the pass, after `mark` (`end-pass` does both), **and on
every stop after the claim** (the second guard, MERGED / CLOSED, an error): `pr-watch review release <repo> <pr>`, or
`end-pass` with `--no-mark` when the lock is up. Only the holder can.

**One plain command per Bash call.** The session runs in don't-ask mode: a Bash call that is not on its list is refused,
and nobody is there to allow it. A compound command never matches the list: `;`, `&&`, a pipe into another command,
`$(...)`, a `VAR=value` in front, a heredoc. Why: on one pass six steps were refused this way; the session found
another way for five, but its finished lock stayed on the PR in full. A backslash before a space is refused whatever
the list says (seen live: `git blame -L /a\ ==\ b/,+1`): quote that argument (`-L '/a == b/,+1'`). So each call is one
command with its values written in: `<owner/repo>` and `<pr>` from the prompt, `<repo>` its short name there, and what an
earlier call printed (`<head>`, `<lock>`).
**Text arguments go in single quotes** (a detail, a finding): a `$`, a backtick or `!` from the code is then plain text. In
double quotes Bash reads `${GIFT_NOTE_ENABLED:false}` as a variable and the call is refused. A single quote inside the
text is written as `'\''`, or left out. Its exit code shows in the result: no `echo $?`. Write files with the Write tool,
in the folder the session starts in: a review or a note to post is a file you write there first. Search with `grep` or
`rg` in Bash (or the Grep tool); look for files and folders with `find`, `ls` or the Glob tool (a pattern like
`<tickets_dir>/<service>/*/*/WORK.md`). `find` only reads (no `-exec`, `-delete` or
`-fprint`), and `grep` or `rg` takes no `--pre` or `--filter`: they run a command, refused. The pass, step by step
(§1 to §7 say why):

The start, in one call. First a record of this head: `grep -rn "PR <pr>" <tickets_dir> --include=WORK.md` (or the
Grep tool, pattern `PR <pr>`, path `<tickets_dir>`, glob `**/WORK.md`). Then `start-pass`: the gates (not open, your
own: exit 1), the claim (exit 1: another session holds it), the second guard (your live lock at this head: exit 1),
the lock. It prints what the pass needs: `head:` (the whole value, for `end-pass`), `base:`, `author:`, `lock:`, the
`review level:` and `verdict:` it may end with, and `pass:`. With `pass: a full review` (Review now: the prompt's
call has `--full`) review the whole PR and its ticket as a first review, also at a head reviewed before, and keep §7
for the earlier threads: a resolved one is never raised again, each old comment kept honest. Why: the maintainer, "I
want a review button everywhere, so that I could manually trigger a full review, for others' and mine PRs, on the PR
card". The re-check before every post is a call of its own; post only after it printed `OPEN`. Then the reference
repos and the ticket.
<!-- one plain command per Bash call -->
```bash
pr-watch review start-pass <repo> <pr>
gh pr view <pr> -R <owner/repo> --json state -q .state
pr-watch read refs sync
pr-watch jira fetch <ticket-key>
```

Reading and finding (§3, §4): the diff and its `@@` anchors, the repo's history of review comments (page by page),
a job's attempts; then the findings, a JSON file you wrote (`{"body": "", "comments": [...]}`); then main and the
checks (only to read why one is red; never to wait for one). A job's log too big to print: save it with `pr-watch read job`,
then read parts with `sed -n`. A picture the PR adds (a screenshot): save it with `pr-watch read save`, then read the
file; `curl` and `gh api --output` are refused.
<!-- one plain command per Bash call -->
```bash
pr-watch read job <repo> <job-id> <scratchpad>/<job-id>.log
pr-watch read save <repo> <pr> <path> <scratchpad>/<name>.png
git diff origin/main...origin/<branch> -- <path>
gh api "repos/<owner/repo>/pulls/comments?per_page=100&sort=created&direction=desc&page=1" --jq '.[] | [.html_url, .body[0:300]]'
gh api repos/<owner/repo>/actions/runs/<run-id>/attempts/<attempt>/jobs --jq '.jobs[] | [.name, .conclusion]'
gh api repos/<owner/repo>/branches/main --jq .commit.sha
gh api "repos/<owner/repo>/actions/runs?head_sha=<head>&event=pull_request" --jq '.workflow_runs[] | [.name, .pull_requests[0].base.sha, .conclusion]'
gh pr checks <pr> -R <owner/repo> --json workflow,name,bucket
gh pr checks <pr> -R <owner/repo> --required --json name,bucket,link
pr-watch review post <repo> <pr> <review-file>
```

A next round: the threads, a resolve, a round's review folded away.
<!-- one plain command per Bash call -->
```bash
pr-watch review threads <repo> <pr>
pr-watch review resolve <repo> <thread-id>
pr-watch review hide <repo> <pr> <review-id>
```

The end, in one call, after the findings' review is up: `end-pass` pushes the finished body, dismisses the lock (kept
shown: the record of what the review did), posts the verdict and the triage note (a file you wrote; it goes up last
and your older notes are deleted), marks `<head>` and frees the claim (§5, "The verdict").
A push during the pass does not change what you read: `--head` is always the head `start-pass` printed (in private
mode, `self-start`), and your comment links name that head too. `end-pass` refuses another head. The new head gets its
own pass. Why: a mark for a head the pass did not read says its lines were checked there when they were not.

**The tools PR Watch gives a pass are its words.** `pr-watch report "<what went wrong>" --pr <repo> <number>` reports a
problem you cannot solve. `pr-watch read refs` reads reference repos, and `pr-watch read` (`code`, `pr`, `prs`, `log`, `job`,
`save`) reads code, PRs and logs. `pr-watch libfile` reads a pinned library, `pr-watch config` reads settings, and
`pr-watch writing check` checks prose. `pr-watch waiting` checks pending replies, read-only `pr-watch jira` reads tickets, and
`pr-watch review ...` is the pass itself. Nothing else of PR Watch's is on the list.
