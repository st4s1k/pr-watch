#!/usr/bin/python3
"""Turns a headless Claude session's stream (claude -p --output-format stream-json --verbose) into one readable
line per step, on the screen and in state/live.log, and writes the session's final answer to the file given (its session id
in <file>.sid, for run-queue.sh to resume it; its own steps in <file>.live, for the dev board's Watch; the model it
runs on and its effort, from Claude Code's init event, in <file>.model and <file>.effort, for the board's
"default (Opus 5.5)" and "default (xhigh)"):

    claude -p ... --output-format stream-json --verbose | live.py <answer file> <label>

  00:31 read   WORK.md
  00:32 run    TEST_JOBS=4 tests/run.sh test_sessions
  00:34 edit   skills/pr-review/SKILL.md
  00:35 note   The skill now says to use Glob for the tickets folder…
"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402

LIVE = paths.LIVE_LOG
KIND = {"Read": "read", "Edit": "edit", "Write": "write", "MultiEdit": "edit", "Bash": "run", "Grep": "search",
        "Glob": "find", "Agent": "agent", "Task": "agent", "TodoWrite": "plan", "WebFetch": "fetch"}


def short(text, size=150):
    text = " ".join(str(text or "").split())
    return text if len(text) <= size else text[:size - 1] + "…"


def what(tool, given):
    if tool in ("Read", "Edit", "Write", "MultiEdit"):
        path = given.get("file_path", "")
        return path.replace(os.path.dirname(paths.REPO) + os.sep, "")   # pr-watch-work/dev/..., pr-watch/dev/...
    if tool == "Bash":
        return given.get("description") or given.get("command", "")
    if tool in ("Grep", "Glob"):
        return f"{given.get('pattern', '')} {given.get('path', '') or ''}".strip()
    if tool in ("Agent", "Task"):
        return given.get("description") or given.get("prompt", "")[:80]
    return json.dumps(given)[:120]


def main():
    answer_file, label = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "session"
    live = open(LIVE, "a", buffering=1)
    own = open(answer_file + ".live", "a", buffering=1)

    def say(kind, text):
        line = f"{time.strftime('%H:%M')} {kind:<6} {short(text)}"
        print(line, flush=True)
        live.write(line + "\n")
        own.write(line + "\n")

    say("start", f"{label} session")
    answer, sid = "", ""
    for raw in sys.stdin:
        try:
            event = json.loads(raw)
        except ValueError:
            continue
        if event.get("session_id") and event["session_id"] != sid:   # <answer file>.sid: run-queue.sh resumes a session
            sid = event["session_id"]                                   # the network or a pause cut off
            with open(answer_file + ".sid", "w") as f:
                f.write(sid + "\n")
        if event.get("type") == "system" and event.get("subtype") == "init":
            for part in ("model", "effort", "apiKeySource"):                            # <answer file>.model, .effort: what "default"
                if event.get(part) not in (None, ""):                   # runs on, at what effort
                    with open(answer_file + "." + part.lower(), "w") as f:
                        f.write(str(event[part]) + "\n")
        if event.get("type") == "assistant":
            for block in (event.get("message") or {}).get("content") or []:
                if block.get("type") == "tool_use":
                    say(KIND.get(block.get("name"), block.get("name", "tool").lower()[:6]),
                        what(block.get("name"), block.get("input") or {}))
                elif block.get("type") == "text" and block.get("text", "").strip():
                    say("note", block["text"])
        elif event.get("type") == "result":
            answer = event.get("result") or ""
    with open(answer_file, "w") as out:
        out.write(answer + "\n")
    say("end", answer.strip().splitlines()[-1] if answer.strip() else "no answer")


if __name__ == "__main__":
    main()
