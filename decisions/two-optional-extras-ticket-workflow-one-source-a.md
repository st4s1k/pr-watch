---
name: two-optional-extras-ticket-workflow-one-source-a
date: 2026-10-22
section: how-we-build
state: in force
---

# Two optional extras: ticket-workflow (one source, a local TEAM.md updates never touch) and the ticket board (code in plugins/ticketboard, a Claude Code plugin; PR Watch never depends on it) (2026-10-22).

Setup › Extras has two
switches, off by default, between the review skills and "Show waiting PRs". The skill is `skills/ticket-workflow`, the
installed one taken in at build time and made neutral, with no company or person name, host, key or repo. The team's
part is `TEAM.md` beside it in the user's installed copy. That part is the Jira site and projects, teams, repos and
services, people and roles, and the dev environment. It is shipped only as `TEAM.example.md`. The skill reads it and
says which part is missing. It is `skillsync.OPTIONAL`. An install makes it only when asked. The switch is the
consent. So a folder of your own is moved aside without `--force-skills`, and its other files, TEAM.md first, are
carried into the copy. An update never installs or adopts it, and syncs it like the others once it is there. The
board is installed with `claude plugin marketplace add <this copy>` and `claude plugin install ticketboard@pr-watch
--scope user` (`bin/skills/ticketboard.py`, the marketplace `.claude-plugin/marketplace.json`). Off uninstalls it. A
`~/.claude/skills/ticketboard` link is a developer's live copy, shown on as "Linked from your copy", never touched.
The board's switch turns the skill's on. Every skill row has "How it works ›". It is a panel over the page
(`ui/skillhow/`) with the numbered steps and their gists, then the other sections as "Throughout". It is read by
`bin/skills/skillsteps.py` from the installed copy, else the release's (the board's from its README). So each numbered
`## N.` section of a shipped skill opens with a one-line gist (`tests/test_extras.py`). The board's row shows its
pane on made-up data (`tools/preview.mjs`, taken by
`docs/development/make-screenshots.sh`). Why: the maintainer, 2026-10-13: "add ticket-workflow and ticket-board,
sanitized, as optional skills plugins to enable/install in PR Watch"; "I hope there is also a way to display in
detail what it does, the algorithm of the skill"; "and a preview of the ticketboard somewhere there as well, and in
docs".
Then (2026-10-30): the switches are in Settings › Claude Code, not in the setup, which has no Extras step any more
("The first run is one screen, two when something blocks, and Settings holds the rest"). Was: "Setup › Extras has two
switches, off by default, between the review skills and "Show waiting PRs"."
Then (2026-11-11): the Ticket-workflow switch writes the small `ticket-workflow` at `~/.claude/skills/ticket-workflow`
when you have none, from `THIN-SKILL.example.md`; a folder of yours there is never touched.
