---
name: notes-in-my-words
description: "Repo files give the essence of what the maintainer said + date, never a quote, nothing about the person; exact words stay only in 3 private places, private facts in ~/.pr-watch-dev/private/; times from date; plain-English text passes prw writing check"
metadata:
  type: feedback
---

- File in the repo (note, skill, DECISIONS, spec, doc, changelog, commit) = essence of what the maintainer said, my words + date. Never a quote. Nothing about the person (job, money, hours, home): no session needs it. Exact words only outside the repo: queue item's Confirmed line, message carried across a clear, waiting topic's file. Why: repo is public since 2026-12-11; 2026-12-17 the maintainer rejected quotes + personal facts in notes. DECISIONS "No file in the repo quotes the maintainer or describes them as a person".
- A note = the rule, its reason, its date, each idea once. What was said becomes the reason in a few words. A rule that grew from a personal fact is written as the plain rule (2026-12-17).
- Fact a session needs but a stranger shouldn't read (plans + credits, what auto mode refuses) → `~/.pr-watch-dev/private/<name>.md`, not in git, + its line in MEMORY.md (2026-12-17).
- Committed note names no job repo, ticket, PR number, session, person: "a ticket", "a job PR", "a job session"; strings check refuses the commit (2026-11-05). Topic files aren't committed.
- No commit hash of this repo: it goes stale; name the decision's title or the item (2026-12-17).
- Confirmed line = that item's words only; none → their reply to the message that announced it, or leave out (2026-11-03 a sibling's VIP yes copied).
- New plain-English text (DECISIONS, docs, commits) passes `prw writing check` before saving (DECISIONS "One writing-std skill holds every writing standard"): scratch file, fix what it flags; quoted message in a `>` blockquote (skipped by the check). Notes only sessions read (memory, topics, hand-over, away.md) = shorthand, skip it (DECISIONS shorthand entry, Then 2026-12-09).
- Clock time only where it finds something (log line, a bug's order), else the date alone (2026-12-17). It comes from `date '+%H:%M'`, never guessed (2026-11-03, 11-05 nine wrong times). In a topic file run `date` in the command writing the line (topic-time guard refuses a late time, 2026-12-08). A message's time = the one in the topic-check hook's line.
- Every DECISIONS.md addition (mine or an agent brief's) goes through writing-std before commit (2026-11-14); an agent brief adding a decision says so.
