# The ticket-workflow skill and the ticket board

Two optional extras. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).
Both are off until you switch them on: a skill that takes a Jira ticket from plan to merge in your own Claude session,
and a pane that shows the story's progress.

## Switch them on

⚙ Settings › **Claude Code** has two rows: **Ticket-workflow skill** and **Ticket board**. Setup has no Extras step.

![Settings, Claude Code, with the two rows and the board's preview](setup-extras.png)

- **Ticket-workflow skill**: Claude takes a Jira ticket from plan to merge in your own session. It installs
  PR Watch's `prw-ticket-workflow`, like the review skills: a copy you may edit, kept on updates. Your team's details
  (the Jira site and projects, your teams, repos and services, people and roles, the dev environment) go in your own
  `ticket-workflow` skill, a folder `~/.claude/skills/ticket-workflow` with a `TEAM.md`. The switch writes a small one
  for you when you have none; it loads `prw-ticket-workflow`. Without a `TEAM.md` the skill says
  which part is missing and asks. It needs Jira (the next row).
- **Ticket board**: a Claude Code pane with your stories, their PRs and checks. **Start** runs
  ticket-workflow on one. It is a Claude Code plugin; off removes it. Its switch turns the skill's on too. If you
  run the board from your own copy (`~/.claude/skills/ticketboard` is a link), the switch shows on and says *"Linked
  from your copy"*; PR Watch installs nothing then.

A click on the board's small picture opens it full size. In a terminal: `prw install --ticket-workflow`,
`--ticket-board` (it implies the skill) or `--no-ticket-board`; `prw install --check` lists both as optional.

PR Watch never reads, moves or removes your own `~/.claude/skills/ticket-workflow` folder. The switch on installs
`prw-ticket-workflow` and off removes only that link. An update never installs the skill by itself.

## How it works

Every skill row of Settings › Claude Code has **How it works ›**: the review skills (with a pick of each skill), ticket-workflow, and
the ticket board.

![How it works: ticket-workflow's steps as rows under the switch](skill-how-it-works.png)

It opens a fold under the switch: the steps as rows, each with its gist, then **Throughout** with the skill's other
sections. **Open SKILL.md** opens the file, and it says *"Your copy differs from the release's"* when your installed
copy differs. The fold reads your installed copy, else the release's; the board's comes from its README.

## The board's preview

![The ticket board's pane on made-up data](ticketboard-preview.png)

The board reads the story's `WORK.md`, git, `gh` and Jira, and writes nothing. Open it with `/ticketboard` in a Claude
Code session, or let ticket-workflow open it.
