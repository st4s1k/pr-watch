#!/usr/bin/python3
"""session-size-reminder.py: a UserPromptSubmit hook for sessions opened in the pr-watch clone. When this session's
transcript passes 15 MB it adds one reminder to Claude's context: save progress first (WORK.md In progress, the tools'
resume-here.md, memory), then suggest /clear to the maintainer. Again only after 5 MB more. Never blocks, always exit 0.
The maintainer (2026-10-04): "remind me to clear the chat ... from time to time, have a limit of some kind ... but
before suggesting always save progress somewhere, so that info isn't lost"."""
import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "runner"))
import paths  # noqa: E402

FIRST_MB, STEP_MB = 15, 5
STATE = paths.state(".session-size-reminded.json")


def main():
    try:
        hook = json.load(sys.stdin)
        path, session = hook.get("transcript_path") or "", hook.get("session_id") or ""
        size_mb = os.path.getsize(path) / 1e6 if path and os.path.exists(path) else 0
        if size_mb < FIRST_MB:
            return
        try:
            state = json.load(open(STATE))
        except (OSError, ValueError):
            state = {}
        last = state.get(session)
        if last is not None and size_mb < last + STEP_MB:
            return
        state[session] = size_mb
        json.dump(state, open(STATE, "w"))
        note = (f"This session's transcript is {size_mb:.0f} MB (the limit is {FIRST_MB} MB, then every {STEP_MB} MB more): "
                "every reply rereads it. Before answering, save progress so nothing is lost: what is in flight and what "
                f"waits for the maintainer into {os.path.join(paths.ROOT, 'notes', 'resume-here.md')}, replacing its one '# Now' block (and WORK.md's In progress when "
                "no build runs), and memory for anything settled. Then, at the end of this reply, suggest /clear in one "
                "line and say where the notes are.")
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "UserPromptSubmit", "additionalContext": note}}))
    except Exception:
        return


main()
