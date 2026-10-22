# The ticket-workflow skill and the ticket board

Two optional extras. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).
Both are off until you switch them on: a skill that takes a Jira ticket from plan to merge in your own Claude session,
and a pane that shows the story's progress.

## Switch them on

Setup › **Extras** (and **Re-run setup**, in ⚙ Settings) has two rows between **Install the review skills** and **Show
waiting PRs**.

![The setup's Extras step, with the two new rows and the board's preview](setup-extras.png)

- **Install the ticket-workflow skill**: Claude takes a Jira ticket from plan to merge in your own session. It is
  installed like the review skills: a copy you may edit, kept on updates. Your team's details (the Jira site and
  projects, your teams, repos and services, people and roles, the dev environment) go in its `TEAM.md`, a file beside
  `SKILL.md` that a release never ships or replaces. Without it the skill says which part is missing and asks. It
  needs Jira (the next row).
- **Install the ticket board**: a Claude Code pane with your stories, their PRs and checks. **Start** runs
  ticket-workflow on one. It is a Claude Code plugin; off removes it. Its switch turns the skill's on too. If you
  run the board from your own copy (`~/.claude/skills/ticketboard` is a link), the switch shows on and says *"Linked
  from your copy"*; PR Watch installs nothing then.

A click on the board's small picture opens it full size. In a terminal: `./install.sh --ticket-workflow`,
`--ticket-board` (it implies the skill) or `--no-ticket-board`; `./install.sh --check` lists both as optional.

If you already have a `~/.claude/skills/ticket-workflow` folder of your own, switching the skill on moves it to
`~/.claude/skill-backups/` and makes the release's text your installed copy. The files the release lacks (your
`TEAM.md`, `DEV-ENVIRONMENT.md`) are copied into it, so it behaves as before. An update never installs the skill by
itself and never takes over a folder of yours.

## How it works

Every skill row of Extras has **How it works ›**: the review skills (with a pick of each skill), ticket-workflow, and
the ticket board.

![How it works: ticket-workflow's steps on the left, the picked step's text on the right](skill-how-it-works.png)

It opens a panel over the page. On the left, the numbered steps, each with its one-line gist, then **Throughout** with
the skill's other sections. On the right, the picked one's text. Click a step, or press ↑ ↓. Under the text:
**Open SKILL.md**, **Open TEAM.md** (ticket-workflow) and *"Edited by you: 2 lines in step 7"* when your installed copy
differs from the release. The panel reads your installed copy, else the release's; the board's comes from its README.
**Esc** or **Close** closes it.

## The board's preview

![The ticket board's pane on made-up data](ticketboard-preview.png)

The board reads the story's `WORK.md`, git, `gh` and Jira, and writes nothing. Open it with `/ticketboard` in a Claude
Code session, or let ticket-workflow open it.
