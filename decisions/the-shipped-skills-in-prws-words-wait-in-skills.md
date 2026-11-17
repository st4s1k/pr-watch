---
name: the-shipped-skills-in-prws-words-wait-in-skills
date: 2026-10-31
section: how-we-build
state: in force
---

# The shipped skills in prw's words wait in `skills-prw/`, and a skill names only words its sessions may run (2026-10-31).

Each skill there has every command as a `prw` word (`prw step`, `prw review start-pass`, `prw read
refs`, `prw jira fetch`, `prw config`), no script and no PR Watch file or folder. The writing-std check is `prw writing
check <file>...`. `skills/` stays for the old app; prw's install takes `skills-prw/` when a release has it, and the
switch drops `skills/`. `prw <word> --help` exits 0 for a word of prw and 2 for any other, so a test can ask. The kind
tables gained what the skills use. `config` and `writing check` go to review, fix, plan, build and chat, and
`writing check` also to conflict and check. A read-only `jira` goes to review, fix and chat. `step` goes to fix. `now`
and `chat` go to plan and build. `open`, `wait` and `unwait` go to build. pr-review follows the pass prw runs.
`start-pass` claims and locks, `heartbeat --step --detail` shows the progress, `post` sends the findings, `end-pass`
gives the verdict and the triage note. A review session resolves a thread and folds a review away. It cannot reply to
or delete a comment, so "What the review checked", the status loop and the plan script are not ported. The generic
rules of the old copies are in. The word "released" means published and registered. A QA query is run once before it
is posted. The skill write-ticket reads the team's ticket rules (TEAM.md, "Creating a ticket (write-ticket)") and
names no production environment its sources do not name. PR Watch adds the AI note to every GitHub comment, so a
session writes none. Why: the item rust-install, part 8 (the maintainer, 2026-10-30: "Every script that ships with the
app becomes a `prw` command"). At the switch the installed skills must name only words prw has and the kind's guard
allows.
