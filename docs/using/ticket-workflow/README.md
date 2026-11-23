# The ticket-workflow skill

One optional extra. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).
It is off until you switch it on. It is a skill that takes a Jira ticket from plan to merge in your own Claude session.

## Switch it on

Settings › **Claude Code** has the row **Ticket-workflow skill**. Setup has no Extras step.

- **Ticket-workflow skill** has Claude take a Jira ticket from plan to merge in your own session. It installs
  PR Watch's `prw-ticket-workflow`, like the review skills. It is a copy you may edit, and updates keep it.
  Your team's details go in your own `ticket-workflow` skill, a folder `~/.claude/skills/ticket-workflow` with a
  `TEAM.md`. They are the Jira site and projects, your teams, repos and services, people and roles, and the dev
  environment. The switch writes a small skill for you when you have none, and it loads `prw-ticket-workflow`.
  Without a `TEAM.md` the skill says which part is missing and asks. It needs Jira.

In a terminal, run `prw install --ticket-workflow`. `prw install --check` lists it as optional.

PR Watch never reads, moves or removes your own `~/.claude/skills/ticket-workflow` folder. The switch on installs
`prw-ticket-workflow` and off removes only that link. An update never installs the skill by itself.

## How it works

Every skill row of Settings › Claude Code has **How it works ›**: the review skills (with a pick of each skill) and
ticket-workflow.

![How it works: ticket-workflow's steps as rows under the switch](skill-how-it-works.png)

It opens a fold under the switch. The steps are rows, each with its gist, then **Throughout** holds the skill's other
sections. **Open SKILL.md** opens the file, and it says *"Your copy differs from the release's"* when your installed
copy differs. The fold reads your installed copy, else the release's.
