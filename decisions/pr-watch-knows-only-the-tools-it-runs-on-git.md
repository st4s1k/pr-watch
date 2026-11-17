---
name: pr-watch-knows-only-the-tools-it-runs-on-git
date: 2026-10-19
section: product
state: in force
---

# PR Watch knows only the tools it runs on: Git, GitHub, Jira, Claude Code, tmux and macOS.

Nothing in the app, its
skills or its docs assumes a repo's language, build tool, framework or test setup. Where it must touch one, it goes
through a table with a row per tool (bin/guard/buildcommands.py is the model). The examples come in more than one
language or none. The team presets are data, not code, and stay as they are (see "The public copy keeps the presets
out of it"). `tests/test_architecture.py`'s Agnostic guard holds it. Outside the tables, a paragraph names a repo's
tool only beside one of another language, and no team's ticket key. Why: the maintainer, 2026-10-19, asked "is PR
watch java-centric?" after a session's wait for a Maven run hung: "I want PR Watch to be agnostic of everything except
the technologies it is using, like jira, git, github". Then (2026-11-10): Confluence joins the list, read with the
Jira login and client. Why: it shares one Atlassian login with Jira, so it adds no second sign-in. One new token in
Settings › Jira is fine if the saved one is refused. The maintainer said yes at 02:37.
