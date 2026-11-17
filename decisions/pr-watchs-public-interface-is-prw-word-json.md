---
name: pr-watchs-public-interface-is-prw-word-json
date: 2026-10-29
section: how-we-build
state: in force
---

# PR Watch's public interface is `prw <word> --json`; outside tools use only it, and PR Watch never names a tool (2026-10-29).

Any tool outside PR Watch, the dev tools included, reads and acts on PR Watch only through `prw`
commands with `--json`. It never goes through its files, logs or folders. This is the tested way, as in `gh --json`,
`kubectl -o json` and `docker events`. PR Watch never names a tool that uses it. Each command's JSON carries a version
and a test pins its shape; a change to the shape is a new version. The commands are `prw health`, `prw cards`,
`prw errors`, `prw state moves --since`, `prw tables`, `prw sessions` and `prw events --follow`. Each is added with
its piece of the Rust plan. The last one streams moves, errors and session events as they happen. `prw` runs on
Windows, Linux and macOS, so whatever is built on them does too. Until a command exists, a dev tool keeps today's
read; the piece that adds the command moves the tool onto it.

Why: the maintainer, 2026-10-29: "pr watch app shouldn't know about dev tools, vice-versa, pr watch app should
expose 'something' for dev tools to use, this way, many things can be cross platform", then "go, record both and
queue the board". Found: the dev code reads six of PR Watch's own files. They are state-machine.log in 8 places,
actions.log in 9, dashboard-cards.json in 10, health.json, session-now.json and the dashboard's address. PR Watch
names the dev tools only in two code comments.
