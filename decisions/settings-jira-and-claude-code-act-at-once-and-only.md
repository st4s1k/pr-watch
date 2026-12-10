---
name: settings-jira-and-claude-code-act-at-once-and-only
date: 2026-10-31
section: how-we-build
state: in force
---

# Settings › Jira and Claude Code act at once, and only on this computer (2026-10-31).

Work email and API token are
not config.json keys. Test asks Jira who the token belongs to and saves nothing. Save keeps the pair where `prw jira
login` keeps it. An empty token keeps the saved one; the email field holds the saved email and an empty one is refused.
The four Claude Code switches are the flags of `prw install` (`--skills`, `--session-list`, `--ticket-workflow`,
`--ticket-board`). On does what the flag does, off undoes it, never a change for Save. The board on turns the skill on,
the skill off turns the board off. A folder of your own is kept and a developer's linked board is never touched.
"How it works" is a fold under the switch that reads the steps when it opens. The steps come from the installed copy,
else the release's. The board's come from its README. The old panel's count of changed lines is one line, "Your copy
differs from the release's". Your instructions and Permission rules sit under Advanced and act at once. What these
change outside config.json is on the guard's local-only list. They are Uninstall, Jira's Test and Save, the switches,
the rules, the instructions and a skill's file shown. The phone sees the page and presses none of it. Why: the item
rust-install, part 6; the old Settings and setup step 4, with the least code that keeps every feature.
Then (2026-11-22): the Claude Code switches are three, `--skills`, `--session-list` and `--ticket-workflow`. The board's
switch and "the board on turns the skill on" go with the board's move out of PR Watch ("One optional extra: ticket-workflow
..."). The ticket-workflow switch stands alone. Why: the maintainer, 2026-11-22: "I don't think we need to ship
ticketboard with PR Watch".

Then (2026-12-10): Claude-only rows in Settings hide when Claude Code is not in use. Those rows are Show waiting PRs, Ticket-workflow skill, Permission rules and Start in my session. Settings help text names no off provider. Why: the maintainer asked to show only controls and data for the source in use everywhere.
