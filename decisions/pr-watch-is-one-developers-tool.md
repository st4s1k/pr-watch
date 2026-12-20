---
name: pr-watch-is-one-developers-tool
date: 2026-10-03
section: product
state: in force
---

# PR Watch is one developer's tool.

It helps a developer review many PRs, their own included, and shows the
developer's own Jira tickets (My tickets). It starts the ones they press Start on. No team-lead view for now (load per
person, other reviewers' queues). Its purpose may be discussed again later. Why: on 2026-10-03, the maintainer ruled out a team-lead view and scoped the tool to helping a developer review multiple PRs including their own. Then (2026-10-09), they asked for a single-line view of Jira tasks assigned to them with sprint details and a way to start implementing them. Then (2026-10-30), it has two jobs, in this order. Take the review load of
teammates' PRs off you (the main reason for the app). Deliver your own tickets from Jira to merged. One Mac, and the
AI subscriptions and API keys you already have, paced by the daily gate. Never many machines or extra subscriptions
(more than one provider comes after the switch, "PR Watch runs on Windows, Linux and macOS"; it was one Claude
subscription). The chats stay. You talk to the app, a ticket or a PR where you are, with no context switch. T3 Code (a
general window for many agents, machines and subscriptions) is never a dependency of PR Watch. At most it is the
maintainer's own window on the claude CLI. Why: on 2026-10-30, the maintainer wanted a focused interface on one machine without costly extra subscriptions. Using the daily gate, the app delivers tasks from Jira to merged. They kept chats so users talk directly to the app, a ticket, or a PR without switching context. They noted taking review load off teammates' PRs was the app's main purpose. They ruled out integrating t3code as a repo dependency, considering it only as a claude CLI wrapper.
Then (2026-12-01) no server reviewer and no trial. The dig found reviewing others' PRs could run alone on a server as a bot, with no code split, only server care. The maintainer said PR Watch is a proof of concept with no money or people for a server, a bot account or a paid seat. It stays on one Mac. Keeping the three parts apart in the code goes on in topic split-three-clis. Topic: reviewer-split.
