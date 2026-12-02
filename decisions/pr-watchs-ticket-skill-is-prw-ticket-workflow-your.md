---
name: pr-watchs-ticket-skill-is-prw-ticket-workflow-your
date: 2026-11-04
section: how-we-build
state: in force
---

# PR Watch's ticket skill is `prw-ticket-workflow`; your `ticket-workflow` is your own small skill (2026-11-04).

The maintainer's ask, 2026-11-04: "api-ticket-workflow becomes ticket-workflow, and ticket-workflow becomes
prw-ticket-workflow, separation of concerns and customization", then "yes, option 3" (01:47). The shipped skill is
replaced on each release. The user's `ticket-workflow` is a real folder with `TEAM.md` and the team's rules. It keeps
the triggers ("start <KEY>", "what's next"), loads `prw-ticket-workflow` first, and its rules win where they differ.
The shipped skill reads `TEAM.md` from the folder of the skill that sent it. Release never touches the user's
skill, like `TEAM.md` today. The ticket board and the other skills keep naming `ticket-workflow`, which is the
user's. Option 1, a rules part in `TEAM.md`, was weighed and not taken.
Step one is done by hand on the maintainer's Mac, with the TEAM.md edit and `THIN-SKILL.example.md` in
`skills-prw/ticket-workflow/`. The repo folder keeps its name until step two, because the installers (`bin/skillsync.py`,
`skills.rs`) find the skill by that name. Step two is the queue item prw-skill-rename in `later/rust`. It is one rename
in the installer, the session lists and the tests, and it waits for the port (2026-11-03 22:30). Until then the
hand-made `prw-ticket-workflow` on the maintainer's Mac gets no release updates.
Then (2026-11-05): Settings › Claude Code's "Ticket-workflow skill" row showed off and "Not installed." while
`prw-ticket-workflow` was installed, because it still asked for `ticket-workflow`. The maintainer: "this is weird".
For this one skill step two is done now. The release ships `skills-prw/prw-ticket-workflow`. The row and its switch
read and install that name. The switch never reads, moves or removes the user's `ticket-workflow`. It used to move
a real folder of that name aside and carry its files over. "Open TEAM.md" is gone from the panel, because the team
rules sit in the user's own skill. The other eleven skills still wait for step two.
Then (2026-12-02): in PR Watch's own sessions your `ticket-workflow` no longer loads `prw-ticket-workflow` first. PR
Watch composes its step and your pieces itself ("Your instructions", the same day). Why: the maintainer, 2026-12-02:
"composition over inheritance".
