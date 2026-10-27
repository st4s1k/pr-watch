"""Stop on a ticket's card: PR Watch's own session on it ends; its branch, worktree and plan stay. The story's record
turns "ended" with "byYou", so its row says "You stopped it" with Resume, which starts a new session from plan.md
(start.start()). The record changes first, so the look after each check (start.sweep()) never takes the end for a
crash; then its window closes (`acts.close`). A start still making its worktree is given up: its process finds the
record changed and closes the window it made (bin/ticketstart.py run()); a start that moves the session to the repo
your user named ends its old session too (start.end_moved()); its parts in other repos end too (parts.py). One line
in actions.log."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, log  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import door, read, start, starts, states  # noqa: E402

STOPPED = "you pressed Stop on My tickets"             # its end in sessions.log, and the record's "error"


def stop(host: Host, state_dir: str, acts: start.Acts, key: str, version: object = None) -> tuple:
    """Stop on ticket `key`: (200, {"ok": True}) once its session's record says so, else (409, {"ok": False,
    "message": why}). The session moves to "ended" through the table first (door.click(): `version` the page read);
    a session that is not starting or running is refused with its line, and nothing is written."""
    moved = door.click(state_dir, key, states.SESSION, "ended", version, "Stop")
    if moved["refused"]:
        return 409, start.no(moved["line"])
    story, record = starts.of(state_dir, key, read.story_of(state_dir, key))
    if not record or record.get("state") not in starts.RUNNING:
        return 409, start.no(f"PR Watch's session is not on {key}")
    ended = dict(record, state="ended", error=STOPPED, byYou=True, at=host.clock().strftime(clock.STAMP))
    if not starts.settle(state_dir, story, record, ended):
        return 409, start.no(f"PR Watch's session on {key} changed meanwhile: look again")   # the check repairs the table
    config, window = start.config_of(host, state_dir), record.get("tmux") or (record.get("from") or {}).get("tmux")
    try:
        if record["state"] == "started":
            acts.close(config, record, STOPPED)
        start.end_moved(config, acts, record, STOPPED)   # a move's old session too
    except Exception as failure:                      # tmux gone, a log not written: the record says stopped
        host.report(start.SOURCE, "warning", f"{key}: Stop did not close the window of PR Watch's session: "
                    f"{log.one_line(failure, 200)}", fix_hint=f"Its window, {window}, is on PR Watch's tmux server: "
                    "close it there.", state_dir=state_dir)
    host.log(state_dir, f"{key}: Stop on My tickets: PR Watch's session on it ended; its branch, worktree and plan "
                        "stay")
    stop_parts(host, config, state_dir, acts, story)
    return 200, {"ok": True}


def stop_parts(host: Host, config: dict, state_dir: str, acts: start.Acts, story: str) -> None:
    """Each running part of the story (parts.py) ends the same way; Resume on the story starts it again."""
    for repo, part in starts.parts(state_dir, story).items():
        if part.get("state") not in starts.RUNNING:
            continue
        ended = dict(part, state="ended", error=STOPPED, byYou=True, at=host.clock().strftime(clock.STAMP))
        if not starts.settle(state_dir, starts.unit(story, repo), part, ended) or part["state"] != "started":
            continue
        try:
            acts.close(config, part, STOPPED)
        except Exception as failure:                  # tmux gone: the record says stopped
            host.report(start.SOURCE, "warning", f"{part['key']}: Stop did not close the window of PR Watch's session "
                        f"in {repo}: {log.one_line(failure, 200)}", fix_hint=f"Its window, {part.get('tmux')}, is on "
                        "PR Watch's tmux server: close it there.", state_dir=state_dir)
