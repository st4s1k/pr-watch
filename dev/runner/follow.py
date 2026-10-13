#!/usr/bin/python3
"""Follows a runner's Claude session live, in a terminal window of its own: the dev board's Session on an In flight
card, or a click on a runner's name in Sessions, opens one (the maintainer, 2026-10-13: "a [ Session ] button for
inflight that opens a terminal window that I can watch, how it thinks, what it does"). Its transcript is found from
the session's pid (~/.claude/sessions/<pid>.json names it); what is there is shown first, then each step as it comes:
its words, its thinking when the transcript keeps it (Claude Code mostly keeps it empty), each tool in one line (an
edit with its change), each result cut after its first lines. Once the session's process is gone the window says so
and stays until Enter. Ctrl+C or ⌘W close the window alone: it only reads the transcript, the session goes on.

    follow.py <pid> [<label>]      the window named "Session · <label> · pid <pid>"

  18:31 claude  I will fix the read.
  18:31 run     tests/run.sh test_x
                ok
  18:32 edit    /w/a.py
                - a = 1
                + a = 2
"""
import glob
import json
import os
import sys
import time
from datetime import datetime

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from live import KIND  # noqa: E402   the same words as the board's Watch

DIM, BOLD, CYAN, RED, END = "\x1b[2m", "\x1b[1m", "\x1b[36m", "\x1b[31m", "\x1b[0m"
PAD = " " * 14                                        # under the time and the word: "18:31 claude  "
RESULT_LINES = 6                                       # a result's first lines; the rest counted
EDIT_LINES = 12                                        # an edit's lines on each side
IDLE = 3.0                                             # seconds with nothing new before the end is said


def transcript_of(home, pid):
    """The session's transcript (~/.claude/projects/<folder>/<session id>.jsonl), None while it has none."""
    try:
        with open(os.path.join(home, ".claude", "sessions", str(pid) + ".json")) as f:
            sid = json.load(f).get("sessionId")
    except (OSError, ValueError):
        return None
    found = glob.glob(os.path.join(home, ".claude", "projects", "*", str(sid) + ".jsonl")) if sid else []
    return found[0] if found else None


def clock(entry):
    """The step's time, this Mac's: "18:31"; "" when the entry has none."""
    try:
        return datetime.fromisoformat(entry["timestamp"].replace("Z", "+00:00")).astimezone().strftime("%H:%M")
    except (KeyError, ValueError, AttributeError):
        return ""


def block(at, word, text, colour=""):
    """Lines of <text>: the first after the time and the word, the rest under it."""
    rows = text.rstrip("\n").split("\n") or [""]
    first = (at.ljust(5) + " " + word.ljust(7) + " ")
    return [first + colour + rows[0] + (END if colour else "")] + [PAD + colour + r + (END if colour else "") for r in rows[1:]]


def tool(at, name, args):
    """A tool's line: its word (live.py's) and what it works on; an edit with its change."""
    word = KIND.get(name, name.lower()[:7])
    if name == "Bash":
        return block(at, word, args.get("command", ""), BOLD)
    if name in ("Read", "Write", "Edit", "MultiEdit", "NotebookEdit"):
        lines = block(at, word, args.get("file_path", args.get("notebook_path", "")), BOLD)
        if name == "Edit":
            for sign, text in (("- ", args.get("old_string", "")), ("+ ", args.get("new_string", ""))):
                rows = text.split("\n")
                lines += [PAD + (RED if sign == "- " else CYAN) + sign + r + END for r in rows[:EDIT_LINES]]
                if len(rows) > EDIT_LINES:
                    lines.append(PAD + DIM + "… %d more lines" % (len(rows) - EDIT_LINES) + END)
        if name == "Write":
            lines[-1] += DIM + " (%d lines)" % len(args.get("content", "").split("\n")) + END
        return lines
    what = args.get("pattern") or args.get("description") or args.get("url") or args.get("query") or ""
    return block(at, word, str(what) if what else json.dumps(args)[:200], BOLD)


def result(content, error):
    """A result's first lines, dim (an error red, led by ✕), and how many more."""
    text = content if isinstance(content, str) else "\n".join(
        c.get("text", "") for c in content or [] if isinstance(c, dict) and c.get("type") == "text")
    rows = text.rstrip("\n").split("\n") if text.strip() else []
    if error:
        return [PAD + RED + "✕ " + r + END for r in rows[:RESULT_LINES]] or [PAD + RED + "✕" + END]
    lines = [PAD + DIM + r + END for r in rows[:RESULT_LINES]]
    if len(rows) > RESULT_LINES:
        lines.append(PAD + DIM + "… %d more lines" % (len(rows) - RESULT_LINES) + END)
    return lines


def lines_of(entry):
    """One transcript entry in lines: the prompt (one line), Claude's words and thinking, each tool and each result."""
    message = entry.get("message") or {}
    content = message.get("content")
    at = clock(entry)
    if entry.get("type") == "user" and isinstance(content, str):
        rows = content.rstrip("\n").split("\n")
        return [at.ljust(5) + " prompt  " + rows[0] + DIM + " (%d lines)" % len(rows) + END]
    out = []
    for part in content if isinstance(content, list) else []:
        kind = part.get("type") if isinstance(part, dict) else None
        if kind == "text" and part.get("text", "").strip():
            out += block(at, "claude", part["text"], CYAN)
        elif kind == "thinking" and part.get("thinking", "").strip():
            out += block(at, "think", part["thinking"], DIM)
        elif kind == "tool_use":
            out += tool(at, part.get("name", ""), part.get("input") or {})
        elif kind == "tool_result":
            out += result(part.get("content"), part.get("is_error"))
    return out


def follow(path, alive, write, sleep=time.sleep, idle=IDLE):
    """What <path> holds, then each line as it comes, until alive() is false and nothing came for <idle> seconds."""
    seen, rest, quiet = 0, b"", 0.0
    while True:
        with open(path, "rb") as f:                   # bytes: a line cut mid-letter waits whole for its end
            f.seek(seen)
            got = f.read()
        seen += len(got)
        rest += got
        *whole, rest = rest.split(b"\n")
        for line in whole:
            try:
                entry = json.loads(line.decode("utf-8", "replace"))
            except ValueError:
                continue
            for out in lines_of(entry):
                write(out)
        quiet = 0.0 if whole else quiet + 0.5
        if not alive() and quiet >= idle:
            write("")
            write(BOLD + "— the session ended —" + END)
            return
        sleep(0.5)


def running(pid):
    try:
        os.kill(int(pid), 0)
        return True
    except (OSError, ValueError):
        return False


def title(pid, label):
    """The window's title, set by the terminal's own escape (OSC 0): "Session · build · pid 97811"."""
    return "\x1b]0;Session · " + (label + " · " if label else "") + "pid " + pid + "\x07"


def print_line(line):
    print(line, flush=True)


def main():
    """The window's whole life: the header, the session followed, then Enter closes it. Ctrl+C or ⌘W close the window
    alone: the session runs in its own runner, and this only reads its transcript."""
    pid = sys.argv[1] if len(sys.argv) > 1 else ""
    label = sys.argv[2] if len(sys.argv) > 2 else ""
    home = os.path.expanduser("~")
    if sys.stdout.isatty():
        sys.stdout.write(title(pid, label))
    print_line(BOLD + "Session · pid " + pid + END + DIM + " · read only: this window only shows it; Ctrl+C or ⌘W close it, "
               "the session goes on" + END + "\n")
    try:
        path = transcript_of(home, pid)
        while path is None and running(pid):
            time.sleep(1)
            path = transcript_of(home, pid)
        if path is None:
            print_line("No transcript for pid " + pid + ": the session ended, or it is no Claude session.")
        else:
            follow(path, alive=lambda: running(pid), write=print_line)
        input(DIM + "\nEnter closes this window." + END)
    except (EOFError, KeyboardInterrupt):
        print_line("\n" + DIM + "Closed. The session goes on: this window only showed it." + END)

if __name__ == "__main__":
    main()
