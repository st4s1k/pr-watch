---
name: planning-and-building-sessions-find-a-place-with-a
date: 2026-10-24
section: how-we-build
state: in force
---

# Planning and building sessions find a place with a cheap search agent; only a place (2026-10-24).

To find where
something is in the repo, beyond a named file or a plain string, a session spawns a search agent. It asks for
file:line places; it opens the places that matter itself; "found nothing" proves nothing. A plain name or string is a
grep, no agent. Every caller or user of a name is a grep or find-usages, never the agent (it cannot prove it found
all). How things relate across repos or services is the session's own work on its own model. The agent never edits,
judges, reviews or builds. The dev runners' plans, builds and tools builds use the Agent tool with model "haiku" and
subagent_type Explore. Claude Code's built-in Explore agent runs on the session's own model, not Haiku (checked
2026-10-24). PR Watch's ticket sessions get no search agent, because naming Haiku in a shipped skill would make the
maintainer's choice everyone's default. A setting for it is not worth 0.1-0.25 % of a week. The bug-runner build trial
on Haiku is dropped. Why: the maintainer, "Plan: Opus + Haiku (Search) / Execution: Sonnet", "Yes, builds too", "Drop
it", "Find a place only", "Drop it" (ticket planning), "I have a feeling that there are different kinds of search. For
example searching through multiple repos to determine the relationships between services and their features". Numbers:
search and reading is 17 % of the runner's cost, 26 % of it led nowhere; a saving of about 1-3 % of a week. Measured
2026-10-24 on the week of 2026-10-19 (Haiku sorting error records into bug or noise agreed 68 %). Haiku telling a
flaky test from a real failure by its log agreed 54 %. So no judging jobs go to Haiku. The bug-runner Haiku build
trial (agreed 2026-10-15, never started) is dropped: "Drop it".
