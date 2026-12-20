---
name: outside-skills-we-take-nine-changes-not-the-sets
date: 2026-11-01
section: how-we-build
state: in force
---

# Outside skills: we take nine changes, not the sets (2026-11-01, 2026-11-03).

97 skills from pstack (MIT) and mattpocock/skills
(MIT) were checked against our 23 skills, this file and the maintainer's notes
(https://claude.ai/artifact/9B9LPgV5VSChCahQM8eWyg). We take seven changes. (1) Two shared skills, tests and diagnose.
(2) pr-review's two checks (spec, standards) and blast radius. (3) writing-std married with unslop. (4) One question
round with recommended answers. (5) Lessons become checks, in /settle and in one pass over the memory notes. (6) Short
skill descriptions, with the session-only skills loading only in PR Watch's sessions. (7) The clean-up (simple-message
goes, pr-implement and pr-fix share their rules). Skipped: second-model panels (every session runs on Claude),
Cursor-only skills, TypeScript-only skills, heavy fan-out, and Pocock's plain-chat questions (we keep the quiz tool).
Each change is a queued item.
Why: on 2026-11-01, the maintainer picked changes 1 to 4 and merged unslop into writing-std for density. They then picked 6 (one question round), 7 (lessons become checks), 8 (clean-up), and option A (Accept button).
Then (2026-11-03): two more from the page's tables, which the quiz never showed. (8) pr-implement's plan opens with
the goal in one line. And ticket-workflow changes what another service reads in three steps, which are add the new,
move the users, remove the old (item skills-goal-line-three-steps). (9) Four rules for building PR Watch. They are
remove before you add, every step safe to run twice and split shared state before locking it (BUILDING.md "How to build").
The fourth is the bar for a new entry here (top of this file). Was: seven changes.
Why: on 2026-11-03, the maintainer approved keeping change 3, queuing 8 into the shipped skills, and keeping 9 for PR Watch's own building.
Then (2026-11-11): pick 2 is built. The skill pr-review is a short core and eight step files. It has a Spec check, a
Standards check and a blast radius (item prw-skill-rename, folded with pr-review-two-checks).
