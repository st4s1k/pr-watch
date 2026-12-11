# Step 6: triage, say what CI cannot

Read before step 6 of SKILL.md.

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
- A no to the merge question (§4, "The merge question") is an open ask. It leads the note, with what must happen first
  and who does it.
- **A merge order is no ask.** When the PR must merge only after another ticket is deployed or another PR of the same ticket merges, the note gets one line,
  "Merge after ABC-12." (or "Merge after repo#321."), and you run `pr-watch merge-after <repo> <pr> <KEY|repo#N>` once (a Jira key or a PR key such as `repo#321`). The card shows it until that ticket
  is deployed or that PR merges; it holds neither the approval nor Merge. The merge question decides the verdict: a merge before the
  deploy that fails loud, or that a revert undoes, does not stop the approval. Why: on 2026-11-19 a clean PR ended
  with a comment for its merge order alone, and nothing on its card said why.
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
The check to run after the deploy, when the merge question named one, is such a line.
**A build red for the PR's own code**: one line naming the check and what in the PR breaks it; do not repeat the
log.

**Never open it by describing the PR.** Not what it now does, not what is fixed, not what is correct.
A note that starts "the guard is in and both beans are excluded" has told the author nothing they can
act on before they reach the sentence that matters. Start at the problem; when nothing is open, at the first earlier thread, since `end-pass` writes
"Nothing outstanding.". Never write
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
no thread of ours is open and the note lists nothing open) and puts your file under it; never write that line yourself. On any later round, post a fresh note and delete the previous one rather
than editing; §7 says why.

The note carries problems and fixes only. No list of what was checked and found correct, no "the build
is green", no recap of the PR — the author reads it to find out what to do next, and a list of things
already right buries the two lines that need action. The disprove pass still happens; what does not
survive it goes in `WORK.md`, not on the PR.

Every item leads with the action: "Sync the app before the rename, or a failed call leaves the two names
different" — never "A failed call leaves the two names different". An item that only restates how the PR
behaves, with its fix sitting in an inline thread, is a recap wearing a number. Give it the action or
drop it and let the thread carry it.

### Two heads

The note lists what is open under the same two heads as the record, **Spec** and **Standards**.
A check with nothing open has no head.
Another reviewer's open question goes under **Other reviewers**, by its link from `pr-watch review threads`. It is theirs and holds no approval, but the note's first line then has no "Nothing outstanding.". A line whose linked threads are all resolved is left out.
