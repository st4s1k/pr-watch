"""The short passes' commands, as `watch-prs.py` runs them (shortpass.py): each kind's `<key>-start` and
`<key>-end [--none]`, and the reads its session may ask for between them (its module's READ_COMMANDS: {name: (what
follows <session>, its check of the arguments)}). Each takes <repo> <pr> <session> first. The kind's module runs
them: command(config, action, args, repo, number, session, own) -> (exit code, what to print), own the PR's own
folder. A start that works marks the session's pass begun; an end that works makes it over, as release does."""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, List, NoReturn, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from shortpasses import shortpass  # noqa: E402
from shortpasses.top import Top  # noqa: E402

Fits = Callable[[List[str]], bool]                     # a command's check of its arguments, <repo> <pr> <session> first


def _start_fits(args: List[str]) -> bool:
    return len(args) == 3


def _end_fits(args: List[str]) -> bool:
    return len(args) == 3 or (len(args) == 4 and args[3] == "--none")


def command_of(action: str) -> Optional[Tuple[str, str, Fits]]:
    """(its kind, what follows <session>, its check) of a short pass's command, None for another. Only a read loads its
    kind's module: watch-prs.py asks at each of its commands."""
    key = next((key for key in shortpass.TABLE if action.startswith(f"{key}-")), None)
    if key is None:
        return None
    if action in (f"{key}-start", f"{key}-end"):
        return (key, "", _start_fits) if action.endswith("-start") else (key, " [--none]", _end_fits)
    found = getattr(shortpass.TABLE[key].load(), "READ_COMMANDS", {}).get(action)
    return (key, *found) if found else None


def main(top: Top, config: Dict[str, Any], action: str, args: List[str],
         pr_args: Callable[[Dict[str, Any], List[str]], Tuple[Dict[str, Any], int]],
         session_arg: Callable[[str], str]) -> NoReturn:
    """Runs one command and exits with its code. pr_args(config, args) -> (repo, number), session_arg(text) -> the
    session id: watch-prs.py's own checks."""
    found = command_of(action)
    if found is None:
        sys.exit(f"{action}: no short pass has this command")
    key, more, fits = found
    if not fits(args):
        sys.exit(f"usage: watch-prs.py {action} <repo> <pr> <session>{more}")
    repo, number = pr_args(config, args)
    session = session_arg(args[2])
    own = top.own(config, repo["name"], number)
    code, message = shortpass.TABLE[key].load().command(config, action, args, repo, number, session, own)
    if message:
        print(message)
    if code == 0 and action == f"{key}-start":
        top.begun(config, session)
    if code == 0 and action == f"{key}-end":
        top.ended(config, session)
    sys.exit(code)
