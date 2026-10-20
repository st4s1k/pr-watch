#!/usr/bin/python3
"""resume-after-clear.py: a SessionStart hook (matcher "clear") for sessions opened in the pr-watch clone. After /clear
in the pr-watch-dev session it sends "resume" as the first message and hands Claude the top block of resume-here.md,
so the maintainer types only /clear. Other sessions get nothing. Never blocks, always exit 0.
The maintainer (2026-10-20): "I see a repetitive pattern, with /clear -> resume ... I usually think of how to automate
it"; yes to sending resume by itself and to keeping only the top block of the notes.

    resume-after-clear.py [notes]     notes: resume-here.md by default
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "runner"))
import paths  # noqa: E402

NAME = "pr-watch-dev"
NOTES = os.path.join(paths.ROOT, "notes", "resume-here.md")


def records():
    folder = os.path.join(os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~/.claude"), "sessions")
    found = {}
    for f in os.listdir(folder):
        try:
            r = json.load(open(os.path.join(folder, f)))
            found[int(r["pid"])] = r
        except (OSError, ValueError, KeyError, TypeError):
            pass
    return found


def ancestors():
    """This hook's parent processes, nearest first: the Claude session that ran it is one of them."""
    pid = os.getppid()
    while pid > 1:
        yield pid
        out = subprocess.run(["/bin/ps", "-o", "ppid=", "-p", str(pid)], capture_output=True, text=True).stdout
        pid = int(out.strip() or 0)


def own_name(session_id):
    """The session's name from its record: by its id, or by its process while the record still has the old id."""
    all_ = records()
    by_id = [r for r in all_.values() if r.get("sessionId") == session_id]
    if by_id:
        return by_id[0].get("name") or ""
    return next((all_[p].get("name") or "" for p in ancestors() if p in all_), "")


def top_block(path):
    """The first "# Now" block of the notes, up to its next heading."""
    lines = open(path).read().splitlines()
    block = []
    for line in lines:
        if line.startswith("#") and block:
            break
        if line.startswith("# Now") or block:
            block.append(line)
    return "\n".join(block).strip()


def main():
    try:
        hook = json.load(sys.stdin)
        if hook.get("source") != "clear" or own_name(hook.get("session_id") or "") != NAME:
            return
        notes = sys.argv[1] if len(sys.argv) > 1 else NOTES
        context = ("The maintainer ran /clear; this hook sent \"resume\" for them. The hand-over from before /clear, the "
                   f"top of {NOTES}:\n\n{top_block(notes)}\n\nThis session's crons outlive /clear (CronList shows them): "
                   "what they check needs no checking again now. Answer in a few short lines, then go on.")
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "SessionStart", "initialUserMessage": "resume",
                                                 "additionalContext": context}}))
    except Exception:
        return


main()
