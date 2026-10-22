#!/usr/bin/python3
"""Which Claude session made an edit to an installed skill, from Claude Code's own logs of its sessions
(<its config folder>/projects/<folder>/<session id>.jsonl, and its subagents' in <session id>/subagents/, each line
naming the session: bin/health/): the latest Edit, Write or MultiEdit whose file is in the skill's folder
(~/.claude/skills/<name>/... or <state_dir>/skills/<name>/..., links resolved); an edit of the very file comes before
one of another file of the skill. Only the logs written since the edit are read, and of each only the lines that name
the skill.
"""
import glob
import os
import sys

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from health import api as health  # noqa: E402
from core import sessionfile  # noqa: E402

EDITS = ("Edit", "Write", "MultiEdit")                 # Claude Code's tools that change a file
LOGS = ("*.jsonl", os.path.join("*", "subagents", "*.jsonl"))   # a session's, and its subagents' (under the session)
SLACK = 60                                             # s: a log written this long before the edited file still counts


def within(path, folders):
    """The path of `path` inside one of `folders` (as written, else with links resolved), or None."""
    for folder in folders:
        for one, root in ((path, folder), (os.path.realpath(path), os.path.realpath(folder))):
            root = root.rstrip("/") + "/"
            if one.startswith(root):
                return one[len(root):]
    return None


def session_of(log):
    """The session a log is of, by its path: <session id>.jsonl, or <session id>/subagents/<agent>.jsonl."""
    folder = os.path.dirname(log)
    return os.path.basename(os.path.dirname(folder)) if os.path.basename(folder) == "subagents" \
        else os.path.splitext(os.path.basename(log))[0]


def who(name, folders, rel, since=0.0):
    """{session, cwd, at} of the latest edit into the skill `name` (folders: its link and its copy), one of its file
    `rel` first; None when no log has one. since: the edited file's time (s); older logs are not read."""
    best = None
    projects = os.path.join(glob.escape(health.claude_dir()), "projects", "*")
    for log in (log for pattern in LOGS for log in glob.glob(os.path.join(projects, pattern))):
        try:
            if os.path.getmtime(log) < since - SLACK:
                continue
        except OSError:
            continue
        for entry, blocks in sessionfile.blocks(log, (f"/{name}/",)):
            for block in blocks:
                if block.get("type") != "tool_use" or block.get("name") not in EDITS:
                    continue
                where = within(str((block.get("input") or {}).get("file_path") or ""), folders)
                if where is not None:
                    found = (where == rel, str(entry.get("timestamp") or ""),
                             str(entry.get("sessionId") or session_of(log)),
                             str(entry.get("cwd") or ""))
                    best = max(best, found) if best else found
    return {"session": best[2], "cwd": best[3], "at": best[1]} if best else None
