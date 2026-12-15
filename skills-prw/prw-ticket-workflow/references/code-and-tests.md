## 8. Write the code

*Follow the team's code-style rules, stay inside the subtask, and leave what you touch a bit cleaner.*

Load the team's code-style skill (TEAM.md names it) and follow its rules. Where the repo has no such skill, copy the
style of the code beside the change. The rules broken most often are in that skill, not here, except these:

- **comments are TODOs only**, and a TODO names the ticket that will do the work. If the current
  subtask owns it, there is no TODO — do it.
- a TODO sits exactly where the change must happen, with the arguments it will need

**Scope discipline.** Fix only what this ticket owns. If a defect belongs to another ticket, leave a
TODO naming it and move on. Do not fix it "while you are there".

**Boy-scout rule: leave what you touch a bit cleaner.** In the files your change touches, near it: a stale
comment, an unused import, an unclear local name, a second copy made one helper, a long method split. Behaviour stays
the same, the tests stay green, it goes in the same commit, and the PR's description names it in one line. Not a
defect another ticket owns (that stays a TODO), and nothing past about one method or in files the change does not
touch: that is a ticket of its own. Why: the maintainer adopted the boy-scout rule of coding.

**When the ticket and the architecture disagree, the ticket wins.** Flag the conflict in
`INCONSISTENCIES.md` and keep going. Do not stall.

Before the branch has a PR, mark a new file intent-to-add the moment it is written (`git add -N <path>`), so the
IDE's Local Changes shows it. Once the PR is open, stage a new file normally and never `git add -N`. Why: PR Watch
watches only a branch with a PR. There an intent-to-add file counts as uncommitted for `git status --porcelain
--untracked-files=no`, so Auto-rebase skips the branch and the fixed-locally stash fails.

**When something is blocked on another ticket, hardcode a safe placeholder** so the flow still works,
with a TODO naming the ticket and showing exactly what to put there instead.

## 9. Write the tests

*Every new behaviour gets a test, and the test must fail without the change.*

Load the team's code-style skill and read its test rules. Every new behaviour gets a test.

Follow the `tests` skill: red first, the two-edit test, each type tested alone with its parts mocked. Restore the fix after breaking it.

Two traps in scripted undo checks:
- **Restore with a fresh timestamp** (`touch`, or `os.utime` after the copy-back). A restored file keeps
  the older mtime of its backup, so an incremental compile keeps the *broken* class from the last
  check, and the next check fails for the wrong reason.
- **A "missed" check may be a break that changes nothing** (e.g. removing a `return;` that the next
  line repeats). Read the planted change before adding a test for it.
- **Read which tests failed from the test runner's own list, never by grepping the build log for test names.** Delete
  the reports before each check, then take the failed tests from the runner's failure summary at the end of the log,
  or from the reports. Why: a test whose code path logs an expected exception puts its own name in the log through
  the stack trace, so a log grep lists it as failed under every break while it passes. Nested test classes may be
  missing from the outer class's report; the summary block lists them.
- **The IDE can save a planted break back into the file.** An editor that had the file open while a break was in it
  keeps that version in its buffer, and the user's next format pass writes it to disk. Before break checks, tell the
  user which files they will touch and to leave them alone. After the user's IDE pass, diff the folder against the
  staged copy (`git diff`, ignoring import order) before staging again, and look at every line that is not an import.
  Why: a format pass once saved `while (false)` from a loop check over the fixed code, and only that diff caught it.

### Changes to state, retries or conditions — three checks before calling it done

Applies to any change that decides what happens to a record based on its current state: status
transitions, claims and locks, retries and re-drives, idempotency keys, version counters. Each line of
the table in check 2 gets a test.

1. **Decide from what was written, not from a status that moves.** A status that the flow itself
   rewrites forgets what already happened. A value that only one step writes is lasting proof that the
   step ran. "Did X already happen?" must read that value, not the current status.
2. **Walk every crash point.** Write the table: state before × where it stops (after the claim, after
   the external call, before the final commit) × what the retry finds → what it must do. The rows
   missed in practice are the ones where the retry finds a half-finished earlier attempt.
3. **When a new condition covers an old one, prove the old one can still run, or delete it in the same
   commit.** Unreachable code kept "for now" is not accepted.

Before the PR, run one focused crash-point review pass of the subtask. Walk each step, stop after it, and check what
a retry finds, because crash points and stale statuses are what human review otherwise finds. Use at most one skeptic,
and only for a claim reading cannot settle. Never spin up a swarm of reviewers or skeptics.

## 10. Verify

*Run the smallest sufficient check once, read its output correctly, and fix a red required check even when it is not ours.*

Load the team's verify skill (TEAM.md names it) **before** running anything. It picks the smallest sufficient check
and lists the traps that make a green run a lie — the wrapper exit code, stale reports, the wrong branch, and the
hang rule.

Never report a build as passing without reading the build's own success line out of the log.

**A red required check is ours to fix, even when another PR broke it.** Read why it is red: the failed log and
main's runs of the same job. Our code: fix it in this PR. Someone else's (a test already red on main, a test that
flakes): still fix it, in its own small PR when it does not belong in this one, then rebase on it, and say in the
description which. Never only re-run and wait. A test is flaky only when the same commit went red, then green.
Only a check GitHub requires counts (`ticket-workflow read checks <repo> <n> --required`). Why: the user, on a PR that stayed red three
times while PR Watch said "Flaky, not this PR: re-run the job".
