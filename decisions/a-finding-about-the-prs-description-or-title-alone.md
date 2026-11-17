---
name: a-finding-about-the-prs-description-or-title-alone
date: 2026-10-13
section: product
state: in force
---

# A finding about the PR's description or title alone never holds the approval.

On others' PRs the description
is not reviewed at all. There is no ask about it, empty or not, in a thread, the triage note or the record (also on a
recheck). What it should have warned about is raised as itself when it is a real merge risk. That is a thread on the
line that makes it, or an ask in the note ("MailCount is renamed to MaxMailsPerRun: an existing MailCount override
stops working on deploy"). It follows the usual rule (logic, flow, data, deploy risk; not form). An ask on the title
is said in the triage note (its first line "One ask on the title.") and the review record, never as a thread. With
nothing else open the pass ends as with nothing outstanding. That is an approval with Approve by itself on, else
"ready for approval". end-pass refuses `--verdict request` (exit 4, nothing done) when the note's first line says so
(also an older note's "on the description"). It also needs that no thread of the reviewer's is open and that the PR is
into the repo's default branch. A stacked PR is never approved, so its change request stays. start-pass's verdict line
says it. Your own PRs: unchanged (their private review reads the description against the code).
Why: a pass found the code right and held a PR with a change request because its description did not name the new
migration. The maintainer: "the reviewer session didn't approve cause of the PR description, it's not that
critical should be a blocker". Then, 2026-10-13, on a triage note that asked to fill an empty description: "since
when it's so important that a PR has a description, that we are reviewing?", and "yes" to dropping it.
