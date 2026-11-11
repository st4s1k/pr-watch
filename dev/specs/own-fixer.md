# With no dev session, PR Watch's own session fixes and pushes a PR's settled fixes

DECISIONS: "Auto-push needs no dev session: the switch is your yes, and PR Watch's own session pushes when yours is
not there" (2026-10-09, the maintainer: "go with your pick"). It replaces "pr-watch never commits or pushes" for this
case only.

## Why
- 2026-10-08: a PR's dev session ended overnight; the log says "its PRs' cards ask which session is told next, and
  nothing is told meanwhile". A comment that came in then waited for the morning.
- 2026-10-09: the maintainer asked "do we need a dev session when we have those turned on" (Auto-fix, Auto-push,
  Auto-merge).

## Who fixes, in order (a PR with Auto-fix on)
1. **The dev session** open and on the PR (today's pick: ticketsession, devtell): told as today. It fixes and pushes.
2. **PR Watch's own session** when:
   - no dev session is there for the PR (none, or it ended), or
   - the dev session has not answered (no reply, ack or not-mine) 10 minutes after it was told (bin/answerclock.py
     already times it; this is a new step on that clock, before "Stuck").
   Told on the card: "PR Watch's own session fixes this: no session of yours answered in 10 min."

## Its own skill: pr-fix, shipped with PR Watch, never the user's ticket-workflow
The maintainer, 2026-10-09: "PR watch should use it's own version of ticket-workflow when fixing stuff, my current
ticket workflow is hardly coupled with my filestructure and my local skills, a set of rules of where to look, what to
check and so on, like a stripped down version of ticket-workflow".
`skills/pr-fix/SKILL.md`, shipped and installed like pr-review (its sibling: one reviews, one fixes). Neutral: no
names, no paths of this Mac, no company; every place it looks comes from the config (`tickets_dir`, `reference_repos`,
`jira_site`) or the repo itself. It leans on the shipped skills only: jira-ticket, check-reference, writing-std; and on PR Watch's own reads
(`refs.py`, `jarentry.py`, `config.sh`).
What it says, in order:
1. **Scope.** Fix only what the finding or comment asks, on this PR's branch. Another problem seen: say it in the
   reply, never fix it here.
2. **Read first.** The finding or comment and its thread; the PR's diff and description; the ticket (jira-ticket);
   the repo's own rules (its CLAUDE.md, README, linters). Code: the PR's head, not another branch.
3. **The reference docs, every fix.** The repos set in Settings › Jira & references › Reference repos
   (`reference_repos`: e.g. an architecture repo with decision records, per-service docs, event schemas and API
   contracts, and a shared library). As pr-review reads them (its "Read the reference repos at their latest main"):
   `refs.py sync` once at the start, then every read through `refs.py` (ls, grep, show, permalink) at the commit that
   fetch recorded, never the folders' own files (the person's work may be there). Search them for the names the fix
   touches (the class, the event, the endpoint, the table): a decision record or contract that speaks to it wins over
   the reviewer's wording, and the reply says so with its permalink. They are the authority on contracts and on what
   the shared library does; sibling services, on house convention. The version the service pins: its jar
   (`jarentry.py`). A failed fetch: go on, and the reply names the date read. None set: the reply says none were
   read.
4. **Where to look.** The changed files, their tests, the callers of what changed; the same pattern elsewhere in the
   repo (the fix follows it).
5. **Fix.** The smallest change that answers it, in the repo's style. Disagree: answer with evidence (code, test,
   ticket line), never a bare no.
6. **Test.** A test that fails without the fix (break it on purpose once, see it fail); then the repo's tests (its
   command from its CLAUDE.md, README or build file). Green on what is staged.
7. **Answer the review.** One reply per finding or comment, with the staged diff; 3 rounds with no agreement go to the
   user.
8. **Push.** Fold into the PR's one commit, force-push with a lease on the old head. The description stays true (its
   list and its Tests line). A push note in the user's voice: what changed and why, no shas of the push. The replies,
   then the threads (fixpush THREADS).
9. **Never.** Another branch or PR, the user's checkout, a merge, a Jira status, a new PR.
10. **Writing.** Every comment and reply by writing-std.
### Every PR Watch part it works with (the maintainer, 2026-10-09: "make sure to cover all relevant parts that exist in PR Watch, like jira, github description, comments, etc")
The skill names each part, what the session reads, what it may write, and the one command for it
(`pr-watch-ctl.sh …` unless named). Nothing else is written anywhere.

| Part | Reads | Writes | How |
|---|---|---|---|
| Private review findings (f1…) | `<state_dir>/self-review/<repo>/<pr>.json`: its `head` must be the PR's head | a reply per finding, with the staged diff | `reply <repo> <pr> <id> "<text>" --diff -` |
| Teammates' comments (c<id>) | the comment, its thread, its file and line at the head | its word and the reply it drafts; never posted or resolved before the push | `comment <repo> <pr> <c-id> fixed\|"your call"\|"not changed" "<why>" --reply "<text>"` |
| After the push: replies and threads | which comments the push fixed (PR Watch says) | the drafted replies go up; fixed threads resolved; the others kept open with a reply saying why | `post-replies <repo> <pr>`, then `gh` for the threads (fixpush THREADS) |
| Failing checks (check:<name>) | the failed job's log (`gh run view --log-failed`) | a fix like a finding's; a flaky one is PR Watch's (it re-runs it), not the session's | `reply <repo> <pr> check:<name> …` |
| Behind main, Stale main, conflicts | the card's word | nothing: no rebase, no merge of main. Auto-rebase, Rebase now and the conflict pass own them; one appearing mid-fix holds the push | — |
| Title and description | the PR body at the head | kept true after each push: its numbered list, "Unchanged:" lines, the Tests line naming the commit or the CI run. An edit starts PR Watch's short pass on them: answer its findings as any | `prw pr-edit <repo#number> --body-file <file>` |
| Push note | — | one PR comment per push: the problems it fixes, one numbered line each, then what ran; no sha of the push itself | `gh pr comment` |
| The one commit | the PR's commit, the old head | the fixes folded in, force-pushed with a lease on the old head | `git commit --amend`, `git push --force-with-lease=<branch>:<old head>` |
| Jira | the PR's ticket (its key from the branch or title: bin/cards/ticketkey.py) and its story (bin/tickets/ticketroot.py), through jira-ticket into `tickets_dir`; none: says so | nothing: no status, comment or field. A fix that changes what the ticket asks is "your call", not fixed | jira-ticket |
| Reference docs | Settings › Jira & references › Reference repos (step 3) | nothing there | `refs.py` |
| The library version pinned | its jar in the local Maven cache | — | `jarentry.py` |
| Claim and answers | what PR Watch told it | claims the PR so only it is told; ack or a reply within 10 min; unclaims at the end | `claim`, `ack`, `unclaim` |
| The card | — | its words show there: "PR Watch's own session fixes this"; a "your call", a hold, or 3 rounds with no agreement become a call (Needs you) | through the commands above |
| Merge | — | never: Auto-merge's | — |
| A PR Watch problem it hits | — | one warning in the Errors panel | `report "<what>" --pr <repo> <pr>` |
| Config | `tickets_dir`, `reference_repos`, `jira_site`, the repo's entry | — | `config.sh` / `prwatch.py get` |
| Every text it writes | — | by writing-std: plain, short, the point first | writing-std |

Build it with the create-skill skill (runner prompt step 3), then make it like pr-review: neutral, installed and
updated the same way.

Left out of ticket-workflow on purpose: the ticket board, WORK.md, folder layout, subtask order, branching and
stacks, other sessions, sweeps, Jira updates, the dev environment.

## What PR Watch's own session does
- Its own checkout of the PR's branch, beside the review passes (`checkouts/.passes/`), in tmux
  `pr-watch-<repo>-<pr>-fix`. Never the user's checkout.
- Follows pr-fix (above), nothing of the user's own skills.
- Fixes, runs the repo's tests, stages, answers the review as a dev session does (reply with the staged diff); the
  review reads its work as today (localreview read on its checkout).
- Once settled: folds the fixes into the PR's one commit, force-pushes with a lease on the old head, posts the push
  note and the replies (in the user's name, as the replies go today), per the same rules.
- Its command list is fixed at start, like a review pass's: the repo's build and test commands, git add, commit
  --amend, push --force-with-lease to that branch only. Nothing else pushes.
- Ends when the push is seen and the replies are posted, or after 3 rounds with no agreement (then it goes to the
  user, as today).

## Holds (a call on the card, says why)
- The user's checkout has commits on that branch that are not pushed, or changes the review did not read:
  "Not fixed by PR Watch: your copy has unpushed work on this branch (src/...)". Cleared → it starts.
- A dev session claims the PR while PR Watch's own session works: the dev session is told it is taken, and waits
  for the push (one writer on a branch).

## After its push
- The dev session, if one opens later on that branch, is told: "PR Watch pushed <sha> on <branch>: pull before you
  work" (its checkout is behind a force-push).

## Not changed
- Merge stays Auto-merge's.
- Auto-push off: nothing is pushed by anyone; fixes stay staged (in PR Watch's checkout when its own session made
  them, and the card says where).

## Tests
- no dev session + Auto-fix on + a new comment → own session started, card line says so.
- dev session told, no answer in 10 min (fake clock) → own session started; dev session's late answer is told it is
  taken.
- user checkout with an unpushed commit on the branch → held, a call, no push.
- push seen → replies posted, session ends.
