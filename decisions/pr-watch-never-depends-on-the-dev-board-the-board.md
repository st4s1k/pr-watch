---
name: pr-watch-never-depends-on-the-dev-board-the-board
date: 2026-10-06
section: how-we-build
state: in force
---

# PR Watch never depends on the dev board; the board depends on PR Watch (2026-10-06).

The board and the tools
call PR Watch through its public command `pr-watch-ctl.sh` (`errors --json`, `errors-ack` since v1.89.0). Such
commands are general, worded for a terminal and scripts, and PR Watch's code, docs and commands never name the
board. A board feature that needs PR Watch data or an action calls the command. When it lacks one, a general command
is queued in PR Watch. The board never imports PR Watch's modules, which a refactor could break silently. Why: the
maintainer, 2026-10-06: "I hope we don't need to hard couple PR Watch and devboard", then "you can access the code,
it's important that PR Watch doesn't depend on devboard, devboard is for development only", then "so pr-watch-ctl.sh
then? for the error ack", "yes".
Then (2026-10-29): the board and every dev tool depend only on PR Watch's public interface ("PR Watch's public
interface is `prw <word> --json`").
