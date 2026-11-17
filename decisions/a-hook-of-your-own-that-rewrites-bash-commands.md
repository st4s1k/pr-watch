---
name: a-hook-of-your-own-that-rewrites-bash-commands
date: 2026-10-15
section: product
state: in force
---

# A hook of your own that rewrites Bash commands stays on in a background session; its lists hold the rewritten spelling too.

At each launch PR Watch asks each Bash hook in your settings what it does to a few sample commands. It
adds every Bash rule of the allowed and of the denied list once more behind what the hook puts in front (`rtk `).
Examples are `Bash(git *)` and `Bash(rtk git *)`, `gh pr view*--web*` and its twin (`bin/reviews/hookrewrites.py`).
Why: 2026-10-15, rtk's hook turned `git log` into `rtk git log`, which no rule matched. So don't-ask mode refused
every git command and the ticket read of a pass. `--setting-sources` without your settings was tried and drops your
skills (55 with them, 20 without, so pr-review is gone). A hook that does more than put words in front is not covered.
A prefix whose program shortens what a command prints has its bypass on the lists too (`rtk bypass `: `Bash(rtk bypass
git *)`, `hookrewrites.BYPASSES`). A private review's ticket read is spelled with it (`rtk bypass
~/.claude/skills/jira-ticket/jira-fetch.sh <KEY>`), so the criteria reach the pass whole.
Why: 2026-10-15, rtk cut the ticket's description lines to `...`, and `rtk recall` and `rtk bypass` were on no rule.
Then (2026-10-27): rtk was removed on 2026-10-17 (its proxy and hooks are gone), so no hook rewrites Bash commands
here now. The rule stays for any hook of your own that puts words in front of a command; the rtk examples above are
history.
