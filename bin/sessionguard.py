#!/usr/bin/python3
"""PR Watch's guard, the PreToolUse hook of its own sessions (bin/guard/api.py: settings()). Claude Code runs it before
each shell command (Bash, Monitor), file edit and MCP tool call, the call on stdin. Its one argument is the session's
limits (JSON), grown by what PR Watch gave it since its launch (guard.grown()). Exit 2 refuses the call, stderr
saying why to the session; exit 0 lets it run, and a command PR Watch lent it since its launch (guard.allowed())
is said allowed on stdout, which its launch's permission list does not name. A call it cannot read is refused, and so is one it fails on (Claude
Code runs a call whose hook exits 1): a guard that waves through what it cannot read guards nothing.

    sessionguard.py '<limits JSON>' < <hook input JSON>
"""
import json
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from guard import api as guard  # noqa: E402


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    try:
        limits, call = json.loads(sys.argv[1]), json.load(sys.stdin)
        grown = guard.grown(limits) if isinstance(limits, dict) else {}
        refused = guard.check(call, grown) if isinstance(call, dict) and isinstance(limits, dict) \
            else f"{guard.GUARD}: it could not read this call."
        lent = not refused and guard.allowed(call, grown)
    except Exception as failure:                       # a crash refuses too: exit 1 would let the call run
        refused, lent = f"{guard.GUARD}: it could not read this call ({str(failure) or type(failure).__name__}).", False
    if refused:
        print(refused, file=sys.stderr)
        sys.exit(2)
    if lent:                                           # what PR Watch lent after the launch: its list does not name it
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow",
                                                 "permissionDecisionReason": "PR Watch lent this to the session"}}))


if __name__ == "__main__":
    main()
