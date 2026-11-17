---
name: a-pass-starts-only-if-its-switches-say-so-at-that
date: 2026-10-08
section: product
state: in force
---

# A pass starts only if its switches say so at that moment; Review now starts also with a switch off.

The start
step reads config.json again just before a pass starts, and the watcher reads it again when it writes an event
line. Switching Auto review off (a repo's, My PRs', or all) takes those PRs off the line at once, never a running
pass. Each settings.log line names who wrote it and the old and new
value. The switches are rules (next to "Settings resolve per repo and author"). They are judged for each PR's author
(`bin/autotakes.py`: the queue entry's author, else the cards' `authors.json`). A switch off leaves the PRs a more
specific rule turns back on, in line and starting. Since 2026-10-08 the Automatic review switch off is Only when you
ask for everyone, so a Review now runs with it off too (`background.active(asked=True)`). Shut down still
stops one. On Not reviewed it runs Comments only.
Why: the maintainer: "why did autoreview start in auth?" (a pass started a minute after auth's switch went off,
because the check had read the settings before). The repo switch is for the passes that start by themselves.
A Review now is asked for.
