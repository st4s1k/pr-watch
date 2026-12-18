---
name: prw-pr-review
description: 'Review one pull request: leave comments the author can act on, claim with a REQUEST_CHANGES, dismiss it at the end, approve when nothing is outstanding. Loaded by your own pr-review, or by PR Watch''s sessions directly.'
allowed-tools: Bash(git *) Bash(pr-watch *) Read Write Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

A review session's folder is not a git checkout: `git show` and `git diff` fail there; read with `pr-watch read code`, `pr-watch read pr <repo> <pr> file <path>`, `pr-watch read pr <repo> <pr> grep <pattern>` and `pr-watch read pr <repo> <pr> diff <line>` (all three read the head the pass reviews, even after a push); the prompt names the repo. A search pattern (an extended regex) goes in single quotes:
`pr-watch read code <repo> 'a|b' [<path>]` (also a repo you do not watch: `pr-watch read code <repo>[@<commit>] ...` / `<owner>/<repo>`). Works in whichever service repo you are standing in. PR Watch puts `head:` and `lock:` in your opening prompt. PR Watch's start and end of this step says how a pass starts and ends, with the claim and the lock around it. A manual pass starts with the start word (§5): it prints
the head and the rest the pass needs. Before that (picking a PR, a question), resolve these values once, one
command per Bash call, and write what each prints into the commands below where they say `$REPO`, `$ME` or
`$TICKETS`. The values come from PR Watch's settings (everything is editable in its Settings):

<!-- one plain command per Bash call -->
```bash
pr-watch read repo
pr-watch config me
pr-watch config tickets_dir
```

In that order: `$REPO` (e.g. acme/payments-api), `$ME` (the reviewer's GitHub login) and `$TICKETS` (where ticket
folders and WORK.md live). `pr-watch config <key>` prints any other value (`reference_repos`, ...).
Why one per call: a background session runs in don't-ask mode, and a compound command (`VAR=$(...)`, `;`,
`&&`) is refused there (§2, "How a pass runs").

**Every Bash description is "<what it does> — to <why>"**, the why being what the review wants to know: "read the
REST exception handler at the PR head — to see how errors map to HTTP status", "read the PR's check states —
to know if CI is green on this head". It is shown on the review's card under "What it did", so it is plain, and never
what it found: no verdict or suspicion as fact ("broken", "a bug", "leaks", "missing"); those come only as comments,
after they are verified (a why that reads like one is dropped from the card). `pr-watch` commands need none. In a
background session PR Watch refuses a description without " — to <why>".
Why: the maintainer: "it would be nice to see why the agent is performing these actions, not just that it is doing
them"; then "there's no why here": the rule stood only in §5, deep in this skill, and a session wrote none in 30
descriptions.

**A PR Watch problem you notice is reported, never asked about.** One of its commands fails, says something wrong
or does the wrong thing: report it in one call and go on, with no question to anyone:
`pr-watch report "<what went wrong>" --pr <repo> <number> [--detail <what it printed>]`
It shows in the PR Watch window's Errors tab as an error, "reported by" this session, and prints the record's id.
Why: the maintainer: sessions bring what went wrong, PR Watch owns how it travels; a question asked in a session's
window ("should I tell the pr-watch session?") is one nobody reads.

## Who you work with

In private mode you answer to the story's session, the one PR Watch's start and end of this step names. Your problems go
to it, with `pr-watch report` as above: PR Watch delivers the report to that session and to no other. A
review of someone else's PR has no story's session above it: its reviewer is your user.

Never end a turn to wait for PR Watch: say your result with your end word and end the turn. A session you
started by hand reads this step's start and end with `pr-watch guard words review`.

## Private mode: a review of your own PR, nothing on GitHub
Your own PR gets a private review: nothing of it goes to GitHub, its report goes to the story's session.
Read `references/private.md` before it. PR Watch's start and end of this step says how it starts and ends.

## The review advises; it never has the last word

This review is a helper: it finds problems people might miss, and it can be wrong. The author and the human
reviewers decide. Why: an automated reviewer that blocks on its own findings turns its mistakes into stalled PRs.

- **Findings never block.** They are posted as `COMMENT` reviews, never `REQUEST_CHANGES`. Withholding
  our approval is not a block: other reviewers can still approve and merge.
- **Only one thing of ours may block, and it is mechanical:** the short **"reviewing" lock** while a pass
  runs; it always comes off at the end of the pass. Checks that ran on an old main are the repo's own
  **"Stale main"** check (a workflow in the repo, a commit status on the PR's head), not ours.
- **The author can overrule any finding** by resolving its thread (every comment says so); a resolved
  thread is withdrawn and never raised again.
- Write findings as plain facts with their sources linked, so they are easy to check — and easy to
  reject when they are wrong.
- **A merge order is shown, never held.** A PR that must merge after another ticket is deployed gets one line in
  the triage note and `pr-watch merge-after <repo> <pr> <KEY>` (`references/triage.md`). It is no finding.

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
plainly wrong as you find them, and deepen the same comment by editing it:
`pr-watch review edit <repo> <pr> <comment-id> <file>`. Verification decides whether a finding is *right*, never whether it
gets posted at all.

- No Workflow for a PR review. It is a read plus, at most, one build you start in the background.
- One mutation run, for the single claim whose cost of being wrong is real. Not one per finding.
- One skeptic at most, only for a claim you cannot settle by reading. Never three.
- A run killed by the session limit is not resumed. What survived is what you have.
- Re-check `pr-watch read pr <repo> <pr>` before every post and before every deep run. Make the check
  **stop the post**, not just print. Run `pr-watch read pr <repo> <pr>` as its own call, and post only when
  it prints `state: OPEN`.
  A loop that echoed the state and posted anyway put a triage note on a PR a minute after it
  merged.

## 1. Gates before reading a line of the diff
Check that the PR may be reviewed at all before reading its diff.
Read `references/pass.md` before this step.

## 2. Pick one PR, the smallest, unless a stack says otherwise
Review one PR at a time, and run the pass the way PR Watch starts it.
Read `references/pass.md` before this step.

## 3. Read the ticket, then the whole files
Read the ticket, the whole files at the PR head and the reference repos at their latest main. This is the Spec check.
Read `references/read.md` before this step.

## 4. Find, disprove, then check it is not a decision already taken
Find the problems and try to disprove each one. This is the Standards check, and the blast radius of a risky diff.
Then answer the merge question, which sets the verdict. Read `references/find.md` before this step.

## 5. Write and post
Write short comments with linked sources, post them, then give the verdict and clear the lock.
Read `references/post.md` before this step.

## 6. Triage: say what CI cannot
End every pass with one triage note: what is still open, and who must answer.
Read `references/triage.md` before this step.

## 7. Next round, keep old comments honest
Decide every answered thread, and resolve the comments that ask for nothing.
Read `references/next-round.md` before this step.

## 8. Record it
Write the reasoning to the ticket's `WORK.md`: the two checks, each under its own head.
Read `references/record.md` before this step.

## Checklist

At the Verdict step `pr-watch review heartbeat --step 6` prints `references/checklist.md`. Tick each of its lines before
the end word, and read the file when nothing printed.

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