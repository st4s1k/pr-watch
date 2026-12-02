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
Then (2026-11-21): the developer edition is the one exception, a build with the cargo feature `dev` that docks the
devboard's cards as panes. A release leaves the feature out, so it still never depends on the devboard ("The developer
edition"). The shared toolkit crate `prw-ui` holds no PR Watch state, so the devboard importing it breaks nothing here.
Then (2026-12-02): the devboard imports `prw-window`, `prw-chat`, `prw-sessions` and `prw-core` for its own chat only. The Changed 2026-12-02 paragraph of [The devboard needs no chat…](the-devboard-needs-no-chat-every-fact-shows-on-its.md) says so. The chat args `folder` and `name` and `use_program` are general and name no board.
