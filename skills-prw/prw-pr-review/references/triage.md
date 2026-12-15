# Step 6: triage, say what CI cannot

Read before step 6 of SKILL.md.

## 6. Triage: say what CI cannot

**Every pass ends with one triage note**, last in the timeline: what is still open, or "Nothing outstanding" and why. Its
main job is what CI cannot catch: a green build on a wrong PR.

**Order is fixed: inline comments first, verdict, then the triage note last.**
- Every ask about code is an inline comment on its line with its fix snippet. Put no code in the triage note; point to
  the inline comment by file and line.
- **Never approve while any ask is open**, in our unresolved threads or in the note. Resolved threads are closed. Title
  asks hold nothing (§4: open with "One ask on the title." and end as clean). Descriptions are never asks (§4). On a new
  finding on an already-approved PR, post the comment and end with `--verdict request`, never with an approval.
- A no to the merge question (§4) is an open ask. It leads the note, with what must happen first and who does it.
- **A merge order is no ask.** When the PR must merge after another ticket deploys or another PR merges, add one line
  ("Merge after ABC-12." or "Merge after repo#321.") and run `pr-watch merge-after <repo> <pr> <KEY|repo#N>` once. It
  holds neither approval nor Merge.
- **Squashing is never an ask.** Authors squash on merge; put messy commit notes in `WORK.md` only.
- An ask that has no line to anchor on (re-push for CI, registry fix, un-anchored merge risk) goes in the note in words
  and holds approval (title asks excepted).
- **Exactly one triage note per PR, and it is the last thing in the timeline.** `end-pass --note` posts the new note and
  deletes the previous one.

**When nothing is open**: `end-pass` writes the head line (`**Triage: head \`abc1234\`.** Nothing outstanding.`); never
write that line yourself. Under it, list one short line per item a reader could think is open: each earlier comment of
ours and how it ended (`fixed in def5678`, resolved by author, withdrawn), any infra-red check (test name + "re-run the
job"), a released hold, or a post-deploy check from the merge question. Nothing else.

**A build red for the PR's own code**: one line naming the check and what breaks it; do not paste the log.

**Never open it by describing the PR.** Start at the problem (or first earlier thread when clean). Never write "nothing
blocks the merge", "the build is green", or what was checked and found correct (that stays in `WORK.md`).

Sort by cost of being wrong, not ease of fixing: business rule (money, tenancy, access), architecture/contract violation
(with doc and line), operational risk (silent drops, broken alerts), then unsupported claims (vacuous test). Everything
else is a follow-up.

```
One of these is wrong, the rest are cleanup.
<what to change, then what goes wrong if it is not changed — one sentence>
Follow-up, not worth a round trip: <the rest>
```

Every item leads with the action ("Sync the app before the rename, or a failed call leaves the two names different").

### Two heads

List open items under **Spec** and **Standards** (omit an empty head). Another reviewer's open question goes under
**Other reviewers**, by its link from `pr-watch review threads` (holds no approval, suppresses "Nothing outstanding.",
omit once resolved).
