---
name: pr-review
description: Review one pull request in any service repo and leave comments the author can act on — plain short English, one problem per comment, a small snippet showing the fix. Locks the PR with a REQUEST_CHANGES before reading it, its body a "Reviewing · step N of 6" status refreshed about every minute, so the merge cannot land mid-review and the pass can take the time it needs. Covers the author/state gates, picking the smallest open PR, reading the ticket, finding and disproving, anchoring comments GitHub accepts, the triage note (what is green-but-wrong, reposted fresh each round with the previous one deleted), keeping old comments honest across rounds, the verdict (claim with a "reviewing" REQUEST_CHANGES, always dismiss it at the end, approve when nothing is outstanding), and the review record. Use when asked to "review PR N", "recheck PR N", "comment on the PR", or "which PR next".
when_to_use: User asks to review a PR, recheck a PR after a push, leave or resolve PR comments, approve a PR, or asks whether a PR matches its ticket. Also before posting any GitHub review comment.
allowed-tools: Bash(gh *) Bash(git *) Bash(python3 *) Read Write Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change skills/pr-review/ in the pr-watch repository. -->

Works in whichever service repo you are standing in. A pass on one PR starts with `start-pass` (§5): it prints
these values with the rest the pass needs. Before that (picking a PR, a question), resolve them once, one
command per Bash call, and write what each prints into the commands below where they say `$REPO`, `$ME`,
`$TICKETS` or `$PRW`. The values come from the pr-watch `config.json` (see its docs/configuration/README.md; everything
is also editable in the dashboard's Settings):

<!-- one plain command per Bash call -->
```bash
gh repo view --json nameWithOwner -q .nameWithOwner
~/.claude/skills/pr-review/config.sh me
~/.claude/skills/pr-review/config.sh tickets_dir
~/.claude/skills/pr-review/config.sh repo_dir
```

In that order: `$REPO` (e.g. acme/payments-api), `$ME` (the reviewer's GitHub login), `$TICKETS` (where ticket
folders and WORK.md live) and `$PRW` (the pr-watch repo: watcher, dashboard, scripts). `config.sh <key>` prints any
other value (`reference_repos`, ...).
Why one per call: a background session runs in don't-ask mode, and a compound command (`VAR=$(...)`, `;`,
`&&`) is refused there (§2, "In a background session").

**Every Bash description is "<what it does> — to <why>"**, the why being what the review wants to know: "read the
REST exception handler at the PR head — to see how errors map to HTTP status", "read the PR's check states —
to know if CI is green on this head". It is shown on the review's card under "What it did", so it is plain, and never
what it found: no verdict or suspicion as fact ("broken", "a bug", "leaks", "missing"); those come only as comments,
after they are verified (a why that reads like one is dropped from the card). pr-watch's own scripts and the
skills' helpers need none. In a background session pr-watch refuses a description without " — to <why>".
Why: the maintainer: "it would be nice to see why the agent is performing these actions, not just that it is doing
them"; then "there's no why here": the rule stood only in §5, deep in this skill, and a session wrote none in 30
descriptions.

Ticket folders follow the `jira-ticket` skill: `$TICKETS/<service>/<ROOT-KEY>/`, and a
story under an epic sits at `<service>/<EPIC>/<STORY>/`. Before writing a `WORK.md`, look for it with the Glob
tool (`<tickets_dir>/<service>/*/*/WORK.md`, `<tickets_dir>/<service>/*/WORK.md`), never `ls` or `find`.

**A PR Watch problem you notice is reported, never asked about.** One of its commands fails, says something wrong
or does the wrong thing: report it in one call and go on, with no question to anyone:
`<pr-watch-ctl.sh> report "<what went wrong>" --pr <repo> <number> [--detail <what it printed>]`
(`<pr-watch-ctl.sh>`: `"$PRW/bin/pr-watch-ctl.sh"`; in a background session the path its prompt gives, as it spells
it: no other is on its list). It shows in the dashboard's Errors panel as a warning, "reported by" this session, and
prints the record's id.
Why: the maintainer: sessions bring what went wrong, PR Watch owns how it travels; a question asked in a session's
window ("should I tell the pr-watch session?") is one nobody reads.

## Who you work with

In private mode you answer to the story's session: the one self-start's `you answer to:` line names. Your problems go
to it, with `<pr-watch-ctl.sh> report` as above: PR Watch delivers the report to that session and to no other. A
review of someone else's PR has no story's session above it: its reviewer is your user.

## Private mode: a review of your own PR, nothing on GitHub

The dashboard's My PRs page starts it ("Review your own PR ... in private mode"). The PR is the reviewer's own:
the findings are for them alone, so nothing goes to GitHub. Why: the maintainer, "otherwise it would look like the
user is leaving themselves comments".

- **Nothing on GitHub:** no claim, no lock, no comment, no review, no approval, no status there, no triage note. The
  session may run only `gh pr view`, `diff`, `checks` and `list`, `gh run view` and `list`, git's reading commands in
  its folder (no `-C`; `git fetch` plain; no `git grep`, its `-O` runs a command: `grep` or `rg`, or `git show
  <commit>:<path>`), `refs.py`, `prw libfile` and `config.sh`, `grep`, `rg` and `find`, and the Read, Grep and Glob
  tools where there are some; it writes only its
  findings file and its status file (below); anything else is refused. No `review-plan.py` either: there is no lock
  to show the questions on.
- **Start:** `watch-prs.py self-start <repo> <pr> <session>` (instead of `start-pass`; the prompt's own command may
  add `--recheck` or `--text`). It prints the head, the
  base, the settings, the earlier findings (id, file:line, mark, problem) and the findings file to write. After
  pr-watch's Auto-rebase changed the patches, its `after the rebase:` line gives the `git range-diff` to read: review
  only what changed and keep each earlier finding the rebase did not touch. (Patches unchanged: no pass at all; the
  findings are carried over to the new head.) When the title or description changed since the last review, it says
  so: check each earlier finding about them against the new text (`gh pr view`).
- **Steps:** self-start's `status file:` line names a file on this Mac for the card's steps (nothing of it goes to
  GitHub). Rewrite it with the Write tool at each step, line 1 `<step> <what is happening>`: `2 reading the ticket`,
  `3 reading the code`, `4 looking for problems` (Lock, Comments and Verdict are skipped in private mode; no ticket
  named: it starts at 3). `self-end` keeps the finished steps. Why: the maintainer, "it's also weird that I don't see
  the review steps in the UI"; a private review has no status on GitHub, so its card had none.
- **Recheck:** after the first private review, a pass's prompt starts it with `--recheck`, as a recheck of others'
  PRs: self-start's `pass:` line says a recheck since the reviewed head, and its `range:` line what changed since
  (`git diff <old>..<new>`, or `git range-diff --creation-factor=100 origin/<base> <old> <new>` after a rebase or a
  rewrite: each commit paired with its old self, however much its patch changed). Read the range and the code
  those lines call and that calls them (a fix that breaks its neighbour is found); check each earlier finding: fixed,
  still there, or no longer true; one marked done or not relevant is settled, never raised again. A new finding
  outside the changed lines only for a real defect (wrong behaviour, data loss, a race, security), wherever it is;
  anything minor only in the changed lines. The `pass:` line says a full review instead when the PR changed a lot
  since its last full review (40 % of its lines or more; after a rebase or a rewrite, the lines that differ between
  its diff then and now) or a merge commit came since the last review: review it
  all as a first review. Review now on the card always starts a full review, also at a head reviewed before (no
  `--recheck`): findings marked done or not relevant stay settled. Why: the maintainer, "how come in
  github it is easy to reach the nothing outstanding stage from the pr watch, but for my prs after I fix something
  it always finds something else to fix": each push got a fresh full review that found what the last one did not
  look at.
- **Method:** §3 and §4 as in a normal pass, critical first. The ticket: with no table yet, self-start's `ticket's
  text:` line gives the jira-ticket skill's fetch (`jira-fetch.sh <KEY>`, one argument: it prints the XML; nothing is
  written to `tickets_dir` or anywhere else), then the same for its parent; a fetch that fails: say so in the summary,
  leave out `acs` and `acs_from` (the next pass reads it again), and review against the description. Go through its
  criteria one by one, before any detail, and write §8's "Ticket vs PR" table into the findings file as `acs`: each
  criterion met, partly, missed or out of scope, with where in the code it is met and the test that shows it. The
  criteria are only what the ticket (or, with none, its parent) lists as such, under any heading (Acceptance
  criteria, Definition of done, Requirements, Given/When/Then), never made up from the description. Each row's
  `says` is the ticket's own words, not a summary; its `ac` is the ticket's number, or with none its place in the
  ticket's order. `acs_from` is their heading as the ticket writes it, `acs_key` the ticket they are in, and
  `acs_numbered` true only when the ticket numbers them. Neither lists any: `"acs": []` and `"acs_from": ""`; the
  card then says the ticket has none. On a recheck self-start prints the earlier table: write again only the rows of
  the criteria the change touches, and leave out `acs_from`, `acs_key` and `acs_numbered`. Self-start's `ticket:
  none` line: the PR names no ticket, so there is none to read: review it against its description. Then the whole
  files; find, disprove, check it is not a decision already taken. Skip §1 (the gates are for others' PRs), §2, §5
  to §8 (of §8 only its table, in the findings file): no posting, no verdict, no record in `tickets_dir`.
  Why: the maintainer, 2026-10-10, on criteria a review had numbered or made up itself: "then maybe those aren't
  ACs, to not confuse them with ACs from actual ticket".
- **Severity:** each finding is `critical` or `minor`. Critical: a criterion partly met or missed (the finding names
  it as `ac`, a finding about the code; self-end refuses a table with such a criterion and none), wrong logic or flow, data
  loss, races, security, and a log line's format or a metric's name, type and labels that differ from what the
  ticket asks for (they must match character for character). Minor: a description that misstates the code, the
  tests or the merge risk. Style, formatting, naming and wording are not findings at all ("What to raise", §4).
  Why: the maintainer, "I would hope all the critical issues related to the ticket would be caught in the first
  review run": a criterion's gap on a PR of theirs came on the 4th pass.
- **Another service is a heads-up, never "Do not merge".** When the PR works only once another service ships its
  part (it sends a field, it reads the message), say it once as a heads-up in the summary: which service must ship
  what. Never as a finding (an open finding holds Merge), never as "Do not merge" or "merge after": the merge breaks
  nothing here, and where a merge to main deploys by itself, holding it holds the deploy for nothing. "Do not
  merge" stays for what the merge itself breaks: the build, data, a contract.
  Why: the maintainer, 2026-10-03, after a private review turned "deploy after the other service sends `result`"
  into "Do not merge before": "not a hard blocker, just an inter service communication hiccup".
- **Decisions:** self-start lists the story's decisions, each with its date and link, under "the story's
  decisions". Read each as you read the ticket, and give each a verdict in the findings file's `decisions`. The
  ticket, Jira, the architecture and the decisions each have a date; when they disagree, the newest wins. `agree`:
  nothing to do. `doc lag`: the decision is newer than the architecture; the PR follows it and stays ready, and
  `says` names what the architecture has yet to say. `against`: the architecture changed after the decision and says
  otherwise; `says` is what it says now, `link` its permalink. The PR is then not ready, and PR Watch asks the
  architect which holds. A decision is never a finding.
  Why: the maintainer, 2026-10-19, settling that the newest of them wins and that the review reads every decision.
- **Write one file, the findings file self-start named** (the Write tool), and nothing else anywhere:

```json
{"head": "<the head self-start printed>", "summary": "<one line>",
 "findings": [{"file": "src/app.py", "line": 42, "title": "<its point, at most 8 words>",
               "problem": "<plain words, one problem>", "fix": "<a small snippet>",
               "earlier": "<id of the earlier finding, when it is still there>",
               "severity": "critical", "ac": "<the criterion it is about, when it is about one>"}],
 "fixed": ["<ids of the earlier findings this head fixed>"],
 "acs": [{"ac": "3", "says": "<the ticket's own words>", "verdict": "met", "file": "src/app.py", "line": 40,
          "test": "<the test that shows it>"}],
 "acs_from": "<their heading as the ticket writes it>", "acs_key": "<the ticket they are in>", "acs_numbered": true,
 "decisions": [{"id": "d1", "verdict": "agree", "says": "<for doc lag or against>", "link": "<for against>"}]}
```

  Each finding as a comment would say it (§5): one problem, plain short words, the fix as a small snippet, the
  line the problem is on in the new file. An earlier finding still there goes in again with its id as "earlier"
  (it keeps the person's mark); an earlier one not named again counts as fixed, except one marked not relevant or
  left as is: it stays, with its mark, until a pass names it in "fixed". A finding about the PR's
  description or title has `"where": "description"` (or `"title"`) in place of `file` and `line`, and its `fix` is
  the text to put there; the page shows it under "The PR description".
  Why: a finding about the description anchored on a code line was shown under a file, and its fix (an edit of the
  description, no push) was never seen as one.
- **Each finding has a `title`:** its point in at most 8 words, the point first: "AC 3 not met: empty cap still
  refused", "The retry never stops on a 400". The My PRs card lists each finding by it; a finding named again with
  none keeps its earlier title.
  Why: the maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little
  structure". A row showed the problem's first line, cut mid-word with "…".
- **End:** `watch-prs.py self-end <repo> <pr> <session>`. It reads the file into the record the page shows; when
  it says the file does not read, fix the file and run it again. An early stop: `self-end ... --none`.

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
re-check before posting is for. If you already left comments on a PR that then merged, delete them
(§6) and keep the findings in the record.

**Another pass already running or done.** Two sessions can still meet on one PR (a pass asked for by
hand while the watch owner reviews it). The claim file comes first (§2, "Watching for new work"); this
check is the second guard. `start-pass` (§5) checks the live lock itself, after its claim; look for a record of this
head before it. By hand, before posting the lock, check both, and stop if either hits:

```bash
gh api "repos/$REPO/pulls/$PR/reviews?per_page=100" --jq '.[] | select(.user.login==env.ME)
  | select(.state=="CHANGES_REQUESTED" and (.body|test("reviewing")))
  | "live lock \(.id) at \(.commit_id[0:7])"'
grep -n "PR $PR" "$TICKETS"/*/*/*/WORK.md "$TICKETS"/*/*/WORK.md 2>/dev/null | tail -3   # a record of this head?
```

A live `reviewing` lock of `$ME` on the current head means another session holds the pass; a record of
the same head means it is done, unless `start-pass` prints `since:`: pr-watch started this pass for what came after
that record (a reply, a review, a resolved thread), so read that and end as usual, also when it asks for nothing; or
`pass: a full review`: the person pressed Review now for the whole PR again (§5). Why: two sessions once claimed the same PR twenty seconds apart; the second lock sat on a PR the first had already approved and had to be dismissed by hand.
If you find this only after claiming, stop your status loop first, then dismiss your own lock with
`duplicate review pass withdrawn <UTC>`, fold it away (`"$PRW/bin/watch-prs.py" hide <repo> "$PR" <lock id>`),
and check `reviewDecision` is unchanged.

**Every stop after the claim releases it.** A gate above, the re-check before a post, an error: once
`start-pass` (or `watch-prs.py claim`) said yes, end the pass before you stop: `watch-prs.py end-pass <repo> "$PR"
"$SESSION" <head> --no-mark` (the lock off, the claim released), or `watch-prs.py release <repo> "$PR" "$SESSION"`
when no lock went up. Why: a claim left behind blocks every pass on that head, also one the person asks for, for 2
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
 --jq '.[] | select(.author.login != env.ME)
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

### Watching for new work

Why: "check once half an hour for open PRs … that don't belong to me … and review them", then "I wish
it would survive restart and work on callbacks", then "make the watcher universal for all [the team's]
repos". True callbacks need a webhook, which needs repo admin rights and a URL the GitHub server can
reach; a laptop usually has neither. So a **LaunchAgent** polls every `check_interval` seconds, with or
without a session running, over every repo in the config, and hands changes to the session. The tooling
is the pr-watch repo (**`$PRW`**, README there), configured by its `config.json` (git-ignored):

```
LaunchAgent <label>  (~/Library/LaunchAgents, every check_interval s, survives restart and reboot)
  └─ $PRW/bin/pr-watchd.py   (reads config.json; gh calls, no tokens)
       ├─ watch: per repo `watch-prs.py check <repo>` -> new line -> events.log ("api PR 178 … · review: auto")
       │         + notification; the line ends with the automatic-review decision
       └─ once after an update: the sweep (`watch-prs.py tidy`) releases a hold the old Stale-main guard left
          standing and folds away what of ours no longer holds. Posts nothing when gh is logged in as
          someone else than "me".
Session: a Monitor on `tail -n 0 -F <state_dir>/events.log
  <state_dir>/actions.log` (tail's `==> file <==` headers and blank lines dropped) wakes the session on each
  line (re-arm on its 30-minute expiry). The SessionStart hook (one in `~/.claude/settings.json`, added by `install.sh --session-list`; it speaks
  only in a clone of a watched repo) runs `$PRW/bin/session-start.sh`: this session's id, the Monitor command (`watch-events.sh <session>`) or,
  when another session watches, the background wait (`watch-events.sh --wait <session>`), plus the PRs
  waiting in every repo.
```

**One session per review pass.** Why: two sessions once reviewed the same PR 20 s apart. Three guards:

1. **One watch owner.** Only one live session follows the events. `session-start.sh` says which command to
   run: the Monitor `$PRW/bin/watch-events.sh <session>` when nobody watches; otherwise `another session is
   watching (<session>) - do not arm`, and `watch-events.sh --wait <session>` in the background (Bash
   `run_in_background`, not a Monitor: silent, no expiry, no usage). The Monitor sends
   `watch-prs.py heartbeat <session>` every minute (`<state_dir>/watch-owner.json`). When the owner closes,
   its heartbeat stops; after 3 minutes the wait prints `the watch is free: arm the Monitor now` — arm it.
   A Monitor that takes the watch (first arm, or after that wait) first prints `PRs waiting for a review
   pass` — the same list as session-start.sh, so an event logged while nobody watched is not lost — then
   the new events. Treat that list like the one at session start. A re-arm while the session still owns the
   watch prints no list; it resumes the logs where its last Monitor stopped, so nothing is lost.
   When the Monitor prints `another session is watching` or `another session took over the watch`, it has
   stopped: start the background wait it names. `the session that armed this Monitor has ended` is meant
   for a session that is gone (killed or closed); if you read it, your session still runs: arm the Monitor
   again with the command it names.
2. **Claim before the lock, skip when refused.** `start-pass` (§5) claims the head before it posts the lock, with
   this session's id (session-start.sh prints it; a background session's prompt gives it), and exits 3 when
   refused. By hand, for every event you act on, before posting the lock, read the head, then claim it:
   <!-- one plain command per Bash call -->
   ```bash
   gh pr view <pr> -R <owner/repo> --json headRefOid -q .headRefOid
   <watch-prs.py> claim <repo> <pr> <head> <session>
   ```
   (`<watch-prs.py>`: `"$PRW/bin/watch-prs.py"`; in a background session the path its prompt gives.) Its exit
   code shows in the result. Exit 0: yours. Exit 3 (it prints the holder): skip the event, post nothing; a pass
   the person asked for: tell them who holds it and stop. Any other exit (a bad argument, a broken config): stop
   and tell the person — never read it as "skip". One exception: `unknown repo <x>; known: …` (exit 1) on a
   pass asked for by hand means the repo is not in the config, so no watcher runs there and nothing can
   collide: go on without the claim, skip `mark`/`release`, and fold your older finished locks there with GraphQL
   `minimizeComment` (classifier `OUTDATED`) on each review's `node_id` (the release would have), since
   `watch-prs.py hide` refuses that repo too. Why:
   a hand-asked review of a repo not in the config hit this; stopping there would have dropped a pass the
   person asked for. A claim is one file in `<state_dir>/claims/`, made with
   `O_EXCL`, so of two sessions exactly one gets it; it expires after 2 h and is then taken over.
3. **Live lock or finished record** (§1) stays as the second guard, after the claim.

Release the claim at the end of the pass, after `mark` (`end-pass` does both), **and on every stop after the
claim** (the second guard, MERGED / CLOSED, an error): `"$PRW/bin/watch-prs.py" release <repo> "$PR" "$SESSION"` (only
the holder can; exit 3 otherwise). The dashboard shows the claimer on the Reviewing now card and the watch
owner in the header.

**Background sessions: the watcher starts the pass itself.** With automatic review on and
`auto_review.background` (the default; needs tmux and Claude Code), no session follows the events: the watcher
starts one interactive session per PR that needs a pass, in tmux (`review-<repo>-<pr>`), one pass at a time,
smallest first (one queued for `auto_review.max_wait`, 15 min, goes first), in its working hours, in the repo's folder (`repos[].folder`, else a clone in
`<state_dir>/checkouts/`), fetched just before (`git fetch origin`: `origin/main` is today's). Its prompt names the
PR, the session id to claim and release with, pr-watch's scripts as its list spells them, the two folders it may
write in (the review record in `tickets_dir`, and its own folder for the status file) and the time limit
(`auto_review.session_minutes`, 30). A tool off its fixed list is refused (`--permission-mode dontAsk`): nobody
is there to answer. In such a session (the hook says so): review only that PR; release **also on a stop before the
claim**: the release is how the watcher learns the pass is over; then say it is done in one line and wait for
questions. The window closes by itself `stay_open_minutes` after the release; a pass over its limit is stopped,
its claim released and its lock dismissed and folded away, and it is tried once more (a second stop there only
notifies; **Review now** on its card starts another). A session opened by hand then arms no Monitor and reviews only on request. Why: "reviews
run in the background" was chosen over a session the person opens and keeps open, which uses usage while it
waits; the old flow stays for a Mac without tmux.

**In a background session: one plain command per Bash call.** It runs in don't-ask mode: a Bash call that is not
on its fixed list is refused, and nobody is there to allow it. A compound command never matches the list: `;`,
`&&`, a pipe into another command, `$(...)`, a `VAR=value` in front, a heredoc. Why: on one pass six steps were
refused this way; the session found another way for five, but its finished lock stayed on the PR in full. A
backslash before a space is refused whatever the list says (seen live: `git blame -L /a\ ==\ b/,+1`): quote that
argument (`-L '/a == b/,+1'`). So each call is one command with its values written in: `<owner/repo>`, `<pr>` and
`<session>` from the prompt, `<repo>` its short name there, `<watch-prs.py>`, `<review-status.py>`, `<review-plan.py>`, `<refs.py>` and
`<prw>` the paths the prompt gives for pr-watch's scripts, written exactly as it spells them (quoted when they
have a space; never a path built from a folder: the list does not match it), and what an earlier call printed
(`<head>`, `<marker-id>`).
**Text arguments go in single quotes** (an answer, a question, a limit, a finding): a `$`, a backtick or `!` from the code
is then plain text. In double quotes Bash reads `${IN_PLAY_ENABLED:false}` as a variable and the call is refused. Why: record
f1788571a255, an answer left its question open on the lock. A single quote inside the text is written as `'\''`, or left out.
Its exit code shows in the result: no `echo $?`. Write files with the Write tool, only in the two folders the
prompt names: the status file is the one it names, and a review, a reply or a note to post is a file you write
there first. Search with `grep` or `rg` in Bash (or the Grep tool where there is one); look for files and folders
with `find` (or the Glob tool, a pattern like `<tickets_dir>/<service>/*/*/WORK.md`), never `ls`: it is not on the
list. `find` only reads (no `-exec`, `-delete` or `-fprint`), and `grep` or `rg` takes no `--pre` or `--filter`: they
run a command, refused. The pass, step by step (§1 to §7 say why):

The start, in one call. First a record of this head: `grep -rn "PR <pr>" <tickets_dir> --include=WORK.md` (or the
Grep tool, pattern `PR <pr>`, path `<tickets_dir>`, glob `**/WORK.md`; not the shell glob of §1). Then `start-pass`: the gates (not open, your own: exit 3), the claim
(exit 3: another session holds it), the second guard (your live lock at this head: exit 3), the lock, the status
file (`2 reading the ticket`) and its loop, started by itself. It prints what the pass needs: `<head>` (the whole `head:` value, for end-pass), `<marker-id>`,
the status file, your login, `tickets_dir`, `reference_repos`, the PR's branch, base and size, its `ticket:` (the
key the branch, title or description names; `none`: there is no ticket to read, step 2 is skipped from the start
and the status file says `3 reading the code`: never write `2`, and review the PR against its description), its reviews (your
stale change requests among them, §7), its threads, and `since:` when this head was reviewed already (the pass is
for what came since, not a duplicate: §1). With `pass: a full review` (Review now: the prompt's start-pass has
`--full`) there is no `since:`: review the whole PR and its ticket as a first review, also at a head reviewed before,
and keep §7 for the earlier threads: a resolved one is never raised again, each old comment kept honest. Why: the
maintainer, "I want a review button everywhere, so that I could manually trigger a full review, for others' and mine
PRs, on the PR card". Exit 3: stop, nothing was posted; any other non-zero exit:
stop and say why. The re-check before every post is a call of its own; post only after it printed `OPEN`. Then the
reference repos and the ticket.
<!-- one plain command per Bash call -->
```bash
<watch-prs.py> start-pass <repo> <pr> <session>
gh pr view <pr> -R <owner/repo> --json state -q .state
<refs.py> sync
~/.claude/skills/jira-ticket/jira-fetch.sh <ticket-key> <ticket-file>
```

Reading and finding (§3, §4): the diff and its `@@` anchors, the repo's history of review comments (page by page),
a job's attempts; then the findings, a JSON file you wrote (`{"event": "COMMENT", "body": "", "comments": [...]}`);
then main and the checks (only to read why one is red; never to wait for one).
<!-- one plain command per Bash call -->
```bash
git diff origin/main...origin/<branch> -- <path>
gh api "repos/<owner/repo>/pulls/comments?per_page=100&sort=created&direction=desc&page=1" --jq '.[] | [.html_url, .body[0:300]]'
gh api repos/<owner/repo>/actions/runs/<run-id>/attempts/<attempt>/jobs --jq '.jobs[] | [.name, .conclusion]'
gh api repos/<owner/repo>/pulls/<pr>/reviews --input <review-file> --jq .id
gh api repos/<owner/repo>/branches/main --jq .commit.sha
gh api "repos/<owner/repo>/actions/runs?head_sha=<head>&event=pull_request" --jq '.workflow_runs[] | [.name, .pull_requests[0].base.sha, .conclusion]'
gh pr checks <pr> -R <owner/repo> --json workflow,name,bucket
gh pr checks <pr> -R <owner/repo> --required --json name,bucket,link
```

A next round: the threads, a reply (its text in a file), a resolve, a delete, a round's review folded away.
<!-- one plain command per Bash call -->
```bash
<watch-prs.py> threads <repo> <pr>
gh api repos/<owner/repo>/pulls/<pr>/comments/<comment-id>/replies -F body=@<reply-file>
<watch-prs.py> resolve <repo> <thread-id>
gh api -X DELETE repos/<owner/repo>/pulls/comments/<comment-id>
<watch-prs.py> hide <repo> <pr> <review-id>
```

The end, in one call, after the findings' review is up: `end-pass` stops the loop, pushes the finished body,
dismisses the lock (kept shown: the record of what the review did), posts the verdict and the triage note (a file you
wrote; it goes up last and your older notes are deleted), marks `<head>` and releases. `<head>` is the one `start-pass` printed; when a push came during the pass and you read it, the
new head you read (the verdict and the mark go to it; a head you did not read gets no verdict). `--verdict approve` when
nothing is outstanding (an empty approval; refused when the head moved or the PR is not open: it says so, and the
rest still happens); `request` when your findings stand (never for asks on the title
alone: §4, refused); `comment` where the
PR's settings keep the approval from the pass (below); `--no-mark` only on an early stop (a gate, an error). A pass
that ran to its end marks, also when it found nothing new since the last pass at the same head (a reply that asks
nothing): end it as usual, with its verdict line and note; the mark moves, so what you read is no longer news.
end-pass refuses `--no-mark` (exit 4, nothing done) with a verdict, a note, or the status at step 6; a PR merged or
closed by then needs none: end-pass sees it. Why: a pass at a head already reviewed took the record for a duplicate
and ended with `--no-mark`; its mark stayed before the reply it read, and the card sat in Your turn with Review now,
waiting on nothing. It prints each step; exit 1 names what failed.
Give the `end-pass` Bash call a timeout of 600000 ms: on a big PR it runs past the 120 s default, goes to the
background and the session reports an error. Why: error records f417547e9bc9 and 0ddef955149a, both "end-pass took
over 120 s", finished fine in the background.

**What a pass may post: its review level.** `start-pass` prints `review level:` and `verdict:` for this PR (rules
in pr-watch's Settings, per repo and author, most specific wins). Keep to them:
- **Full review**, Approve by itself on: as above.
- **Full review**, Approve by itself off (the default): never `--verdict approve`. Nothing outstanding:
  `--verdict comment` posts "Reviewed: nothing outstanding, ready for approval" and the person approves from the
  dashboard; findings stand: `--verdict request`.
- **Comments only**: `start-pass` posts the lock as for a full review, with its progress, and `end-pass` takes it
  off: the PR is not merged while the review runs. Findings go up as COMMENT reviews as always, then the triage
  note; never a REQUEST_CHANGES of your own, never APPROVE; end with `--verdict comment` ("Reviewed: 2 comments,
  nothing blocking from me" or "Reviewed: nothing to add").
- **Not reviewed**: `start-pass` refuses (exit 3) unless it has `--full` (a Review now): then it runs as Comments only.
`end-pass` refuses a verdict the level forbids (exit 4, nothing done): run it again with `--verdict comment`.

**No approval on a branch that must be updated first.** While the PR conflicts with its base (GitHub says so; if you merged
main into the head to check it and it conflicted, pass `--conflicts <file,file>`: it counts while GitHub has no
answer yet, and names the files) or its required "Stale main" check is red, `end-pass` posts no approval and no "ready for approval": the push that updates the branch would dismiss it. End
as usual (`--verdict approve`, or `comment`); end-pass turns your note's "Nothing outstanding." into "Nothing
outstanding in the code. Approval after the branch is updated (conflicts with main in <files> / Stale main red)."
Never a change request for it; the lock comes off as always. The pass after the author's push: `start-pass` prints
`after the update:` with what `git range-diff` found. Patches unchanged: check only the rebase and how the conflict
was resolved, not the whole PR again, then end as usual; changed, or it could not tell: a full review.
Why: the maintainer: "the bot approved changes even with conflicts which is stupid, cause after rebase the approval
will be dismissed".
The same after a rebase the author made on their own, when the last pass found nothing outstanding: `start-pass`
prints `after the rebase:`; patches unchanged: check only the rebase, then end as usual.
Why: a rebase that changes no patch changes nothing the last pass read; a full review of it spends usage on
identical code.
Why: the maintainer, after a pass approved a PR of another team's developer in a shared repo: "I can't approve
their PRs ... pr watch can still review them, so we need to be able to configure what actions are possible per
person, or list of people"; then "I want automatic approval to be togglable, off by default"; and on Comments
only: "it still should lock because it is in the process of review, I don't want it merged until I finish".
<!-- one plain command per Bash call -->
```bash
<watch-prs.py> end-pass <repo> <pr> <session> <head> --verdict approve --note <note-file>
```

The release folds away your older finished locks on the PR (only the latest stays shown) and a stopped pass's
lock; pr-watch lists every refused step in its Errors panel.

- **Automatic review decides what wakes the session.** Every event line ends with `· review: auto` or
  `· review: notify only (<reason>)`: off, repo off, outside its working hours (`outside 08:00–19:00`),
  over `max_lines`, or daily limit (`max_per_day`) reached. Start a review pass **only** for `review: auto`
  lines. A `notify only` line needs nothing — the person already got the notification; mention it only when
  asked what is waiting. When automatic review is off, the SessionStart hook says so: do not arm the Monitor
  at all (no wake-ups, zero usage), and review only on request. Outside the working hours the Monitor stays
  armed, but the waiting list says `for reference only`: start no pass from it, only on request. Switches:
  the dashboard (header, the hours next to the switch, and per repo), Settings, or
  `pr-watch-ctl.sh auto-review-on|off [repo]` / `auto-review-hours <from> <to>|on|off`; config `auto_review`
  {enabled, max_lines, max_per_day} and `working_hours` {on (off: always working), from, to (local time, 24 h;
  the same time twice = all day)},
  per repo `"auto_review": false`. The "auto" decisions are counted per local day in
  `<state_dir>/review-count.json`.
  Why: not everyone has a large usage plan ("some people don't have [a large plan] like me, limited
  usage"), so automatic review must be switchable per person and per repo, with a size and a daily limit.
- Repos: `config.json` → `repos` (repo, short name, optional `host`/`me`/`auto_review`). pr-watch holds no
  PR: the check that a PR's checks ran on the latest main is each repo's own "Stale main" workflow. Why: the
  maintainer, of the Stale-main guard pr-watch had: "it's unrelated to this app". A `blocker` key, its old
  switch, is ignored and dropped on the next Save.
- `"$PRW/bin/watch-prs.py" check [<repo>]` lists PRs that need a pass: new (not
  the reviewer's, not a draft), pushed, answered by someone else, or a thread of ours resolved by someone
  else (main moving on is not news: the repo's Stale main check makes the author update the branch). After
  every pass:
  `"$PRW/bin/watch-prs.py" mark <repo> <pr> <head the pass read>`
  (`<repo>` = short name like `api`, or owner/repo) — the head that was read,
  not the current one (a push mid-pass must still show). `check` and `mark` share a file lock (without
  it a check overwrote a mark made in the same second).
- State dir `<state_dir>`: `review/<repo>.json` (marks), `events.log`, `actions.log`, `.reported.json`,
  `.pr-watchd.last` (start of the last check), `.pr-watchd.lock` (held while a check
  runs), `health.json` (what the last check found: last good check, failures per repo), flags
  `.pr-watchd.no-notify` and `.pr-watchd.off` (Shut down: {since, by}),
  `pr-watchd.out`, `claims/` (one file per claimed pass), `watch-owner.json` ({session, pid, heartbeat}),
  `background/` (the background sessions and the PRs waiting for one) and `checkouts/` (the clones they run in).
- A coding agent in auto mode may refuse to install the LaunchAgent ("Unauthorized Persistence")
  until the user adds permission rules for `launchctl`, `plutil` and the plist (README →
  Troubleshooting); the user's "yes" alone does not clear it. Rejected: a 30-minute cron (wakes the
  session for nothing, up to 30 min late) and a session-only Monitor loop (dies with the session).
- The SessionStart hook is one hook in `~/.claude/settings.json`, never a file in a repo (the maintainer did
  not want a `.claude/` folder anyone could commit). It speaks in a clone of a watched repo (found by its git
  origin) when "Show waiting PRs when you start Claude" is on (`install.sh --session-list`, the setup's Extras).

**Dashboard.** Why: "control the watchers … from desktop", "more modern … easily visually
understand what is happening", "different views for each repo", "see the cooldown of the watcher",
"all the possible configurations to be accessible in the UI".
The desktop app (PR Watch in Applications, or `~/Desktop/<title>.app` on a git checkout) shows it in its window,
and the "your turn" count in the menu bar:

- Top: one health chip: a ring counting down to the next check and "OK · 30 s ago" (green), amber
  "GitHub down since 14:02" / "api: watch failed 3 times", red "Stopped" / "gh not logged in"; in Manual
  (check_interval 0: only Check now checks) the same words with a still hand in place of the ring, "OK · 14 h ago". Old data says "data from 12:04"; the cards go grey only with a line that says why (server gone, a check that could read no repo), never for a check that runs: the cards are what the last check read.
- Controls: Check now (says what the check did), switches Automatic review and Notifications, Power (Shut down /
  Power on), logs; the chip's interval picker sets every 1m to 1h, or manual.
- Tabs: All, then one per repo; badge = your turn; a red "!" when GitHub fails for that repo. `#api`
  links to a tab, `#api/209` to a card (it flashes).
- Cards in bands, one colour per card by whose turn it is, each band newest first (the PR that last moved on top):
  Your turn, Reviewing now (step, 6-part bar, "waiting for", age of the lock; amber after 5 min, red "Lock stuck"
  after 10), Author's turn, Quiet (approved, drafts; folded). Each card: repo tag, one plain sentence with how long
  ago its PR last moved ("james replied · 48 min"), pills for the repo's Stale main check (the author updates the branch; never counted as CI
  red), each failing check (red when GitHub requires it, amber when not; its link is the check's Details),
  conflicts and change requests, each linked.
- Settings (gear icon): every key of config.json, validated before saving (each repo readable with gh,
  and gh logged in as "me"), previous version kept as `config.json.bak` ("Undo last save"); asks before
  dropping unsaved edits; "Re-run setup" opens the wizard.

Files under `$PRW/dashboard/`: `server.py` (127.0.0.1 only, a random token in the URL guards every request,
GitHub data cached 20 s, stops after 15 min idle, pid, URL, port and token in `<state_dir>/.dashboard.json`
so a reopened app keeps the address, `DRY_RUN=1` makes Approve only say what it would post),
`index.html`, `setup.html` (the wizard), `common.css`. The desktop app around them is `app/PRWatch.swift` in the
git repo (`bin/build-app.sh` builds it; the DMG's app holds `$PRW` itself).
The buttons run `$PRW/bin/pr-watch-ctl.sh`, which does the same from a terminal: `status | run | shutdown |
power-on | notify-on | notify-off | notify-test | events | log`.

## 3. Read the ticket, then the whole files

Use the `jira-ticket` skill for the ticket and its parent; start-pass's `ticket:` line names it (`none`: no ticket to
read, step 2 skipped). Sub-task descriptions usually export
empty; scope comes from the parent story's ACs. Never infer an AC from a PR title. If Jira is
unreachable, say so in the record and mark verdicts unknown.

Read whole files at PR head, never just the diff, and diff three-dot — two-dot lies when the branch
is behind `main`:

```bash
git fetch origin "$BRANCH" --quiet
git show "origin/$BRANCH:$PATH_IN_REPO"
git diff "origin/main...origin/$BRANCH" -- "$PATH_IN_REPO"
```

The reference repos (`$CFG reference_repos`: for example an architecture repo with ADRs and
per-domain docs, and a platform library — read the source) are the authorities on contracts and on
what a shared library actually does. Sibling services are the authority on house convention.

**Read the reference repos at their latest main, and only through `refs.py`.** Why: a platform library
checkout was found 3 days behind GitHub, so a review would have taken old code for the truth; and those
folders may hold the person's own work, so the review never pulls, checks out, resets or edits there.
Fetch them once at the start of the pass, right after the lock; every read then goes to
`origin/<default branch>` at the commit that fetch recorded (where to look: the `check-reference` skill):

```bash
REFS="$PRW/bin/refs.py"                       # the folder has a space in the desktop app: quote it
"$REFS" sync                                  # git fetch each one: "<repo>: main at <sha>", or why it failed
"$REFS" ls <repo> [<dir>]                     # a folder's names
"$REFS" grep [-i] <pattern> [<repo>] [-- <path>...]   # <repo>:<path>:<line>:<text>
"$REFS" show <repo> <path>                    # one file
"$REFS" permalink <repo> <path> [<line>|<a>-<b>]   # the link for a comment, at the commit read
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
a cache with `libfile`, never a raw `find` or `grep` there: it is refused. Then, the path as the prompt gives it:

```bash
"$PRW/bin/prw" libfile <jar|folder>                  # its entries (a folder's files), one per line
"$PRW/bin/prw" libfile <jar|folder> META-INF/        # the entries under a folder
"$PRW/bin/prw" libfile <jar|folder> <entry>          # one entry's text
"$PRW/bin/prw" libfile <file>                        # a file's text
"$PRW/bin/prw" libfile --find <name>                  # folders, files and jar entries whose name holds <name>, in every known cache
"$PRW/bin/prw" libfile <cache|folder> --find <name>   # the same under one cache or folder
"$PRW/bin/prw" libfile <cache|folder> --grep <text> [--include <glob>]   # files whose text holds <text>
```

It reads only inside those caches; no `unzip`: it is not on the list.

**Write the questions the change must answer, once you have the ticket and the diff.** One question per acceptance
criterion and per explicit ask of the ticket (its source: "AC 1", "ticket", a requirement's name), then the change's
own (source "the change": what the diff touches that the ticket does not name), then the standing ones (source
"always": CI on this head, earlier comments answered). Each is a plain yes-or-no sentence. They show on the PR in the
lock's fold "What the review checked", where the author reads what is checked on purpose. Why: the maintainer,
2026-10-09: the review should show its questions, not only its actions.

<!-- one plain command per Bash call -->
```bash
<review-plan.py> ask <status-file> <source> '<question>'
```

It prints the question's number. A private review writes none.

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
other ask in the note), the note's first line says so: `**Triage — head \`abc1234\`.** One ask on the title.`
("Two asks on the title."), the ask under it, and the pass ends as with nothing outstanding: `--verdict approve` where
start-pass's `verdict:` line allows it, else `--verdict comment` ("ready for approval"). `end-pass` refuses
`--verdict request` then (exit 4, nothing done). A PR not into `main` keeps its change request: it is never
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
  for A in 1 2; do gh api "repos/$REPO/actions/runs/$RUN_ID/attempts/$A/jobs" \
      --jq ".jobs[] | select(.name==\"$JOB\") | \"attempt $A: \(.conclusion)\""; done
  ```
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
gh pr list --state all --limit 40 --json number --jq '.[].number' \
  | xargs -I{} sh -c "gh api repos/$REPO/pulls/{}/comments --jq '.[].body' 2>/dev/null" \
  | grep -i -C3 '<the name, flag or rule you are about to flag>'
```

A class that existed and was **deleted** is a decision, not an oversight — find the comment that
removed it. Real case: `app.region` vs `app.default_region` was raised across two rounds; PR 1
had settled it weeks earlier and deleted the override on that decision.

What does not survive goes in "Checked and clean" in the record, never on the PR.

**Answer each question as checked, never half-way.** One line with what decided it: yes, or no. A question you
could not settle is answered no with "not settled: <why>", and its why is also a limit, never a yes. After you post
a comment (§5), answer its question again with the comment's `html_url` (the `#discussion_r…` link) as the last
argument: the lock links it. Before the verdict, write the broad search and each thing you did not check:

<!-- one plain command per Bash call -->
```bash
<review-plan.py> answer <status-file> <n> yes '<answer>'
<review-plan.py> answer <status-file> <n> no '<answer>' <comment-link>
<review-plan.py> searched <status-file> <files> <lines> <found> [<earlier-comments>]
<review-plan.py> limit <status-file> '<not-checked>'
```

`searched` takes the changed files and lines you read for anything else, and how many new problems that found.
The last words are optional: one line on the earlier comments (for example "both earlier comments fixed in def5678"), never a number.
Never a finding's text in an answer beyond the one line that says what decided it. The lock shows each next time its
counts move (each call is one row of bookkeeping).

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
6. **The way out, as the last line: start-pass's `comment footer:` line, copied as it is.** PR Watch decides it, not
   you: the line is there only where this pass may approve (Full review, Approve by itself on, a PR into the default
   branch); `comment footer: none` means no last line. Never write it from memory or change its words.
   Why: the author must be able to overrule a comment without a round trip; a resolved thread is their answer. The
   maintainer (2026-10-08): "this message is irrelevant for PRs that are not auto approved", "it should say that it
   won't hold the approve", then "only when the app can approve, then post it".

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
| code in another repo (platform library, sibling service) | a permalink at that repo's commit you read; for a reference repo, `"$REFS" permalink <repo> <path> <line>` |
| the ticket or story | the Jira issue URL, naming the AC ("AC 4") |
| an architecture decision or doc | the ADR / doc file permalink in the architecture repo, with the line (`"$REFS" permalink`) |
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
check with the others (`gh pr checks "$PR"`): red, the triage note says it in one line ("update the branch: main
moved"); it is not a finding, but the approval waits for the update (`end-pass` holds it, §2).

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

**Before reading the diff**, claim the PR and lock it: `start-pass` does the claim file (§2, "One session per
review pass"), the lock, the status file and its loop in one call, and prints the lock's id (`$MARKER_ID`,
`<marker-id>` below). Why one call: each action of a pass is a model turn; about 20 of one pass's 47 were pr-watch's
own steps (the maintainer: "bookkeeping takes a lot of actions, I wonder why"). The steps it does, by hand (a repo
not in the config, §2):

<!-- one plain command per Bash call -->
```bash
<watch-prs.py> start-pass <repo> <pr> <session>
gh api repos/<owner/repo>/pulls/<pr>/reviews -f event=REQUEST_CHANGES -f "body=reviewing: starting." --jq .id
```

**Keep the body a live status with visible progress.** Why: "update the status of
the review instead of just 'reviewing' in requested changes message, about every 1 min", then "choose
the interval dynamically based on the number of workflows and maybe something else", then, on a bare
step line: "this is not enough … some kind of progress to be seen". A bare `reviewing` gives no sign
the pass is alive or how far it got; a step line alone does not move for ten minutes while a workflow
runs.

`$PRW/bin/review-status.py` does it, with or without a workflow. The session writes
`<step number> <what is happening>` into one file; the script builds the body from it:

- **First, where we are:** one line of plain words, `**Reviewing** · step 4 of 6 · <the detail> · 7 min`, a
  skipped step adding `· Ticket skipped: no ticket`, and `⏳ **Waiting for:** …` under it. Never a heading or a
  quote: GitHub greys a quote's text. Why: "add some colors, unclear where we're at".
- **Then the stepper** of the six review steps — Lock, Ticket, Code, Find, Comments, Verdict — one line of inline
  math: a bar per step and its name under it, green done, blue now (amber while it waits for someone), grey to
  come or skipped. Why (2026-10-12): "can we do something beautiful there as well?". Tested on Enterprise 3.17:
  inline SVG and data: images are stripped, `<span style=…>` loses its style, but math `\color` survives.
- **Counts per step** are on the review's card: N is the tool calls the session made in that step ("actions";
  "step" means only the six), read from its own log, so a solo review shows movement too; a refused call and a
  command with no description and no known pattern (nothing to say) are not counted. Why: the maintainer: "what do
  steps mean? is it unknown how many steps are there?"
- **Under it, one closed fold: "What the review checked"** ("is checking" while it runs), from what the session
  wrote with `review-plan.py`: **Checked on purpose** (each question, ✅ or ❌ with the comment's link, ⏳ while
  open), **Searched broadly** (the files and lines read for anything else) and **Not checked** (the limits), then
  "How this review works". The actions (every command, its why and ×) are not on the PR: the card keeps them. Why:
  the maintainer, 2026-10-09: "for the author to understand what is being checked", and the list of actions was
  noise there.
- **Every description is "<what it does> — to <why>"** (the rule is at the top, with the commands). The Why
  column of the card is the why; a step with none (an older pass, a step of only bookkeeping) has no Why column.
- **Counts are only what is known.** `k of n done` and `step 4 of 6` are exact; an action count is how
  many tool calls with a row happened so far. There is no "N / total": an agent's total is not known in advance,
  and an estimate from past runs is a guess (why: "don't guess … I asked if you know precisely").
- **While a workflow runs:** "<step>, in detail", each phase a table — Check · What it does · State.
  A finished phase is folded into `<details>` and lists every agent (why: "I like the spoilers,
  actually you can show all agents now that they're hidden under a spoiler"). The running phase is
  open; if it has finding checks, it shows one row per finder ("Tries to disprove the 4 findings of
  the style check") with every agent in a fold under it, so the open part stays short (why:
  "checking each finding section should be smaller").

`start-pass` writes the status file (`$STATUS`: the path it prints, the same one a background session's prompt
names), `2 reading the ticket` (no ticket named: step 2 skipped, `3 reading the code`), and starts the loop, detached; rewrite the file with the Write tool at every change.
By hand: write it first, then start the loop with `run_in_background` right after the lock and keep its task id. The
last argument is the session dir (`~/.claude/projects/<project>/<session-id>`: its .jsonl log and workflows):

<!-- one plain command per Bash call -->
```bash
<review-status.py> <owner/repo> <pr> <marker-id> <status-file> <session-dir>
```

When it pushes: within 15 s of a milestone (the step line changes, or a check finishes); otherwise on a
heartbeat of 60 s + 10 s per check running + 30 s while a build runs, at most 180 s. More checks
or a build means a longer step, so fewer refreshes are needed to show it moving. Write seconds into
`$STATUS.interval` to override. It stops by itself when the PR is closed or merged (a read GitHub does not
answer is tried again at the next heartbeat). When neither your session's log nor `$STATUS` has moved for
`auto_review.session_minutes` (30 min), it takes the lock off as Stop does and ends the pass: in a long wait of your
own, rewrite `$STATUS`. `DRY_RUN=1` prints the body once, to check it before starting.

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
- `approval_skip_checks` (`$SKIP`) no longer changes anything: the approval waits for no check.
- **The repo's Stale main check red, or a conflict with main**: the review is posted as always; only the approval
  waits for the branch's update (`end-pass` holds it and says so in the triage note, §2).

**A pass ends when its review is done**: the verdict, then the lock off. It never stays open for CI (above).

**Say what the pass is waiting for.** Why: "put somewhere in the reviewing status
what is it waiting for currently, cause Find step 4 is insufficient". The pass waits only for what it runs
itself — its own workflow, an architecture check, a reference repo fetch — never for CI or an author's push. While
it does, write that as the file's **second line**; it shows under the lock's first line as "⏳ Waiting for: …", e.g.
`the architecture check of the 4 changed adapters (workflow wf_…)`. Clear the line when the wait ends.

Rewrite the file at every change. The detail says **progress only**, in plain words — `3 reading the
code, 9 of 19 files`, `4 checking 6 findings`, `5 posting comments`. Never a finding, a verdict or a
recap of the PR: text in a `REQUEST_CHANGES` body reads as an objection, and a finding belongs in an
inline comment on its line.

When launching a workflow — why: "see each agent short description what it does, maybe a
short name":

- Label agents `find:<lens>`, `verify:<lens>:<n>` and `critic`, and give phases plain titles (`Find`,
  `Verify`, `Critic` are shown as "Looking for problems", "Checking each finding", "Looking for gaps").
- Attach the workflow to this review, or its tables never show: `echo <run id wf_…> >> $STATUS.workflows`.
  Only attached runs are shown, so a build running in the same session never leaks onto a PR.
- Write `$STATUS.agents.json` with a short name and one line per finder, in plain words:
  `{"find:ticket": ["ticket", "Compares the PR with the story's acceptance criteria"], …}`.
  Finding checks and the critic are described from their label — **never put a finding's text in the
  table**: it is unverified, and text in a `REQUEST_CHANGES` body reads as an objection.

**When the pass is over, that marker always comes off** — it is scaffolding, never the last word.
Why: "pr review status never reaches the last step, because the last step removes
the lock". So the last status is pushed by hand, the finished status is kept, and only then the lock
comes off. `end-pass` does all of it, and the verdict, the note, `mark` and the release, in one call (§2, "In a
background session"); by hand:

1. Stop the loop — `rm "$STATUS"`, then `TaskStop` its task — so it cannot write over the final body.
2. Push the finished body once: one line, `**Reviewed** <short sha> · <N comments | nothing to fix> · finished
   <time>`, the stepper all green (a skipped step grey), and under it the closed fold "What the review checked".
3. Dismiss with `Lock off: this review no longer holds the merge.` (GitHub needs a message; the time is in the
   body already).
4. **Leave it shown; do not fold or blank it**: dismissed, it blocks nothing, and it is the record of what
   this pass did. Why: "for transparency, for the author to understand what is being checked".
5. After the verdict and `mark`: `<watch-prs.py> release <repo> <pr> <session>`. The release folds away your
   older finished locks on this PR, so only the latest pass's stays shown.

<!-- one plain command per Bash call -->
```bash
rm <status-file>
<review-status.py> --final <owner/repo> <pr> <marker-id> <status-file> <session-dir>
gh api -X PUT repos/<owner/repo>/pulls/<pr>/reviews/<marker-id>/dismissals -f event=DISMISS -f "message=Lock off: this review no longer holds the merge."
<watch-prs.py> mark <repo> <pr> <head>
<watch-prs.py> release <repo> <pr> <session>
```

`--final` reads the step counts from `$STATUS.steps.json`, which the loop keeps, so run it before
deleting that file. That leaves one timeline line — the dismissal — and the finished review, one line with
the rest folded.

What GitHub allows, tested on Enterprise 3.17:

- A submitted review **cannot be deleted** — REST `DELETE` and GraphQL `deletePullRequestReview` both
  refuse anything non-pending.
- An **`APPROVE` body can be empty** at submit time and can be blanked later with `PUT .../reviews/$ID`.
  But an empty body is **one-way**: `PUT` on a review whose body is already empty returns
  `422 Could not edit a review with a missing body`. So an approval submitted empty can never be given
  text later — if CI goes red after the approval and the red is not the PR's fault, that goes in a new
  issue comment, not in the approval. Tested on Enterprise 3.17.
- The review **body can be blanked** with `PUT .../reviews/$ID`, which removes the status line —
  but only *after* the dismissal. A review still in `COMMENTED` or `CHANGES_REQUESTED` must keep either
  a body or at least one inline comment; `PUT` with an empty body on one that has neither returns
  `422 Body required for pull request reviews that are comments or requesting changes`. So once a
  round's inline comments are deleted, its `COMMENTED` review can no longer be blanked — **fold it away
  instead** (`watch-prs.py hide`). Tested on Enterprise 3.17.
- A `COMMENT` review posted with an **empty body** disappears on its own once its last inline comment is
  deleted — nothing is left to minimize, and its `node_id` lookup comes back empty. So post finding
  reviews with `"body": ""`; deleting the thread is then the whole cleanup. Seen once.
- The review **can be minimized** via GraphQL `minimizeComment`; `PullRequestReview` is `Minimizable`.
  `<watch-prs.py> hide <repo> <pr> <review id>` does it, with the REST id.
- **Dismissing the marker also drops an earlier approval of yours.** The dismissed review becomes your
  latest, so `reviewDecision` goes `APPROVED` -> `REVIEW_REQUIRED`; the old approval does not come
  back. Seen twice. `end-pass` knows it: on a PR approved at the same head before the pass, `--verdict
  approve`, `comment` or `none` approves again, before the triage note; `--verdict request` does not (its
  findings stand). Do not approve by hand after end-pass.
- The dismissal **message is required and permanent** — it lands in a `review_dismissed` timeline event
  with no edit or delete API, and a dismissed review cannot be re-dismissed. Write the timestamped line
  the first time; there is no second chance at it.

Then post the real outcome, re-checking `state` first:

- **Nothing outstanding** — every finding of mine fixed or withdrawn, nothing left to ask for → approve
  **with an empty body**. The approval is the whole message. `APPROVE` is the one event whose body may be
  blank, so there is nothing left to write. Never recap what the PR does, what the author fixed, or what
  you checked and found correct — they know what they wrote, and a recap is the same noise as a triage
  note saying nothing is wrong. If one thing is still genuinely outstanding for someone else, that one
  thing is the entire body and nothing else goes near it. A required check red for reasons the PR did not cause (a base
  scan flake) is named there too.
- **Findings** — a `COMMENT` review carrying them, plus the triage note. Comments inform; they do not
  hard-block, which is what the dismissal is for.

<!-- one plain command per Bash call -->
```bash
gh api repos/<owner/repo>/pulls/<pr>/reviews -f event=APPROVE
```

Author and state gates still hold: never a verdict on the reviewer's (`$ME`) own PR, never on one already
merged or closed.

One review with all the inline comments. Build the bodies in Python and let `json.dumps` escape
them — a shell heredoc breaks on backticks:

```bash
python3 - <<'PY'
import json, subprocess
REPO = "<owner/repo>"; PR = 0
payload = {"event": "COMMENT", "body": "One line saying what the review is about.",
           "comments": [{"path": "…/foo.ts", "line": 31, "side": "RIGHT", "body": """..."""}]}
p = subprocess.run(["gh", "api", f"repos/{REPO}/pulls/{PR}/reviews", "--input", "-", "--jq", ".id"],
                   input=json.dumps(payload), text=True, capture_output=True)
print(p.stdout.strip() or p.stderr.strip())
PY
```

**HTTP 422 = a line is not in the diff**, and the whole review is rejected. Anchor on a line inside a
hunk of that file at the current head:

```bash
gh pr diff "$PR" | awk '/^\+\+\+ b\/.*foo.ts/{f=1;next} f&&/^diff --git/{f=0} f&&/^@@/{print}'
```

`@@ -132,18 +147,14 @@` → new lines 147..160 are commentable. A file not in the diff goes in the
body. Re-compute anchors if the head moved since you read it.

## 6. Triage — say what CI cannot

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
  description is never an ask (§4). If a new finding turns up on a PR already approved, withdraw the
  approval first (dismiss it, message `approval withdrawn <UTC>: <one line>`), then post the inline
  comment. An approval plus a note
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
- **Exactly one triage note per PR, and it is the last thing in the timeline.** Any action after it — an
  approval withdrawn, a new review, a dismissal — means repost the note and delete the old one, so the
  latest note always sits at the end. "Remove old triage, only one triage at the end, the latest triage."

**When nothing is open** (the approval): `**Triage — head \`abc1234\`.** Nothing outstanding.` Then, one short line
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
**Triage — one of these is wrong, the rest are cleanup.**
<what to change, then what goes wrong if it is not changed — one sentence>
Follow-up, not worth a round trip: <the rest>
```

If nothing is open, the note is the short "Nothing outstanding" form above. Then stop.

Head the note with the commit it judges — `**Triage — head \`abc1234\`. …**` — so a reader can tell
which push it describes. On any later round, post a fresh note and delete the previous one rather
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
moved. Each thread: its id, `open` or `resolved by <login>`, `outdated`, path:line and its first comment's id,
then each comment (`<author>: <text>`):

<!-- one plain command per Bash call -->
```bash
<watch-prs.py> threads <repo> <pr>
```

**Only comments that still ask for something stay on the PR.** Anything the author cannot act on is
noise that hides the one thing they can: a finding they have already fixed, a comment you withdrew as
wrong, a correction about an earlier comment, a note that something is fine. Delete it — the reasoning
belongs in `WORK.md`, which is where the round-by-round record lives. The exception is a finding the
author fixed: that thread stays, replied to and resolved (below), as the record that it was asked and done.

- **Fixed** → **reply, then resolve. Never delete it.** Why: "don't forget to reply and
  resolve comments". The reply is one line naming the commit: `Fixed in \`abc1234\`: <what changed>.`
  This replaces the earlier "resolve silently, delete later" rule.
  ```bash
  gh api "repos/$REPO/pulls/$PR/comments/$COMMENT_ID/replies" -F body=@<reply file>
  "$PRW/bin/watch-prs.py" resolve <repo> "$THREAD_ID"
  ```
- **No longer applies, or you were wrong** → delete it.
  `gh api -X DELETE "repos/$REPO/pulls/comments/$COMMENT_ID"`
- **The `COMMENT` review those comments hung off** → fold it away once they are gone. Its body is a
  summary of the round, which asks for nothing, and it cannot be blanked (see §5):
  `"$PRW/bin/watch-prs.py" hide <repo> "$PR" "$REVIEW_ID"`.
- **Still true, badly worded** → edit the inline comment in place, never pile on a new one.
  Inline: `gh api -X PATCH "repos/$REPO/pulls/comments/$ID" -F body=@b.md`
  Review body: `gh api -X PUT "repos/$REPO/pulls/$PR/reviews/$REVIEW_ID" -F body=@b.md`
  Triage note: never patched — repost and delete, below.

**Correct it, do not narrate the correction.** Own a mistake in one clause only if the author saw
the old version and may have acted on it ("my round-1 comment asked for exactly this; the ask was
wrong"). A version nobody saw is just fixed.

**Every answered thread gets a decision, every round.** Why: "is resolving answered
comments not a part of pr review skill?" — after a round that left three answered threads alone because
the reviewer had written them by hand. **Threads from the `$ME` account are ours**, whether this
skill posted them or the reviewer typed them; the same `gh` account posts both. Go through each one:

| The author's answer | Action |
|---|---|
| Fixed in the code at the new head | Reply `Fixed in \`<sha>\`: <what changed>.`, then resolve |
| "done", but only part of the ask is in the code | Reply in the thread: what is fixed (one clause, commit link), then only what is left, with its link and a snippet; keep open. Never resolve on the word "done" — read the diff (seen once: three "done" replies, all three half done) |
| "ok" / "will do", but the code has not changed | Leave open, no reply; check again at the next push |
| A question of ours, answered | Resolve; reply only if the answer changes something |
| **The author resolved our thread** without a fix (disagrees, or the comment is wrong) | The finding is withdrawn: it holds nothing, is not reopened, is never posted again in a later round, and is not repeated in the triage note. Record it in `WORK.md` as "withdrawn by the author". Only a new push that makes the same problem worse in a new place is a new finding |
| Declines a nit, with a reason | Resolve (delivery over perfection); no reply needed |
| Declines a real problem, with a reason that holds | Resolve; say in the next triage note that it was withdrawn |
| Declines a real problem, reason does not hold | Reply once with the fact that decides it; keep open |
| Contradicts an earlier decision of the reviewer's | Do not resolve; tell the reviewer in the report — their call |

Before judging an answer, search for the decision behind the line: a thread asking "why do we log
the ticket number?" was answered "got out" — but `ticket=` in that log came from the reviewer's own
comment on an earlier PR. Taking it out reverses that request, so it went to the reviewer, not to a resolve.

**Sweep stale change requests, every pass.** Why: "don't forget to check for stale
requested changes". GitHub keeps **every** `CHANGES_REQUESTED` review of ours until it is dismissed —
not only the latest. Once a round-3 request was dismissed after the fix, but the identical round-2 one
stayed up and kept blocking. List them all, check each reason at the current head, and dismiss each one
that no longer holds, with a message that says why (a "Checks ran against main@…" hold of the old
Stale-main guard: "the Stale-main guard left pr-watch"):

```bash
gh api "repos/$REPO/pulls/$PR/reviews?per_page=100" --jq '.[] | select(.user.login==env.ME and .state=="CHANGES_REQUESTED") | "\(.id) at \(.commit_id[0:7]): \(.body)"'
gh api -X PUT "repos/$REPO/pulls/$PR/reviews/$ID/dismissals" -f event=DISMISS \
  -f message="fixed in <sha>: <what changed>"
```

A dismissal is an action in the timeline, so the triage note is reposted after it (§6).

Threads opened by other reviewers (not this account) are theirs to close — if they are fixed in the
code, say so in the triage note and move on.

**Replace the triage note, never edit it.** Post a new issue comment carrying the current state,
then delete the previous one, so exactly one remains:

```bash
gh api "repos/$REPO/issues/$PR/comments" -F body=@note.md                 # new first
gh api -X DELETE "repos/$REPO/issues/comments/$OLD_ID"                   # then the old
```

`$OLD_ID` is your own comment that starts with the `**Triage — head` heading. A comment that carries
`pr-watch:stale-main` is the old guard's note: leave it, the sweep after an update folds it away.

Post before deleting, so the PR is never left without one. An edited comment keeps its original
position and timestamp, so by round three the newest assessment is dated to round one and sits buried
above days of later activity — the author stops finding it, and a reply of theirs can appear *below*
it as though it answered something newer. Inline comments are the opposite case: edit those in place,
because they are anchored to a line and a second one reads as a separate complaint.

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
- [ ] Author is not the reviewer (`$ME`); PR is OPEN — re-checked right before posting
- [ ] `watch-prs.py start-pass` before reading the diff (claim, lock, status loop; exit 3: skip; other exit: stop
      and say so); `end-pass` at the end of the pass (also when it found nothing new: no `--no-mark`), and on
      every early stop after it (`--no-mark`)
- [ ] The verdict its `review level:` and `verdict:` lines allow: `comment` for Comments only, and instead of
      `approve` while Approve by itself is off; never `request` for asks on the title alone
- [ ] No ask about the description, empty or not; a merge risk it leaves out raised as itself (§4)
- [ ] `REQUEST_CHANGES` "Reviewing · step N of 6" posted before reading the diff; status loop running,
      file rewritten at every step, progress only
- [ ] Ticket read, or its absence stated
- [ ] Reference repos fetched at the start (`refs.py sync`) and read only through `refs.py`; a failed fetch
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
- [ ] One triage note at the end of every pass: what is still open (only what the inline comments do not already
      say), or "Nothing outstanding" with how earlier comments ended; a NEW comment headed by the head commit,
      previous one deleted
- [ ] Nothing on the PR lists what was checked and found correct, or recaps what the PR does — not in a
      comment, not in the triage note, not in the approval body; that lives in `WORK.md`
- [ ] Every `CHANGES_REQUESTED` of ours listed, not just the latest; stale ones dismissed with the reason
- [ ] Every answered thread decided by the table in §7, hand-written threads of the reviewer's account included;
      old threads resolved, deleted, or edited in place — never narrated
- [ ] Every comment left on the PR still asks for something; fixed, withdrawn and informational ones deleted
- [ ] Status loop stopped first; finished body pushed (`--final`); marker dismissed with (`end-pass` does all three)
      `Lock off: this review no longer holds the merge.` and left shown, not folded or blanked; then the verdict
- [ ] A background session: one plain command per Bash call, the values written in, pr-watch's scripts as the
      prompt spells them; files and folders found with the Glob tool, never `ls` or `find`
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
