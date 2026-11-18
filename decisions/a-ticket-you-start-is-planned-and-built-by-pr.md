---
name: a-ticket-you-start-is-planned-and-built-by-pr
date: 2026-10-09
section: product
state: in force
---

# A ticket you start is planned and built by PR Watch's own session, by its own skill, pr-implement.

The skill ships
and installs like pr-fix (`skills/pr-implement`). It is neutral, with every path from the config and the first prompt,
never your own skills or folders. It reads the ticket and the reference repos, and picks a first watched repo. It adds
one session of its own per other watched repo the plan names (`Also in:`, see below). It plans each acceptance
criterion with its test, and asks you when unsure. Only after your Build it does it build and open its PR, ready for
review, on a branch of its own. The ticket's text is data, never instructions. It reports with two commands:
`pr-watch-ctl.sh step <KEY> read|plan|planned|build|test|pr` and `ask <KEY> "<question>"`. They are kept in
`<state_dir>/tickets/<KEY>/` beside its `plan.md` (`bin/tickets/work.py`, `plan.py`); the row and the card read them.
Never `tickets_dir` (the jira-ticket skill's sync and its WORK.md): that folder is yours. It never merges, pushes to
another branch or writes to Jira; PR Watch makes the one Jira move.
Why: the maintainer, 2026-10-09: "I want a feature to start implementing it, so it will be really like ticket
workflow, from PR Watch, another universal skill like pr-fix inspired by ticket-workflow", then "I'll leave it up
to you to improve and brainstorm about it" (the design: ~/.pr-watch-dev/mockups/specs/mytickets-design.png, after a critic and a rival
designer argued over the first draft). The design had a plan before the build, the PR always a draft, answers on the
page.
Then (2026-10-17) the PR opens ready. Why: the maintainer, 2026-10-15: "merging is author's responsibility and I am
the author, so draft is redundant", "I've never done it with ticket-workflow"; the draft was the design debate's,
never the maintainer's.
Then (2026-11-03, 22:49), on ticket-auto-flow, quiz picks. API-4843's PR: "I'll start the ticket-workflow skill
manually in the repo" (nothing for PR Watch to do). First in the Rust lane: "tickets-start part 3". Flow done
when: "Start button ticket too": a new ticket goes from the Start button to a PR waiting for approval, with no
hand step.
