---
name: every-script-that-ships-with-the-app-becomes-a-prw
date: 2026-10-30
section: how-we-build
state: in force
---

# Every script that ships with the app becomes a `prw` command, the skills' Python helpers too; `watch-events.sh` goes (2026-10-30).

Each shell script of the app becomes a `prw` command. These are install.sh and uninstall.sh. The rest
are Install PR Watch.command, the words of bin/pr-watch-ctl.sh, bin/session-start.sh and the skills' config.sh. The
skills' refs.sh and jira-*.sh are the last two. Each Python helper of the skills (the seven jira-*.py,
writing-std's check.py and the five scripts of its references/) becomes one too. Each is built in the Rust
item that owns its work, by the table in the Rust plan (in git's history until 2026-12-22, "The shell scripts"). A skill that called a
script calls the command, and the shipped skills hold no `.sh` and no `.py` file (rust-install's test checks it).
`bin/watch-events.sh` goes with no replacement. prw starts every review session itself, in a host. So a session you
opened has no use for the fallback that followed the events and armed a Monitor. The dev tools' scripts are the next
plan's. Why: "Rust for everything but UI" (c29f3f4c1) rules out shell and Python, and Windows has neither by default.
Then (2026-10-30): writing-std's reference fetcher (the five scripts of its references/) is a dev tool, not a `prw`
command. Only the maintainer runs it, so it moves with the dev tools (devtools-rust). `prw writing check` stays. Was:
the five scripts were `prw writing fetch` in rust-install.
