---
name: pr-review
description: 'Review one pull request: leave comments the author can act on, claim with a REQUEST_CHANGES, dismiss it at the end, approve when nothing is outstanding.'
when_to_use: Asked to "review PR N", "recheck PR N", "comment on the PR", "which PR next", approve a PR, resolve comments, or whether a PR matches its ticket. Before posting any GitHub review comment.
allowed-tools: Bash(gh *) Bash(git *) Bash(prw *) Read Write Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

A review session's folder is not a git checkout: `gh pr view` needs `-R <owner/repo>` and `git show` / `git diff` fail
there; read with `prw read code` and `prw read pr <repo> <pr> file <path>` (the prompt names the repo).
Works in whichever service repo you are standing in. A pass on one PR starts with `start-pass` (§5): it prints
the head and the rest the pass needs. Before that (picking a PR, a question), resolve these values once, one
command per Bash call, and write what each prints into the commands below where they say `$REPO`, `$ME` or
`$TICKETS`. The values come from PR Watch's settings (everything is editable in its Settings):

<!-- one plain command per Bash call -->
```bash
gh repo view --json nameWithOwner -q .nameWithOwner
prw config me
prw config tickets_dir
```

In that order: `$REPO` (e.g. acme/payments-api), `$ME` (the reviewer's GitHub login) and `$TICKETS` (where ticket
folders and WORK.md live). `prw config <key>` prints any other value (`reference_repos`, ...).
Why one per call: a background session runs in don't-ask mode, and a compound command (`VAR=$(...)`, `;`,
`&&`) is refused there (§2, "How a pass runs").

**Every Bash description is "<what it does> — to <why>"**, the why being what the review wants to know: "read the
REST exception handler at the PR head — to see how errors map to HTTP status", "read the PR's check states —
to know if CI is green on this head". It is shown on the review's card under "What it did", so it is plain, and never
what it found: no verdict or suspicion as fact ("broken", "a bug", "leaks", "missing"); those come only as comments,
after they are verified (a why that reads like one is dropped from the card). `prw` commands need none. In a
background session PR Watch refuses a description without " — to <why>".
Why: the maintainer: "it would be nice to see why the agent is performing these actions, not just that it is doing
them"; then "there's no why here": the rule stood only in §5, deep in this skill, and a session wrote none in 30
descriptions.

Ticket folders follow the `jira-ticket` skill: `$TICKETS/<service>/<ROOT-KEY>/`, and a
story under an epic sits at `<service>/<EPIC>/<STORY>/`. Before writing a `WORK.md`, look for it with
`find <tickets_dir>/<service> -name WORK.md` in Bash (or the Glob tool where the session has it:
`<tickets_dir>/<service>/*/*/WORK.md`, `<tickets_dir>/<service>/*/WORK.md`), never `ls`.

**A PR Watch problem you notice is reported, never asked about.** One of its commands fails, says something wrong
or does the wrong thing: report it in one call and go on, with no question to anyone:
`prw report "<what went wrong>" --pr <repo> <number> [--detail <what it printed>]`
It shows in the dashboard's Errors panel as a warning, "reported by" this session, and prints the record's id.
Why: the maintainer: sessions bring what went wrong, PR Watch owns how it travels; a question asked in a session's
window ("should I tell the pr-watch session?") is one nobody reads.

## Who you work with

In private mode you answer to the story's session: the one self-start's `you answer to:` line names. Your problems go
to it, with `prw report` as above: PR Watch delivers the report to that session and to no other. A
review of someone else's PR has no story's session above it: its reviewer is your user.

## Private mode: a review of your own PR, nothing on GitHub

The dashboard's My PRs page starts it ("Review your own PR ... in private mode"). The PR is the reviewer's own:
the findings are for them alone, so nothing goes to GitHub. Why: the maintainer, "otherwise it would look like the
user is leaving themselves comments".

- **Nothing on GitHub:** no claim, no lock, no comment, no review, no approval, no status there, no triage note. The
  session may run only `gh pr view`, `diff`, `checks` and `list`, `gh run view` and `list`, git's reading commands in
  its folder (no `-C`; `git fetch` plain; no `git grep`, its `-O` runs a command: `grep` or `rg`, or `git show
  <commit>:<path>`), `prw read refs`, `prw libfile` and `prw config`, `grep`, `rg` and `find`, and the Read, Grep and Glob
  tools where there are some; it writes only its findings file (below); anything else is refused.
- **Reading the PR where git does not work:** `prw read pr <repo> <pr> file <path>` reads a file at the PR's head
  (`prw read code <repo> show <path>` reads main only, so a file the PR adds is not there). `prw read pr <repo> <pr>`
  shows the diff 400 lines at a time; when it says "cut at N of M lines", run the word it names,
  `prw read pr <repo> <pr> diff <line>`, until it says "end of the diff". Never review on the first page alone.
- **Start:** `prw review self-start <repo> <pr>` (instead of `start-pass`). It prints the head, the base, the
  ticket (`none`: the PR names no ticket), the findings file to write, who you answer to, the earlier findings (id,
  file:line, mark, problem) and the staged work to read: the fixes PR Watch holds for the PR, as their diff. Read the
  staged work with the earlier findings: a finding the staged work already fixes is not raised again. With them
  come two blocks when they apply, both read before any finding: `ticket's rules:` (your user's instructions for the
  ticket, as PR Watch's session on it had them: a finding never asks for what they rule out, such as a title, a PR
  state or a layout they set) and `the story's decisions:` (below).
- **Later reviews:** after the first private review, self-start lists the earlier findings. Read what changed since
  (`prw read pr <repo> <n> range <old> <new>` for the head you reviewed, or `git range-diff --creation-factor=100 origin/<base>
  <old> <new>` after a rebase or a rewrite: each commit paired with its old self, however much its patch changed) and
  the code those lines call and that calls them (a fix that breaks its neighbour is found); check each earlier
  finding: fixed, still there, or no longer true; one marked done or not relevant is settled, never raised again. A new
  finding outside the changed lines only for a real defect (wrong behaviour, data loss, a race, security), wherever it
  is; anything minor only in the changed lines. When the PR changed a lot since its last full review (40 % of its
  lines or more) or a merge commit came since, review it all as a first review. Review now on the card always starts
  a full review, also at a head reviewed before: findings marked done or not relevant stay settled. Why: the
  maintainer, "how come in github it is easy to reach the nothing outstanding stage from the pr watch, but for my prs
  after I fix something it always finds something else to fix": each push got a fresh full review that found what
  the last one did not look at.
- **Method:** §3 and §4 as in a normal pass, critical first. The ticket: self-start's `ticket:` line names it. Read it
  with the jira-ticket skill (`prw jira fetch <KEY>` prints the XML; nothing is written to `tickets_dir` or anywhere
  else), then the same for its parent; a fetch that fails: say so in the summary and review against the
  description. Go through its criteria one by one, before any detail. The criteria are only what the ticket (or, with
  none, its parent) lists as such, under any heading (Acceptance criteria, Definition of done, Requirements,
  Given/When/Then), never made up from the description. A criterion partly met or missed is a finding that names it as
  `ac`. Self-start's `ticket: none` line: the PR names no ticket, so there is none to read: review it against its
  description. Then the whole files; find, disprove, check it is not a decision already taken. Skip §1 (the gates are
  for others' PRs), §2, §5 to §8: no posting, no verdict, no record in `tickets_dir`.
  Why: the maintainer, 2026-10-10, on criteria a review had numbered or made up itself: "then maybe those aren't
  ACs, to not confuse them with ACs from actual ticket".
- **Severity:** each finding is `critical` or `minor`. Critical: a criterion partly met or missed (the finding names
  it as `ac`, a finding about the code), wrong logic or flow, data loss, races, security, and a log line's format or
  a metric's name, type and labels that differ from what the ticket asks for (they must match character for
  character). Minor: a description that misstates the code, the tests or the merge risk. Style, formatting, naming and
  wording are not findings at all ("What to raise", §4).
  Why: the maintainer, "I would hope all the critical issues related to the ticket would be caught in the first
  review run": a criterion's gap on a PR of theirs came on the 4th pass.
- **Another service is a heads-up, never "Do not merge".** When the PR works only once another service ships its
  part (it sends a field, it reads the message), say it once as a heads-up in the summary: which service must ship
  what. Never as a finding (an open finding holds Merge), never as "Do not merge" or "merge after": the merge breaks
  nothing here, and where a merge to main deploys by itself, holding it holds the deploy for nothing. "Do not
  merge" stays for what the merge itself breaks: the build, data, a contract.
  Why: the maintainer, 2026-10-03, after a private review turned "deploy after the other service sends `result`"
  into "Do not merge before": "not a hard blocker, just an inter service communication hiccup".
- **Decisions:** self-start lists the story's decisions, each with its date, its link and its whole text. Read each as
  you read the ticket, and give each a verdict in the findings file's `decisions`. The ticket, Jira, the architecture
  and the decisions each have a date; when they disagree, the newest wins. `agree`: nothing to do. `doc lag`: the
  decision is newer than the architecture; the PR follows it and stays ready, and `says` names what the architecture
  has yet to say. `against`: the architecture changed after the decision and says otherwise; `says` is what it says
  now, `link` its permalink. PR Watch then asks the architect which holds, and the PR waits for the answer. A
  decision is never a finding.
  Why: the maintainer, 2026-10-19, settling that the newest of them wins and that the review reads every decision.
- **Write one file, the findings file self-start named** (the Write tool), and nothing else anywhere:

```json
{"head": "<the head self-start printed>", "summary": "<one line>",
 "findings": [{"file": "src/app.ts", "line": 42, "title": "<its point, at most 8 words>",
               "problem": "<plain words, one problem>", "fix": "<a small snippet>",
               "earlier": "<id of the earlier finding, when it is still there>",
               "severity": "critical", "ac": "<the criterion it is about, when it is about one>"}],
 "acs": [{"ac": "3", "says": "<the ticket's own words>", "verdict": "met", "file": "src/app.ts", "line": 40,
          "test": "<the test that shows it>"}],
 "acs_from": "<their heading as the ticket writes it>", "acs_key": "<the ticket they are in>", "acs_numbered": true,
 "decisions": [{"id": "d1", "verdict": "agree", "says": "<for doc lag or against>", "link": "<for against>"}]}
```

  Each finding as a comment would say it (§5): one problem, plain short words, the fix as a small snippet, the
  line the problem is on in the new file. An earlier finding still there goes in again with its id as "earlier"
  (it keeps the person's mark); an earlier one not named again counts as fixed, except one marked not relevant or
  left as is: it stays, with its mark. A finding about the PR's
  description or title has `"where": "description"` (or `"title"`) in place of `file` and `line`, and its `fix` is
  the text to put there; the page shows it under "The PR description".
  Why: a finding about the description anchored on a code line was shown under a file, and its fix (an edit of the
  description, no push) was never seen as one.
- **Each fix closes the problem.** `fix` is your best fix, checked to close it: its other instances, transactions at
  the same moment, retries, ordering, the ticket's own promise. One that only narrows it is not the fix (`"closes":
  false`, which `self-end` refuses). A smaller fix or a fallback ("name it in the CHANGELOG", "out of scope") goes only
  in `"fallback"`, beside the full fix, with `"stays"`: what it leaves open.
  Why: a fix that only narrowed a problem was offered as the answer, and the problem came back on the next pass.
- **The ticket, criterion by criterion, in `acs`:** each criterion is met, partly, missed or out of scope, with where
  in the code it is met and the test that shows it. `says` is the ticket's own words; `ac` is the ticket's number, or
  with none its place in the ticket's order. `acs_from` is their heading as the ticket writes it, `acs_key` the ticket
  they are in, `acs_numbered` true only when the ticket numbers them. Neither lists any: `"acs": []` and `"acs_from":
  ""`; the card then says the ticket has none. Each criterion partly met or missed needs a finding about the code that
  names it as `ac`, or `self-end` refuses the file. On a recheck self-start prints the earlier table: write again only
  the rows the change touches, and leave out `acs_from`, `acs_key` and `acs_numbered`. A fetch that failed: leave out
  `acs` and `acs_from`; the next pass reads the ticket again.
- **The pass:** self-start's `pass:` line says what this pass is. A recheck names the head the last review read and
  prints the `range:` to read (`prw read pr <repo> <n> range <old> <new>`, or `git range-diff` after a rebase or a rewrite). A full
  review says why: the first one of the PR, or Review now at a head reviewed before. Review it all then.
- **Settling a finding with your session:** your session may answer a finding with a better fix or with evidence.
  Give your verdict on its answer with one command: `prw review settle <repo> <pr> <id> agreed "<the fix in a few
  words>"`, or `"not a problem" "<why>"`, or `"left as is" "<what stays open>"`, or `round|repeated "<the review's
  position>" "<your session's position>"` (no agreement yet). Each round must bring something new. A repeated position,
  or the third round, goes to the person as "your call"; answer that finding no more.
- **Each finding has a `title`:** its point in at most 8 words, the point first: "AC 3 not met: empty cap still
  refused", "The retry never stops on a 400". The My PRs card lists each finding by it; a finding named again with
  none keeps its earlier title.
  Why: the maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little
  structure". A row showed the problem's first line, cut mid-word with "…".
- **End:** `prw review self-end <repo> <pr>`. It reads the file into the record the page shows; when it says the
  file does not read, or that the head moved, fix the file or review the new head and run it again.

## The review advises; it never has the last word

This review is a helper: it finds problems people might miss, and it can be wrong. The author and the
human reviewers decide. Why: an automated reviewer that blocks on its own findings turns its mistakes
into stalled PRs.

- **Findings never block.** They are posted as `COMMENT` reviews, never `REQUEST_CHANGES`. Withholding
  our approval is not a block: other reviewers can still approve and merge.
- **Only one thing of ours may block, and it is mechanical:** the short **"reviewing" lock** while a pass
  runs; it always comes off at the end of the pass. Checks that ran on an old main are the repo's own
  **"Stale main"** check (a workflow in the repo, a commit status on the PR's head), not ours.
- **The author can overrule any finding** by resolving its thread (every comment says so); a resolved
  thread is withdrawn and never raised again.
- Write findings as plain facts with their sources linked, so they are easy to check — and easy to
  reject when they are wrong.

## The one rule that outranks the others: a review after the merge is worth nothing

One PR merged 45 minutes into a review that had 15 verified findings ready. Another merged while a
verification workflow was still running skeptics. Hours and a session's tokens, zero effect.

So the review is locked before it starts: **a `REQUEST_CHANGES` whose body is a `Reviewing · step N of 6`
status line, posted before the diff is read and refreshed about every minute** (§5). That holds the merge while the pass runs, which is what makes a careful
review affordable — the work cannot be thrown away by a merge landing mid-pass. The lock is the reason
a review is allowed to take time.

It is a lock, not an opinion, so it comes off the moment the pass ends, replaced by the real verdict.
Leaving it up is the opposite failure: blocking a PR that is ready.

With the merge held, still do not sit on what you already know. Post the one to three things that are
plainly wrong as you find them, and deepen the same comment by editing it. Verification decides whether
a finding is *right*, never whether it gets posted at all.

- No Workflow for a PR review. It is a read plus, at most, one build you start in the background.
- One mutation run, for the single claim whose cost of being wrong is real. Not one per finding.
- One skeptic at most, only for a claim you cannot settle by reading. Never three.
- A run killed by the session limit is not resumed. What survived is what you have.
- Re-check `gh pr view --json state` before every post and before every deep run. Make the check
  **stop the post**, not just print: `[ "$(gh pr view $PR --json state -q .state)" = OPEN ] && gh api …`.
  A loop that echoed the state and posted anyway put a triage note on a PR a minute after it
  merged.

## 1. Gates — before reading a line of the diff

*Check that the PR may be reviewed at all before reading its diff.*

```bash
gh pr view "$PR" --json number,state,mergedAt,isDraft,author,headRefOid \
  --jq '"PR \(.number) \(.state) merged=\(.mergedAt) draft=\(.isDraft) author=\(.author.login) head=\(.headRefOid[0:8])"'
```

**Author.** `$ME` (the reviewer) → stop. The reviewer reviews their own work; `gh` runs from their
account, so anything posted there reads as them leaving notes for themselves. Their corrections go in the PR
**description** (`gh pr edit <n> --body-file -`); measurements go in one "Measurements" comment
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
`prw review start-pass` (or `claim`) said yes, end the pass before you stop: `prw review end-pass <repo> <pr> --head <head>
--no-mark` (the lock off, the claim released), or `prw review release <repo> <pr>` when no lock went up. Why: a claim left behind blocks every pass on that head, also one the person asks for, for 3
hours.

## 2. Pick one PR — the smallest, unless a stack says otherwise

Review one PR at a time: take it to posted comments, its verdict and a written `WORK.md` before
opening the next. Never mix findings of two PRs in one pass.

When the ask covers several PRs ("review all open PRs"), go through them one after another in the
same run **without stopping to ask** between them, and report once at the end. Why:
"I said review all means sequentially but without me in the loop" — stopping for a "go" after each PR
was the wrong reading. Stop only when the ask names a single PR.

```bash
gh pr list --state open --limit 500 --json number,title,author,additions,deletions,changedFiles,baseRefName \
 --jq '.[] | select(.author.login != "<me>")
       | "\(.additions + .deletions)\t\(.changedFiles) files\tPR \(.number)\t\(.author.login)\t->\(.baseRefName)\t\(.title)"' \
 | sort -n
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
every stop after the claim** (the second guard, MERGED / CLOSED, an error): `prw review release <repo> <pr>`, or
`end-pass` with `--no-mark` when the lock is up. Only the holder can.

**One plain command per Bash call.** The session runs in don't-ask mode: a Bash call that is not on its list is refused,
and nobody is there to allow it. A compound command never matches the list: `;`, `&&`, a pipe into another command,
`$(...)`, a `VAR=value` in front, a heredoc. Why: on one pass six steps were refused this way; the session found
another way for five, but its finished lock stayed on the PR in full. A backslash before a space is refused whatever
the list says (seen live: `git blame -L /a\ ==\ b/,+1`): quote that argument (`-L '/a == b/,+1'`). So each call is one
command with its values written in: `<owner/repo>` and `<pr>` from the prompt, `<repo>` its short name there, and what an
earlier call printed (`<head>`, `<lock>`).
**Text arguments go in single quotes** (a detail, a finding): a `$`, a backtick or `!` from the code is then plain text. In
double quotes Bash reads `${IN_PLAY_ENABLED:false}` as a variable and the call is refused. A single quote inside the
text is written as `'\''`, or left out. Its exit code shows in the result: no `echo $?`. Write files with the Write tool,
in the folder the session starts in: a review or a note to post is a file you write there first. Search with `grep` or
`rg` in Bash (or the Grep tool); look for files and folders with `find` (or the Glob tool, a pattern like
`<tickets_dir>/<service>/*/*/WORK.md`), never `ls`: it is not on the list. `find` only reads (no `-exec`, `-delete` or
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
prw review start-pass <repo> <pr>
gh pr view <pr> -R <owner/repo> --json state -q .state
prw read refs sync
prw jira fetch <ticket-key>
```

Reading and finding (§3, §4): the diff and its `@@` anchors, the repo's history of review comments (page by page),
a job's attempts; then the findings, a JSON file you wrote (`{"body": "", "comments": [...]}`); then main and the
checks (only to read why one is red; never to wait for one).
<!-- one plain command per Bash call -->
```bash
git diff origin/main...origin/<branch> -- <path>
gh api "repos/<owner/repo>/pulls/comments?per_page=100&sort=created&direction=desc&page=1" --jq '.[] | [.html_url, .body[0:300]]'
gh api repos/<owner/repo>/actions/runs/<run-id>/attempts/<attempt>/jobs --jq '.jobs[] | [.name, .conclusion]'
gh api repos/<owner/repo>/branches/main --jq .commit.sha
gh api "repos/<owner/repo>/actions/runs?head_sha=<head>&event=pull_request" --jq '.workflow_runs[] | [.name, .pull_requests[0].base.sha, .conclusion]'
gh pr checks <pr> -R <owner/repo> --json workflow,name,bucket
gh pr checks <pr> -R <owner/repo> --required --json name,bucket,link
prw review post <repo> <pr> <review-file>
```

A next round: the threads, a resolve, a round's review folded away.
<!-- one plain command per Bash call -->
```bash
prw review threads <repo> <pr>
prw review resolve <repo> <thread-id>
prw review hide <repo> <pr> <review-id>
```

The end, in one call, after the findings' review is up: `end-pass` pushes the finished body, dismisses the lock (kept
shown: the record of what the review did), posts the verdict and the triage note (a file you wrote; it goes up last
and your older notes are deleted), marks `<head>` and frees the claim (§5, "The verdict").
A push during the pass does not change what you read: `--head` is always the head self-start printed, and your comment
links name that head too. `end-pass` refuses another head. The new head gets its own pass. Why: a mark for a head the
pass did not read says its lines were checked there when they were not.

**The tools PR Watch gives a pass are its words.** `prw report "<what went wrong>" --pr <repo> <number>` tells the
maintainer of a problem you cannot solve; `prw read refs` reads the reference repos; `prw libfile` reads a pinned
library; `prw review ...` is the pass itself. Nothing else of PR Watch's is on the list.

## 3. Read the ticket, then the whole files

Use the `jira-ticket` skill for the ticket and its parent. The ticket is the key the PR's branch, title or description names
(`gh pr view`); none named: there is no ticket to read, step 2 is skipped and the review is against the description. Sub-task descriptions usually export
empty; scope comes from the parent story's ACs. Never infer an AC from a PR title. If Jira is
unreachable, say so in the record and mark verdicts unknown.

Read whole files at PR head, never just the diff, and diff three-dot — two-dot lies when the branch
is behind `main`:

```bash
git fetch origin "$BRANCH" --quiet
git show "origin/$BRANCH:$PATH_IN_REPO"
git diff "origin/main...origin/$BRANCH" -- "$PATH_IN_REPO"
```

The reference repos (`prw config reference_repos`: for example an architecture repo with ADRs and
per-domain docs, and a platform library — read the source) are the authorities on contracts and on
what a shared library actually does. Sibling services are the authority on house convention.

**Read the reference repos at their latest main, and only through `prw read refs`.** Why: a platform library
checkout was found 3 days behind GitHub, so a review would have taken old code for the truth; and those
folders may hold the person's own work, so the review never pulls, checks out, resets or edits there.
Fetch them once at the start of the pass, right after the lock; every read then goes to
`origin/<default branch>` at the commit that fetch recorded (where to look: the `check-reference` skill):

```bash
prw read refs sync                                # git fetch each one: "<repo>: main at <sha>", or why it failed
prw read refs ls <repo> [<dir>]                     # a folder's names
prw read refs grep [-i] <pattern> [<repo>] [-- <path>...]   # <repo>:<path>:<line>:<text>
prw read refs show <repo> <path>                    # one file
prw read refs permalink <repo> <path> [<line>|<a>-<b>]   # the link for a comment, at the commit read
```

Never `cat`, `Read` or `grep` those folders themselves: they hold the checked-out branch and its local edits.
**A fetch that failed** (exit 1; its line says why): go on with what is there, write it in the record's
Scope ("platform: fetch failed (<why>); read main at def5678 as of 2026-09-23 10:01 UTC"), and end every
finding that rests on that repo with "(platform as of 2026-09-23 10:01 UTC)", in the comment and in the record.

**What the version the repo pins really ships: its files in a package cache, through `prw libfile`.** Why: the
reference repos are read at their latest main, so they cannot answer for an older version the repo pins (1.6.0 when
main is 1.9); a review was refused `unzip -p` on that jar and could not confirm its point (2026-10-08), and a repo in
another language has no jar. Find the jar or the folder in the cache of the repo's tool: Maven's
`~/.m2/repository` or Gradle's `~/.gradle/caches/modules-2` (jars), NuGet's `~/.nuget/packages`, this checkout's
`node_modules` (npm, yarn, pnpm) or `.venv/lib` (Python), `~/go/pkg/mod` (Go) or `~/.cargo/registry/src` (Cargo). Search
a cache with `libfile`, never a raw `find` or `grep` there: it is refused. Then:

```bash
prw libfile <jar|folder>                  # its entries (a folder's files), one per line
prw libfile <jar|folder> META-INF/        # the entries under a folder
prw libfile <jar|folder> <entry>          # one entry's text
prw libfile <file>                        # a file's text
prw libfile <cache|folder> --find <name>   # folders, files and jar entries whose name holds <name>, under one cache or folder
prw libfile <cache|folder> --grep <text> [--include <glob>]   # files whose text holds <text>
```

It reads only inside those caches; no `unzip`: it is not on the list.

**Write the questions the change must answer, once you have the ticket and the diff.** One question per acceptance
criterion and per explicit ask of the ticket (its source: "AC 1", "ticket", a requirement's name), then the change's
own (source "the change": what the diff touches that the ticket does not name), then the standing ones (source
"always": CI on this head, earlier comments answered). Each is a plain yes-or-no sentence. They stay with you and in
`WORK.md`; none goes on the PR.

## 4. Find, disprove, then check it is not a decision already taken

**What to raise: logic and flow, not small stuff.** Raise what changes behaviour or misleads: an acceptance criterion
not met, wrong or missing logic, a broken flow, data loss, races, security, a test that cannot fail, and what the
merge itself breaks (a setting renamed while an override still sets the old name, a migration that loses or locks
data, a contract a caller still uses). Two kinds of text must
match the ticket exactly and are findings when they do not: the format of a log line the ticket asks for, and a
metric's name, type and labels. Everything else about form is not raised, not in a comment, not in the triage
note, not in a private review: code style and formatting, naming, wording, the order of imports, how the
description is phrased. Why: the maintainer (2026-10-03): "we try to not annoy our devs with small stuff, only
logic and flow stuff, I close my eyes on code style sometimes, and wording, it is important that log format matches
the ticket requested format, as well as metrics, but other namings/wordings, not as critical".

**A small cleanup near the change is the boy-scout rule, not scope creep.** A stale comment fixed, an unused import
gone, a name made clear, a copy made one helper, in the files the PR touches: not raised. Raise it only when it
changes behaviour (the "behaviour changed" check below) or rewrites far past the change, such as another class or a
rename across files. Why: the maintainer, 2026-10-19: "let's adopt the boy-scout rule of coding".

**Someone else's PR: its description is not reviewed.** Never an ask about it, empty or not: no thread, no ask in
the triage note, no "(description)" finding in the record; also on a recheck. What it should have warned about is
raised as itself when it is a real merge risk: a thread on the line that makes it, or, with no line, an ask in the
note ("BatchSize is renamed to MaxRowsPerRun: an existing BatchSize override stops working on deploy"). It is an
ask like any other, under the rule above. With no ticket, the description still says what the PR means to do: review
the code against it. Your own PR (private mode) is the exception: its review still reads the description against
the code, and one that misstates what the code does, what was tested or what is risky to merge is a minor finding
(`"where": "description"`). Why: a pass asked for an empty description to be filled in, the code right; the
maintainer, 2026-10-13: "since when it's so important that a PR has a description, that we are reviewing?".

**An ask on the title holds nothing.** It goes in the triage note only, in words (the text has no line for a
thread), and in the record's Findings marked "(title)". When it is all that is open (no thread of yours open, no
other ask in the note), your file starts with that line: "One ask on the title." ("Two asks on the
title."), the ask under it, and the pass ends as with nothing outstanding: `--verdict approve` where
start-pass's `verdict:` line allows it, else `--verdict comment` ("ready for approval"). `end-pass` refuses
`--verdict request` then (nothing done). A PR not into `main` keeps its change request: it is never
approved (§5). Why: a pass held a PR with a change request for a description that did not name its new migration,
the code right; the maintainer: "the reviewer session didn't approve cause of the PR description, it's not that
critical should be a blocker". Your own PR (private mode): unchanged.

A finding may be posted only after a pass whose sole job is to **disprove** it:

- "unused" → `git grep` the whole tree at head, on `main`, and in tests
- "does not exist" → grep for it
- "behaviour changed" → three-dot diff against `main`
- "this test cannot fail" → name the production line you could delete with the test still green;
  if it is the claim that matters, mutate and run once, and keep the test runner's line
- "this PR broke a test it does not touch" → **check the job attempts before blaming the PR.** A run
  whose conclusion is `success` can still contain a failed first attempt, and `gh pr checks` shows
  whichever it likes. Get the job's own run and compare attempts (`$JOB` = the failing job's name):
  ```bash
  gh api "repos/$REPO/actions/jobs/$JOB_ID" --jq '.run_id'
  gh api "repos/$REPO/actions/runs/$RUN_ID" --jq '.run_attempt'
  gh api "repos/$REPO/actions/runs/$RUN_ID/attempts/<attempt>/jobs" --jq '.jobs[] | [.name, .conclusion]'
  ```
  One call for each attempt.
  Same commit, same base, red then green = a flaky test, and the PR is innocent. Real case: a red
  build was blamed on a PR that only bumped a framework's patch version; attempt 2 passed unchanged,
  and the flake was in a test already on `main`. One green run on `main` is not a baseline for a test
  that can flake — comparing a single green run against a single red one proves nothing.
- "the contract says X" → read the schema or OpenAPI, not its examples; trace the value to the
  producer. Real case: every doc example showed an id field as `<prefix>-<uuid>`, the schema said
  `type: string`, and the producer emitted a bare UUID. The finding would have been wrong.
- **"this is redundant, the value is already carried over there"** → redundancy is about **readers**,
  not about the value existing twice. A header and a body field are different channels with different
  consumers: a filter, a gateway or a mesh policy can act on a header without ever parsing the body.
  Name who reads each channel before calling either one redundant. Real case: a PR added a tenant id
  header to the client of one service, and the comment argued "the tenant is already a required body
  field". The user pushed back — correctly — that a header and a body are not the same thing. The
  finding survived only after checking consumers: the sibling services reject a call without the
  header (a filter in the shared tenancy library), the called service has no such filter and no mesh
  policy reads the header, and its service design puts the tenant in the body on purpose. Same
  conclusion, sound reason — and the comment had to be rewritten in place.

Then search the repo's own history. "The ticket says X, the code does Y" is the exact shape of a
finding that has usually already been argued out and settled the other way:

```bash
gh api "repos/$REPO/pulls/comments?per_page=100&sort=created&direction=desc&page=1" --jq '.[] | [.html_url, .body[0:300]]'
```

Page by page, then `grep` the names, flags and rules you are about to flag in what you read.

A class that existed and was **deleted** is a decision, not an oversight — find the comment that
removed it. Real case: `app.region` vs `app.default_region` was raised across two rounds; PR 1
had settled it weeks earlier and deleted the override on that decision.

What does not survive goes in "Checked and clean" in the record, never on the PR.

**Settle each question, never half-way.** One line with what decided it: yes, or no. A question you could not settle
is answered no with "not settled: <why>", and its why is also a limit of the review, never a yes. Before the verdict,
write down the broad search (the changed files and lines you read for anything else, and how many new problems that
found) and each thing you did not check. They go in `WORK.md`, not on the PR.

## 5. Write and post

Follow the `writing-std` skill: the author may be a non-native speaker reading this cold.

Plain, factual, straightforward. State what the code does and what it should do. No rhetorical framing,
no verdict as a headline, no cleverness — "Green-but-wrong is inverted here: the red test is telling the
truth" is a sentence the author has to decode before they learn anything. Write "The test fails because
X. Expected: Y." Keep the same register in the triage note: it is a short factual statement of what is
wrong, not a summary with a thesis.

**The conclusion goes in the comment; the mechanism goes in `WORK.md`.** "`save`
never throws here. This `catch` never runs. The rollback code inside it is dead." Then `Expected:` and
the snippet. The mechanism — merge does not flush, the write happens at commit, commit is outside the
`try` — is what *you* needed to be sure; the author does not need it to act, so it goes in `WORK.md`,
not the comment. A comment that walks through four steps before saying what is wrong costs the author
a read before it gives them anything.

**Every comment must ask for a change.** No praise, no "just noting", no summary of the PR, nothing
another reviewer already said, nothing already fixed — read the existing threads first. One problem
per comment, under ~100 words, this shape:

1. What happens now, in short sentences.
2. Why, only if it is not obvious.
3. `Expected:` one line.
4. A **small snippet** with the fix — the few lines that change, never a whole method.
5. **Links inside the sentences** — each claim links its source right where it is made, never a list at the end.
6. **No last line about AI or resolving.** PR Watch adds it to every comment it posts, once: the AI note, and for an
   inline comment the way out (the author resolves the thread to overrule it). Write none yourself.
   Why: the author must be able to overrule a comment without a round trip; a resolved thread is their answer. The
   maintainer (2026-10-27): "a footer note on each github comment ... generated by AI".

> The reminder is [read **before** `send`](https://<host>/<org>/<repo>/blob/<head-sha>/src/…/reminders.go#L88-L94).
> If this read fails, `send` never runs and the reminder stays QUEUED, which
> [story AC 3](https://<jira>/browse/ABC-123) forbids.
>
> Expected: send first, count after.
>
> ```go
> sent, err := reminders.Send(reminderID, channel)
> if err == nil { metrics.RecordSent(age, channel) }
> ```

**Back every claim with a reference the author can open, linked inside the sentence that makes it.**
Why: a claim without its source makes the author either trust the reviewer or redo the search; one
link lets them check it in seconds, and a wrong claim gets caught before it costs a round trip. The
link sits on the words it proves ("the chart [sets `service.namespace`](…)"), so the reader sees which
fact rests on which source — a separate list at the end loses that. The comment stays short — the
mechanism still goes in `WORK.md` — but every fact it states is linked where it is stated:

| The claim rests on | Link to |
|---|---|
| code in this repo | a permalink at the reviewed head sha: `https://<host>/<org>/<repo>/blob/<sha>/<path>#L<a>-L<b>` (never a branch name — it moves) |
| code in another repo (platform library, sibling service) | a permalink at that repo's commit you read; for a reference repo, `prw read refs permalink <repo> <path> <line>` |
| the ticket or story | the Jira issue URL, naming the AC ("AC 4") |
| an architecture decision or doc | the ADR / doc file permalink in the architecture repo, with the line (`prw read refs permalink`) |
| a CI failure or log | the job run URL (and the step) |
| an earlier decision or review thread | the PR comment URL (`#discussion_r<id>` / `#issuecomment-<id>`) |
| something you ran (test, mutation, promtool, SQL) | the exact command and its result line, in one code span, and the tool version |
| a fact you could not verify | say so in the comment ("not verified: …") and ask the author to confirm — never present it as fact |

The triage note and the approval body follow the same rule: links inside the sentences. Links that
point at a moving target (branch, `main`, "latest") are wrong — pin them to a sha.

Use a ` ```suggestion ` block only when the fix replaces exactly the commented lines; an empty one
deletes them. The review body carries only what cannot be anchored to a changed line, or is empty.

**An explanation earns its place only next to an ask.** Before posting, strike every sentence that just
describes what the PR does. If what is left asks for nothing, the comment has nothing in it for the
author — do not post it at all. Explaining the change back to the person who wrote it is the most
common way a comment ends up costing them a read and giving them no action.
### Checks on an old `main`: the repo's Stale main check says it, not the review

Why it matters: "we had some problems when PRs were merged with green checks, but changes were made on main and
checks remained green against the old main, and merge broke main." Green checks only prove the PR against the
`main` they ran on. That check is each repo's own "Stale main" workflow now (a commit status on the PR's head, red
until the author updates the branch); the maintainer, of pr-watch's old guard: "it's unrelated to this app".

So the review posts **no** `REQUEST_CHANGES` for it (nothing would release it after the author's update). Read the
check with the others (`gh pr checks <pr>`): red, the triage note says it in one line ("update the branch: main
moved"); it is not a finding, but the approval waits for the update (end with `--verdict comment`, below).

**Never approve a PR whose base is not `main`.** Why: "don't approve PRs not into
main". A stacked PR (base `ABC-123`) gets inline comments and `REQUEST_CHANGES` at most; the approval
waits until it targets `main` and its checks ran against the latest `main`. Check `baseRefName` before
every `APPROVE`.

(Seen once: a PR, green and conflict-free, did not compile merged into `main` — another PR had landed a
test calling an old constructor it changed. That is why the rule exists; finding such a break is
not needed to apply it.)

### The verdict — claim the review, then always clear it

Post the verdict without being asked. The opening `REQUEST_CHANGES` is a **merge lock**, not an
opinion about the code: it stops the PR being merged out from under a review that is still running,
which is the failure the top of this file is about. It is what buys the time to be thorough.

**Before reading the diff**, claim the PR and lock it, in one call. Why one call: each action of a pass is a model
turn; about 20 of one pass's 47 were bookkeeping (the maintainer: "bookkeeping takes a lot of actions, I wonder why").
`start-pass` takes the claim, puts the lock up and prints what the pass needs:

<!-- one plain command per Bash call -->
```bash
prw review start-pass <repo> <pr>
```

It prints `head:` (the whole value, for `end-pass`), `base:`, `author:`, `lock:` (the lock review's id), `review
level:`, `verdict:` and `pass:` (`a full review` when the call has `--full`, Review now, else `a review`). It refuses with exit 1 and one line when the PR is not open, is your own, is not reviewed, or
another session holds the claim: stop, nothing was posted. Exit 2: a wrong call or something broken; stop and say why.
The session is the one PR Watch started: the commands know it, so no call names a session.

**Keep the body a live status with visible progress.** Why: "update the status of
the review instead of just 'reviewing' in requested changes message, about every 1 min", then, on a bare
step line: "this is not enough … some kind of progress to be seen". A bare `reviewing` gives no sign
the pass is alive or how far it got.

PR Watch builds the lock's body from the step you give it: one line, `**Reviewing** · step 4 of 6 · <the detail> ·
7 min`, then the stepper of the six steps, Lock, Ticket, Code, Find, Comments, Verdict. Say where you are at each change,
and PR Watch refreshes a live lock about every minute by itself:

<!-- one plain command per Bash call -->
```bash
prw review heartbeat <repo> <pr> --step 3 --detail 'reading the code, 9 of 19 files'
```

The steps are 1 Lock (done by `start-pass`), 2 Ticket (skipped when the PR names none: start at 3), 3 Code, 4 Find,
5 Comments, 6 Verdict. Name a step you skip from the start in the same call, `--skip '2=no ticket'` (the step, `=`,
why in a few words; once per step): the lock greys it with the reason, and a status at a skipped step counts as the next
one. A pass that waits for something of its own adds `--waiting '<what>'`; leave it out when the wait ends. The detail says **progress only**, in plain words — `3 reading the code, 9 of 19 files`, `4
checking 6 findings`, `5 posting comments`. Never a finding, a verdict or a recap of the PR: text in a
`REQUEST_CHANGES` body reads as an objection, and a finding belongs in an inline comment on its line.

**The review never waits for CI.** Why: the maintainer: "don't wait for CI ... you can say that you wait for a
workflow or architecture analysis or something that you own, you don't own the CI, don't wait on it" (a pass sat
for many minutes on a queued security scan before posting its verdict).
- **Post the verdict as soon as the review is done**, whatever the checks are doing. A required check that goes
  red blocks the merge by itself; one still running is the author's and the merge's business, not the review's.
- **A check that is already red when you post**: read why. Red because of the PR's own code (a test it breaks, a
  scan finding in its files): a finding, no approval. Red for infra (the runner, a mirror, a flaky job): approve on
  the code and say so in one short line of the approval.
- **Only a check GitHub requires counts as red** (`gh pr checks <pr> --required`; the Stale main check aside, below). A red check it does not require
  (a size labeler, a notification) is no finding, holds no approval and gets no line; name a red check by its name
  ("test red"), never "CI red". Why: the maintainer: "CI red should ignore PR size labeler, its non blocking".
- **The repo's Stale main check red, or a conflict with main**: the review is posted as always; only the approval
  waits for the branch's update. End with `--verdict comment` instead of `approve`, and say so in the triage note: the
  push that updates the branch would dismiss an approval.
  Why: the maintainer: "the bot approved changes even with conflicts which is stupid, cause after rebase the approval
  will be dismissed".

**A pass ends when its review is done**: the verdict, then the lock off. It never stays open for CI (above).

**Say what the review checked.** Why: the maintainer, 2026-10-09: "I want to be able to communicate the AI algorithm and
thinking for the author, for transparency". The lock shows, in one closed fold under its bar, the questions the review
set itself, the broad search it made and what it did not check. Write them as you go, one plain command per call:

```bash
prw review ask <repo> <pr> '<source: AC 1, ticket Logs, the change>' '<question>'
prw review answer <repo> <pr> <n> yes '<one line: what decided it>'
prw review answer <repo> <pr> <n> no '<one line: what decided it>' <comment link>
prw review searched <repo> <pr> <files> <lines> <found> ['<earlier comments, one line>']
prw review limit <repo> <pr> '<what was not checked>'
```

Never a finding's text beyond the one line that says what decided a question: it is the answer, not the comment. The
lock shows them at its next refresh (within a minute); a pass with none shows no fold. Ask at Ticket and Code, answer at
Find, note the search and each limit before the verdict.

**Say what the pass is waiting for.** Why: "put somewhere in the reviewing status
what is it waiting for currently, cause Find step 4 is insufficient". The pass waits only for what it runs
itself — a reference repo fetch, its own build — never for CI or an author's push. While it does, say that in the
heartbeat's detail (`waiting for the build of the 4 changed adapters`), and change it when the wait ends.

**When the pass is over, that marker always comes off** — it is scaffolding, never the last word.
Why: "pr review status never reaches the last step, because the last step removes the lock". `end-pass` does all of
it in one call: it gives the lock its final body (`**Reviewed** <short sha> · <N comments | nothing to fix> ·
finished <time>`, the stepper all green), dismisses the lock with `Lock off: this review no longer holds the
merge.` and leaves it shown (dismissed, it blocks nothing, and it is the record of what this pass did), posts the
verdict, then the triage note (a file you wrote; it goes up last and your older notes are deleted), marks `<head>` as
read and frees the claim.

<!-- one plain command per Bash call -->
```bash
prw review end-pass <repo> <pr> --head <head> --verdict approve --note <note-file>
```

`<head>` is the one `start-pass` printed; when a push came during the pass and you read it, the new head you read
(the verdict and the mark go to it; a head you did not read gets no verdict). `--verdict approve` when nothing is
outstanding (an empty approval; refused when the head moved or the PR is not open: it says so, and the rest still
happens); `request` when your findings stand (never for asks on the title alone: §4, refused); `comment` where the
PR's settings keep the approval from the pass (below); `none` or `--no-mark` only on an early stop (a gate, an error).
A pass that ran to its end marks, also when it found nothing new since the last pass at the same head (a reply that
asks nothing): end it as usual, with its verdict line and note; the mark moves, so what you read is no longer news.
`end-pass` refuses `--no-mark` with a verdict or a note, and a PR merged or closed by then needs none: it sees it. A
post GitHub refuses or does not answer in time is exit 1 and one line, marks nothing and frees the claim; the lock
that stays comes off with its final body at PR Watch's next check (`prw review tidy`). Why: a pass at a head
already reviewed took the record for a duplicate and ended with `--no-mark`; its mark stayed before the reply it
read, and the card sat in Your turn with Review now, waiting on nothing.

**What a pass may post: its review level.** `start-pass` prints `review level:` and `verdict:` for this PR (rules
in PR Watch's Settings, per repo and author, most specific wins). Keep to them:
- **Full review**, Approve by itself on: as above.
- **Full review**, Approve by itself off (the default): never `--verdict approve`. Nothing outstanding:
  `--verdict comment` posts "Reviewed: nothing outstanding, ready for approval" and the person approves from the
  dashboard; findings stand: `--verdict request`.
- **Comments only**: `start-pass` posts the lock as for a full review, with its progress, and `end-pass` takes it
  off: the PR is not merged while the review runs. Findings go up as COMMENT reviews as always, then the triage
  note; never a REQUEST_CHANGES of your own, never APPROVE; end with `--verdict comment`: its COMMENT review carries
  the triage text, with no separate note.
- **Not reviewed**: `start-pass` refuses unless it has `--full` (a Review now): then it runs as Comments only.
`end-pass` refuses a verdict the level forbids (nothing done): run it again with `--verdict comment`.
Why: the maintainer, after a pass approved a PR of another team's developer in a shared repo: "I can't approve
their PRs ... pr watch can still review them, so we need to be able to configure what actions are possible per
person, or list of people"; then "I want automatic approval to be togglable, off by default"; and on Comments
only: "it still should lock because it is in the process of review, I don't want it merged until I finish".

What GitHub does that you must plan for:

- A submitted review **cannot be deleted**, and a `COMMENT` review with an inline comment must keep a body or one
  comment, so it cannot be blanked either: the round's review is folded away (`prw review hide`), not deleted.
- A `COMMENT` review posted with an **empty body** disappears on its own once its last inline comment is gone, so
  post finding reviews with `"body": ""`.
- **Dismissing the lock also drops an earlier approval of yours.** The dismissed review becomes your latest, so
  `reviewDecision` goes `APPROVED` -> `REVIEW_REQUIRED`. `end-pass` knows it: on a PR approved at the same head
  before the pass, `--verdict approve`, `comment` or `none` approves again, before the triage note; `--verdict
  request` does not (its findings stand). Do not approve by hand after `end-pass`.
- The dismissal **message is required and permanent**: it lands in a `review_dismissed` timeline event with no edit or
  delete. `end-pass` writes it once.

Then post the real outcome, re-checking `state` first:

- **Nothing outstanding** — every finding of mine fixed or withdrawn, nothing left to ask for → `--verdict approve`.
  The approval is **empty**: it is the whole message. Never recap what the PR does, what the author fixed, or what
  you checked and found correct — they know what they wrote, and a recap is the same noise as a triage
  note saying nothing is wrong. If one thing is still genuinely outstanding for someone else, that one
  thing is the entire body and nothing else goes near it. A required check red for reasons the PR did not cause (a base
  scan flake) is named there too.
- **Findings** — a `COMMENT` review carrying them (`prw review post`, below), then `end-pass` with the triage note.
  Comments inform; they do not hard-block, which is what the dismissal is for.

Author and state gates still hold: never a verdict on the reviewer's own PR, never on one already merged or closed.

One review with all the inline comments. Write its file with the Write tool, as JSON, and post it:

```json
{"body": "", "comments": [{"path": "…/foo.ts", "line": 31, "body": "…"}]}
```

<!-- one plain command per Bash call -->
```bash
prw review post <repo> <pr> <file>
```

`post` sends one `COMMENT` review at the head the claim holds: never a change request, never an approval (`end-pass`
sends the verdict). It prints how many comments went up.

**An answer of exit 1 can mean a line is not in the diff**, and the whole review is rejected, nothing posted. Anchor on
a line inside a hunk of that file at the current head. Read the hunk headers of `gh pr diff <pr>`:
`@@ -132,18 +147,14 @@` → new lines 147..160 are commentable. A file not in the diff goes in the body.
Re-compute anchors if the head moved since you read it.

## 6. Triage: say what CI cannot

**Every pass ends with one triage note**, the last thing in the timeline: what is still open, or "Nothing
outstanding" and why the PR is fine as it stands. Why: the maintainer: "there are no triage notes anymore, saying
that nothing is outstanding, or other stuff that was in triage" (a PR was approved while it still showed comments,
and nothing said why). Its main job is still the gap CI cannot cover: the build is green and the PR is wrong.

**Order is fixed: inline comments first, verdict, then the triage note last.** Why:
"when reviewing, post comments with inline to code and suggested fix, then finally after review do
triage notes". So:
- Every ask about code is an **inline comment on its line, with the suggested fix**. Never put code or a
  fix snippet in the triage note — it points at the inline comment by file and line instead.
- The verdict must agree with what is open. **Never approve while any ask is open**, inline or in the
  note. Open means **our threads that are still unresolved**, plus asks in the triage note; a thread the
  author resolved is closed, whatever the reason. Asks on the title hold nothing (§4, "What to raise"): with only
  them open, the note's first line says "One ask on the title." and the pass ends as with nothing outstanding. The
  description is never an ask (§4). If a new finding turns up on a PR already approved, post the inline
  comment and end with `--verdict request`, never with an approval. An approval plus a note
  asking for a code change was posted once and was called out as wrong.
- Then, after the review is posted, the triage note: which open item matters most and what goes wrong if
  it is not done. One or two sentences per item, no code.
- **Squashing is never an ask.** Not inline, not in the triage note, not in the approval. The author
  squashes from GitHub when merging. Why, on a PR held back only for a squash: "why didn't you
  approve [it]?", then "squash is not a blocker, the author can do it from github". Messy
  commit messages go in `WORK.md` only.
- An ask that has no line to anchor on (push again so CI runs, get a registry fixed) goes in the note
  only, in words. It is still an open ask, so no approval while it stands (an approval was removed for
  exactly this once); an ask on the title is the one exception (above). A merge risk the description left out
  is such an ask when it has no line (§4).
- **Exactly one triage note per PR, and it is the last thing in the timeline.** Any action after it — a
  new review, a dismissal — means a fresh note and the old one deleted, so the
  latest note always sits at the end (`end-pass` does both). "Remove old triage, only one triage at the end, the latest triage."

**When nothing is open** (the approval): `end-pass` writes the note's first line, "Triage: head `abc1234`. Nothing
outstanding."; your file starts under it. One short line
each, only what a reader could take for open: each earlier comment of ours and how it ended (fixed in \`def5678\`,
resolved by the author, withdrawn), a red check and why it is not the PR's (a flake: the failing test and "re-run
the job"), a released hold. Nothing else: no recap of what the PR does or what was checked.
**A build red for the PR's own code**: one line naming the check and what in the PR breaks it; do not repeat the
log.

**Never open it by describing the PR.** Not what it now does, not what is fixed, not what is correct.
A note that starts "the guard is in and both beans are excluded" has told the author nothing they can
act on before they reach the sentence that matters. Start at the problem, or at "Nothing outstanding". Never write
"nothing blocks the merge": the build's colour is already visible.

Lead with, in this order of cost: a business rule misread (money, tenancy, access first); an
architecture or contract violation (cite document and line); an operational consequence (an alert
that cannot fire, a scan on every heartbeat, a record dropped with only a log line); a claim the PR
does not support (on a coverage PR, a test that cannot fail — say which AC cannot be ticked).
Everything else is a follow-up on the story. Sort by cost of being wrong, not ease of fixing: a
duplicate line the build tool already warns about is a follow-up; a value added to an enum the data model
does not contain is not.

```
One of these is wrong, the rest are cleanup.
<what to change, then what goes wrong if it is not changed — one sentence>
Follow-up, not worth a round trip: <the rest>
```

If nothing is open, the note is the short "Nothing outstanding" form above. Then stop.

`end-pass` heads the note with the commit it judges (`**Triage: head \`abc1234\`.**`, and "Nothing outstanding." when
no thread of ours is open) and puts your file under it; never write that line yourself. On any later round, post a fresh note and delete the previous one rather
than editing; §7 says why.

The note carries problems and fixes only. No list of what was checked and found correct, no "the build
is green", no recap of the PR — the author reads it to find out what to do next, and a list of things
already right buries the two lines that need action. The disprove pass still happens; what does not
survive it goes in `WORK.md`, not on the PR.

Every item leads with the action: "Sync the app before the rename, or a failed call leaves the two names
different" — never "A failed call leaves the two names different". An item that only restates how the PR
behaves, with its fix sitting in an inline thread, is a recap wearing a number. Give it the action or
drop it and let the thread carry it.

## 7. Next round — keep old comments honest

A push, a reply, or a new PR in the same story can change an old comment's truth. An event
"`<author> resolved your comment on <path>`" is the author overruling that finding: never raise it
again (the table below), then check whether anything else of ours is still open, and approve when
nothing is. List your threads and check each against the **new** head — `outdated` only says the line
moved. Each thread: its id, `open` or `resolved by <login>`, `outdated`, path:line and its first comment's first line,
then one indented line per reply (`<author>: <text>`), so a reply is never missed:

<!-- one plain command per Bash call -->
```bash
prw review threads <repo> <pr>
```

**Only comments that still ask for something stay open on the PR.** Anything the author cannot act on is
noise that hides the one thing they can: a finding they have already fixed, a comment you withdrew as
wrong, a correction about an earlier comment, a note that something is fine. Resolve its thread — the reasoning
belongs in `WORK.md`, which is where the round-by-round record lives.

- **Fixed, no longer applies, or you were wrong** → resolve the thread. A resolved thread is withdrawn and never
  raised again.
  ```bash
  prw review resolve <repo> <thread-id>
  ```
- **The `COMMENT` review those comments hung off** → fold it away once its threads are resolved. Its body is a
  summary of the round, which asks for nothing, and it cannot be blanked (see §5):
  `prw review hide <repo> <pr> <review-id>`.
- **Still true, badly worded** → leave it. Say it better only in this round's review, and resolve the old thread
  when the new comment is up.

**Correct it, do not narrate the correction.** Own a mistake in one clause only if the author saw
the old version and may have acted on it ("my round-1 comment asked for exactly this; the ask was
wrong"). A version nobody saw is just fixed.

**Every answered thread gets a decision, every round.** Why: "is resolving answered
comments not a part of pr review skill?" — after a round that left three answered threads alone because
the reviewer had written them by hand. **Threads from your own account (`prw config me`) are ours**, whether this
skill posted them or the reviewer typed them; the same `gh` account posts both. Go through each one:

| The author's answer | Action |
|---|---|
| Fixed in the code at the new head | Resolve |
| "done", but only part of the ask is in the code | Keep it open; this round's review says only what is left, with its link and a snippet. Never resolve on the word "done" — read the diff (seen once: three "done" replies, all three half done) |
| "ok" / "will do", but the code has not changed | Leave it open; check again at the next push |
| A question of ours, answered | Resolve |
| **The author resolved our thread** without a fix (disagrees, or the comment is wrong) | The finding is withdrawn: it holds nothing, is not reopened, is never posted again in a later round, and is not repeated in the triage note. Record it in `WORK.md` as "withdrawn by the author". Only a new push that makes the same problem worse in a new place is a new finding |
| Declines a nit, with a reason | Resolve (delivery over perfection) |
| Declines a real problem, with a reason that holds | Resolve; say in the next triage note that it was withdrawn |
| Declines a real problem, reason does not hold | Keep it open; this round's review gives the fact that decides it, once |
| Contradicts an earlier decision of the reviewer's | Do not resolve; tell the reviewer in the report — their call |

Before judging an answer, search for the decision behind the line: a thread asking "why do we log
the ticket number?" was answered "got out" — but `ticket=` in that log came from the reviewer's own
comment on an earlier PR. Taking it out reverses that request, so it went to the reviewer, not to a resolve.

**Stale change requests are PR Watch's to clear.** Why: "don't forget to check for stale
requested changes". GitHub keeps **every** `CHANGES_REQUESTED` review of ours until it is dismissed — not only the
latest. `end-pass` dismisses this pass's lock, and PR Watch's next check (`prw review tidy`) takes off a lock whose
pass is gone. A change request of ours that still stands and no longer holds: say so with `prw report`.

Threads opened by other reviewers (not this account) are theirs to close — if they are fixed in the
code, say so in the triage note and move on.

**The triage note is replaced, never edited.** `end-pass --note <file>` posts the new note and deletes the previous
one, so exactly one remains, the last thing in the timeline. An edited comment keeps its original position and
timestamp, so by round three the newest assessment is dated to round one and sits buried above days of later
activity — the author stops finding it, and a reply of theirs can appear *below* it as though it answered something
newer. Inline comments are anchored to a line, and a second one reads as a separate complaint: when you say one again
better, resolve the old thread.

Do not spend a mutation run re-proving a fix you
can verify by reading — the one exception is a test that was proven vacuous: re-run the same
mutation once and confirm it now goes red.

## 8. Record it

`$TICKETS/<service>/<ROOT-KEY>/WORK.md`, header line per the `jira-ticket` skill.
**Read it before each round** — other sessions write there. Body:

```markdown
## Scope           PR, author, branch, base, what the ticket asked for; which sub-task owns what;
                  the reference repos' commits read, and any fetch that failed
## Ticket vs PR    | AC | Ticket says | PR does | Verdict |   met / partly / missed / out of scope
## Findings        numbered, one problem each, its title (its point in at most 8 words) first, what was posted;
                  UNVERIFIED labelled, never posted;
                  one on the PR's title marked "(title)"; none on its description (§4)
## Checked and clean   what was suspected and disproved, with the evidence
## Todo            what is left, and who has to answer
```

The PR holds the conversation; the file holds the reasoning, so the next round does not start from
zero and does not re-chase a ghost.

## Checklist

- [ ] One PR, the smallest open one unless a stack says otherwise
- [ ] Author is not the reviewer (`prw config me`); PR is OPEN — re-checked right before posting
- [ ] `prw review start-pass <repo> <pr>` before reading the diff (claim and lock; exit 1: stop and say why);
      `end-pass` at the end of the pass (also when it found nothing new: no `--no-mark`), and on every early stop
      after it (`--no-mark`)
- [ ] The verdict its `review level:` and `verdict:` lines allow: `comment` for Comments only, and instead of
      `approve` while Approve by itself is off; never `request` for asks on the title alone
- [ ] No ask about the description, empty or not; a merge risk it leaves out raised as itself (§4)
- [ ] The lock is up before the diff is read; `prw review heartbeat` at every step, progress only
- [ ] Ticket read, or its absence stated
- [ ] Reference repos fetched at the start (`prw read refs sync`) and read only through `prw read refs`; a failed fetch
      named in the record, and the findings that rest on it marked "as of <its last fetch>"
- [ ] Findings posted as they are found, not held for verification; no Workflow
- [ ] Every finding survived a disprove pass and a prior-decision search
- [ ] One problem per comment, under ~100 words, plain factual words with no rhetorical framing, a fix snippet, an anchor inside the diff
- [ ] Every claim links its source inside the sentence that makes it, pinned to a sha (code, ticket AC, ADR, CI run, earlier thread, command + result); unverified facts are labelled and asked, not asserted
- [ ] Blunt: the first sentence of every comment is the conclusion as a flat fact; the mechanism that
      proved it is in `WORK.md`, not on the PR
- [ ] Every comment asks for a change; nothing repeats another reviewer or something already fixed
- [ ] No comment explains the PR back to its author — strike the describing sentences, and if no ask
      is left, do not post it
- [ ] One triage note at the end of every pass (`end-pass --note`): what is still open (only what the inline comments do
      not already say), or "Nothing outstanding" with how earlier comments ended, headed by the head commit
- [ ] Nothing on the PR lists what was checked and found correct, or recaps what the PR does — not in a
      comment, not in the triage note, not in the approval body; that lives in `WORK.md`
- [ ] Every answered thread decided by the table in §7, hand-written threads of the reviewer's account included;
      old threads resolved, never narrated
- [ ] Every comment left on the PR still asks for something; fixed, withdrawn and informational ones resolved
- [ ] `end-pass` ends the pass: it gives the lock its final body, dismisses it, then posts the verdict and the note
- [ ] One plain command per Bash call, the values written in; files found with `find` (or the Glob tool), never `ls`
- [ ] `WORK.md` updated

## This skill is unfinished on purpose

It is a record of what has been learned so far, not a fixed specification, and Claude should edit it during a
session rather than at the end of one. Update it the moment a pattern shows itself:

- **The user corrects the same thing twice.** One correction is a mistake; the second is a missing rule. Write
  the rule down, with the reason, so the third correction never has to happen.
- **A step turns out to be wrong, incomplete or in the wrong order** — fix the step, do not work around it.
- **Something cost real time to work out** — a non-obvious gotcha, a tool that needed a specific flag, a check
  that had to be read before it could be trusted. That belongs here while it is still fresh.
- **A decision was taken and an alternative rejected.** Record the rejected one and why, or it will be proposed
  again in a later session.
- **The user states a preference about how the work is done**, not just what the work is. That is a standing
  instruction and outlives the task.

**You have standing permission to edit this file at any time — do not ask first.** The user has said so
explicitly; treating each edit as something to be approved is the failure mode this section exists to prevent.
Edit it mid-session, the moment the pattern shows, not in a tidy-up at the end.

Write the rule plus its reason — a rule whose reason is missing gets dropped the first time it is inconvenient.
Say plainly, in the reply, that the skill was updated and what changed, so the user can veto it. Two things are
still worth raising rather than deciding alone: a new rule that contradicts one already written here, and
anything that would rewrite an instruction the user gave in their own words.
