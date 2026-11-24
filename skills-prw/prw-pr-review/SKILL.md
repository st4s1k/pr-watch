---
name: prw-pr-review
description: 'Review one pull request: leave comments the author can act on, claim with a REQUEST_CHANGES, dismiss it at the end, approve when nothing is outstanding. Loaded by your own pr-review, or by PR Watch''s sessions directly.'
allowed-tools: Bash(gh *) Bash(git *) Bash(prw *) Read Write Edit Grep Glob
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

A review session's folder is not a git checkout: `gh pr view` needs `-R <owner/repo>` and `git show` / `git diff` fail
there; read with `prw read code`, `prw read pr <repo> <pr> file <path>` and `prw read pr <repo> <pr> grep <pattern>` (a search at
the PR's head); the prompt names the repo. A search pattern (an extended regex) goes in single quotes:
`prw read code <repo> 'a|b'`. Works in whichever service repo you are standing in. A pass on one PR starts with `start-pass` (§5): it prints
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

Never end a turn to wait for PR Watch: say your result with your `prw` word (`end-pass`, `self-end`) and end the turn.

## Private mode: a review of your own PR, nothing on GitHub
Your own PR gets a private review: nothing of it goes to GitHub, its report goes to the story's session.
Read `references/private.md` before it.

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
  **stop the post**, not just print. Run `gh pr view $PR --json state -q .state` as its own call, and post only when
  it prints `OPEN`.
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

- [ ] One PR, the smallest open one unless a stack says otherwise
- [ ] Author is not the reviewer (`prw config me`); PR is OPEN — re-checked right before posting
- [ ] `prw review start-pass <repo> <pr>` before reading the diff (claim and lock; exit 1: stop and say why);
      `end-pass --head <the head start-pass printed>` at the end of the pass (also when it found nothing new: no
      `--no-mark`), after at least one `prw review ask`/`answer` or `prw review limit` (a reply-only pass: one per
      answered thread); on every early stop after it (`--no-mark`)
- [ ] The verdict its `review level:` and `verdict:` lines allow: `comment` for Comments only, and instead of
      `approve` while Approve by itself is off; never `request` for asks on the title alone
- [ ] A finding on a line the diff did not change gets `"existing": true`, in the findings file and in a comment of the
      `prw review post` file. PR Watch then writes "Already there" in the comment; such a finding never gets `--verdict request`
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
- [ ] Spec check. Each finding quotes the ticket line it fails. A list names what the PR adds that the ticket never asked for.
- [ ] Standards check. `code-style-rules` first, then code smells, each marked "possible". Never mixed with the Spec check.
- [ ] Blast radius on a risky diff. The one fact it is safe because of, what was cleared, the cheapest test before the merge.
- [ ] The merge question answered last, in good conscience, with a sourced reason (`references/find.md`)
- [ ] A comment about behaviour carries the command or test that shows it, or says "not run". On a teammate's test, name the edit of the two-edit test it passes or fails.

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