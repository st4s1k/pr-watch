---
name: pr-watch-knows-only-the-tools-it-runs-on-git
date: 2026-10-19
section: product
state: in force
---

# PR Watch knows only the tools it runs on: Git, GitHub, Jira, Claude Code or Antigravity, tmux and macOS.

Nothing in the app, its
skills or its docs assumes a repo's language, build tool, framework or test setup. Where it must touch one, it goes
through a table with a row per tool (bin/guard/buildcommands.py is the model). The examples come in more than one
language or none. The app ships no team preset (see "This repo ships no team preset; only presets a person adds exist."). `tests/test_architecture.py`'s Agnostic guard holds it. Outside the tables, a paragraph names a repo's
tool only beside one of another language, and no team's ticket key. Why: the maintainer, 2026-10-19, asked "is PR
watch java-centric?" after a session's wait for a Maven run hung: "I want PR Watch to be agnostic of everything except
the technologies it is using, like jira, git, github". Then (2026-11-10): Confluence joins the list, read with the
Jira login and client. Why: it shares one Atlassian login with Jira, so it adds no second sign-in. One new token in
Settings › Jira is fine if the saved one is refused. The maintainer said yes at 02:37.
Then (2026-12-04): Antigravity's CLI (`agy`) joins Claude Code as a second CLI. Settings › Claude Code gets the pick
Sessions run on, Claude Code or Antigravity, with Claude Code as the default. Every session PR Watch starts runs on the
picked CLI. Each CLI is a row of one table with its program, flags, hook events and tool names. A third CLI is one more
row. On agy the guard runs as agy's PreToolUse hook, and the card states come from its start, prompt, tool and stop
hooks. The maintainer's own agy sessions and the dev runners do not change. Was: PR Watch knows only the tools it runs
on: Git, GitHub, Jira, Claude Code, tmux and macOS. Why: on 2026-12-04 the maintainer wanted to try the Gemini
subscription in PR Watch. The new models (Neon and the others) come only through agy, not through Claude Code. The same
day the maintainer said PR Watch serves any AI model, not one taste.
