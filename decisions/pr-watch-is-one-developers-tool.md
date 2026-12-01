---
name: pr-watch-is-one-developers-tool
date: 2026-10-03
section: product
state: in force
---

# PR Watch is one developer's tool.

It helps a developer review many PRs, their own included, and shows the
developer's own Jira tickets (My tickets). It starts the ones they press Start on. No team-lead view for now (load per
person, other reviewers' queues). Its purpose may be discussed again later. Why: the maintainer (2026-10-03): "no team
lead view, it's a tool to help a dev review multiple PRs including his own". Then (2026-10-09): "wanna new view of
jira tasks assigned to me, with details from jira like sprint and stuff, not much, enough to fit in a line", and "I
want a feature to start implementing it". Then (2026-10-30), it has two jobs, in this order. Take the review load of
teammates' PRs off you (the main reason for the app). Deliver your own tickets from Jira to merged. One Mac, and the
AI subscriptions and API keys you already have, paced by the daily gate. Never many machines or extra subscriptions
(more than one provider comes after the switch, "PR Watch runs on Windows, Linux and macOS"; it was one Claude
subscription). The chats stay. You talk to the app, a ticket or a PR where you are, with no context switch. T3 Code (a
general window for many agents, machines and subscriptions) is never a dependency of PR Watch. At most it is the
maintainer's own window on the claude CLI. Why: the maintainer, 2026-10-30: "I actually want to make a clear interface
with a limited set of responsibilities, for me personally, I don't have a dozen of machines and tens of thousands of
dollars to run multiple subscriptions, this is why auto (daily) exists, and my app does just one thing, delivers
tasks, from jira to merged"; of a proposal to cut the chats: "why are you so eager to get rid of chats? user is
talking to the app or a ticket or a pr directly, instead of context switching"; of reviewing teammates' PRs: "that was
the main reason for the app, to speed up review process and take the load off me for reviewing their PRs"; "I don't
want to integrate t3code into my repo as a dependency", "I was considering it as a wrapper for claude CLI".
Then (2026-12-01) a one-week trial runs the same `prw` on one Linux server as a review bot. It has its own GitHub and
Jira accounts and is kept by one person. It reviews one repo, posts comments only and never approves. It signs in to
Claude with a Team plan seat, and an API key is the fallback. Your Mac turns Automatic review off for that repo, so each
PR has one reviewer. The trial counts passes, cost, stalls and fixes by hand before anything is split or moved off the
Mac. Why: the maintainer asked whether reviewing others' PRs could run alone on a server. The dig found it needs no
code split, only server care (start at boot, an alert when it breaks, a Claude login there). The maintainer agreed to
the trial and comments only. On who pays, they said one bot account kept by one person is not a shared account. Pro
and Max fall under the Consumer Terms, whose limits assume use by one person. The company's code should go under the
Commercial Terms, so they picked a Team seat. Topic: reviewer-split.
