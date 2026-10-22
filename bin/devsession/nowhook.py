#!/usr/bin/python3
"""The Stop hook of a PR Watch session's launch (bin/guard/api.py: settings()). Claude Code runs it when a turn ends,
the hook input on stdin. A turn that ends with background runs going and no line set this turn (bin/devsession/sessionnow.py) is
sent back once: exit 2, and stderr tells the session to say what it waits for. Anything else lets the turn end, also
a transcript it cannot read: a hook that holds a session on a guess holds it for nothing.

    nowhook.py <state folder> < <hook input JSON>

Why: the maintainer, 2026-10-19: a session went idle with a run going and nothing on the page said what it waited for.
"""
import json
import os
import sys
from datetime import datetime

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from devsession import nowlines  # noqa: E402
from core import clock  # noqa: E402
from reviews import api as reviews  # noqa: E402

SAY = ("Say what you wait for before you stop: pr-watch-ctl.sh now <KEY or repo pr> \"<what you do>\" --waits \"<what>\" "
       "--on \"<who>\". A run of yours is still going, and PR Watch shows your line on the card.")


def stamp(text):
    """A transcript's timestamp ("2026-10-19T13:00:00.250Z") or a line's `at` as a time, None when it is not one."""
    try:
        return datetime.fromisoformat(str(text).replace("Z", "+00:00"))
    except ValueError:
        return None


def turn_began(transcript):
    """When the latest message into the session came (not a tool's result), None when the log does not say."""
    began = None
    try:
        with open(transcript, errors="replace") as log:
            for line in log:
                try:
                    entry = json.loads(line)
                except ValueError:
                    continue
                message = entry.get("message") if isinstance(entry, dict) else None
                if entry.get("type") == "user" and not reviews.tool_results(
                        message.get("content") if isinstance(message, dict) else None):
                    began = stamp(entry.get("timestamp")) or began
    except OSError:
        return None
    return began


def owed(state_dir, hook_input):
    """SAY when the session of `hook_input` ends a turn with background runs going and no line set since the turn
    began, and it was not sent back already (stop_hook_active); "" otherwise."""
    transcript, session = hook_input.get("transcript_path"), hook_input.get("session_id")
    if hook_input.get("stop_hook_active") or not transcript or not reviews.background_running(transcript):
        return ""
    began = turn_began(transcript)
    for line in nowlines.read(state_dir).values():
        if line.get("session") == session and (not began or (stamp(line.get("at")) or began) >= began):
            return ""
    return SAY


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    try:
        hook_input = json.load(sys.stdin)
        said = owed(sys.argv[1], hook_input) if isinstance(hook_input, dict) else ""
    except Exception:                                  # a hook that fails must not hold the session
        said = ""
    if said:
        print(said, file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
