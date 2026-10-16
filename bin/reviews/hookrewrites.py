"""A hook of the person's own that rewrites a Bash command (rtk's `rtk hook claude` puts `rtk ` in front of `git log`).
Claude Code checks the rewritten command against a session's fixed lists, so `rtk git log` matched neither `Bash(git *)`
nor anything else, and don't-ask mode refused it. The person's hooks cannot be left out (--setting-sources without the
user's settings also drops the user's skills, which the passes need), so each hook is asked what it does to a few sample
commands, and a pass's lists get every Bash rule once more with that prefix: the allowed ones and the denied ones alike,
so a refused `git push *` stays refused as `rtk git push *`. A hook that does more than put words in front of a command
(a pipe after it, another command) is not covered.
A prefix whose program shortens what the command prints (rtk's) has its own way to run one command whole (BYPASSES:
`rtk bypass <command>`, which its hook leaves alone): each rule gets that twin too, and the ticket read is spelled with
it (bypass(), bin/myprs/criteria.py), for a review needs the ticket's criteria whole.
Why: 2026-10-15, every git command and the ticket read of a background pass on a service repo's PR was refused, for the
person had installed rtk the day before. Then, let through, the read came back with `...` in place of the ticket's
description lines, and `rtk recall` and `rtk bypass` were on no rule."""
from __future__ import annotations

import json
import os
import re
import sys
from typing import Any, Dict, List, Optional, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands  # noqa: E402
from reviews import claudedefaults  # noqa: E402

# what a pass runs most: a git read, a gh call, a skill's helper, anything else
SAMPLES = ("git status", "gh pr view 1", "~/.claude/skills/jira-ticket/jira-fetch.sh ABC-1", "ls")
LISTS = ("--allowedTools", "--allowed-tools", "--disallowedTools", "--disallowed-tools")   # the flags that hold rules
ASKED = 5                                              # s a hook has to answer
BYPASSES = {"rtk ": "rtk bypass "}                     # a prefix: the words that run one command past it unshortened


def bash_hooks() -> List[str]:
    """The commands of the hooks in the person's settings that run before a Bash call."""
    hooks = claudedefaults.settings().get("hooks")
    groups = hooks.get("PreToolUse") if isinstance(hooks, dict) else None
    found: List[str] = []
    for group in groups if isinstance(groups, list) else []:
        listed = group.get("hooks") if isinstance(group, dict) and runs_on_bash(group.get("matcher")) else None
        found += [hook["command"] for hook in listed if isinstance(hook, dict) and hook.get("type") == "command"
                  and isinstance(hook.get("command"), str)] if isinstance(listed, list) else []
    return found


def runs_on_bash(matcher: Any) -> bool:
    """True when a hook group with this `matcher` (a regex of the tool's name; none or `*`: every tool) is for Bash."""
    if not matcher or matcher == "*":
        return True
    try:
        return bool(re.fullmatch(str(matcher), "Bash"))
    except re.error:
        return False


def prefix_of(hook: str, sample: str, path: Optional[str]) -> str:
    """What the hook `hook` puts in front of the Bash command `sample`, "" when it leaves it or changes it otherwise.
    It runs as Claude Code runs it: through a shell, the call as JSON on its stdin, with `path` as its PATH."""
    call = {"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": sample, "description": "-"}}
    environment: Dict[str, str] = dict(os.environ, **({"PATH": path} if path else {}))
    done = commands.outside(["/bin/sh", "-c", hook], timeout=ASKED, input=json.dumps(call), env=environment)
    try:
        said = json.loads(done.stdout)["hookSpecificOutput"]["updatedInput"]["command"]
    except (ValueError, KeyError, TypeError):
        return ""
    return said[:-len(sample)] if isinstance(said, str) and said.endswith(sample) and said != sample else ""


def prefixes(path: Optional[str] = None) -> List[str]:
    """The words the person's hooks put in front of a Bash command, each once ("rtk "): what a pass's Bash rules must
    also match."""
    found = (prefix_of(hook, sample, path) for hook in bash_hooks() for sample in SAMPLES)
    return list(dict.fromkeys(prefix for prefix in found if prefix.strip()))


def bypass(path: Optional[str] = None) -> str:
    """The words that make a command's output reach the session whole past the person's hooks ("rtk bypass "), "" when
    no hook of theirs has one (BYPASSES)."""
    return next((BYPASSES[prefix] for prefix in prefixes(path) if prefix in BYPASSES), "")


def twinned(flags: Sequence[str], path: Optional[str] = None) -> List[str]:
    """Claude Code's `flags` with each Bash rule of --allowedTools and --disallowedTools followed by its twins, the
    rule spelled behind each of the person's prefixes and their bypasses: `Bash(git *)`, then `Bash(rtk git *)` and
    `Bash(rtk bypass git *)`. `path`: the PATH of the session, where the hooks are found. The flags as they are when no
    hook rewrites a command."""
    found = prefixes(path)
    found, result, rules = found + [BYPASSES[prefix] for prefix in found if prefix in BYPASSES], [], False
    for flag in flags:
        rules = flag in LISTS if flag.startswith("--") else rules
        result.append(flag)
        if rules and flag.startswith("Bash(") and not any(flag.startswith(f"Bash({prefix}") for prefix in found):
            result += [f"Bash({prefix}{flag[5:]}" for prefix in found]
    return result
