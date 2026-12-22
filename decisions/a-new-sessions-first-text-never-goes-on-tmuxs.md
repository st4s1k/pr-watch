---
name: a-new-sessions-first-text-never-goes-on-tmuxs
date: 2026-10-09
section: product
state: retired
---

# (Retired 2026-12-22) A new session's first text never goes on tmux's command line.

PR Watch writes it to a file in the session's job
folder. A shell in the new window hands it to Claude Code whole (bin/firstprompt.py). Why: tmux refuses a command over
about 16 KB. On 2026-10-09 a long message from your session and a long review prompt started no session, so nobody
answered and no review started all night.

Retired (2026-12-22): no session starts in tmux, whose limit of 16 KB was the reason, and `bin/firstprompt.py` went with it. The rule now is "Sessions run in `prw host` and open in your own terminal with `prw attach`".
