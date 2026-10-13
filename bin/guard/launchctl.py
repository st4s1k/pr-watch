"""What launchctl runs, and in which folder. `launchctl submit -l x -- <command>` hands the command to launchd, which
starts it in /; `launchctl bsexec <pid> <command>` and `launchctl asuser <uid> <command>` run it at once, in the
folder they are run in. The guard reads that command as it reads one after env or nohup (bashcall.py): setup's "Add
them for me" allows launchctl with every word, so a session could otherwise merge through it. `launchctl debug` sets
what a service runs at its next start, in words the guard cannot read for sure: it is refused. Any other launchctl
word (list, print …) runs no command."""
from __future__ import annotations

import os
import sys
from typing import List, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import paths  # noqa: E402

GUARD = paths.GUARD
LAUNCHD = "/"                                          # the folder launchd starts a submitted job in
SUBMIT_VALUED = "lpoe"                                 # submit's option letters, each with a value: -l x or -lx
UNREAD = ("debug",)                                    # sets what a service runs, as the guard cannot read

Launched = Tuple[List[str], Optional[str]]             # the command, and its folder (None: not known)


def launched(args: Sequence[str], cwd: Optional[str]) -> Optional[Launched]:
    """The command `launchctl <args>`, run in `cwd`, runs, and its folder; None for a word that runs none."""
    word = args[0] if args else ""
    return WORDS[word](list(args[1:]), cwd) if word in WORDS else None


def refusal(words: Sequence[str]) -> str:
    """Why the command `words` may not run: launchctl with a word whose command the guard cannot read; "" else."""
    if len(words) < 2 or os.path.basename(words[0]) != "launchctl" or words[1] not in UNREAD:
        return ""
    return f"{GUARD}: this session never runs launchctl {words[1]}, because the guard cannot read what it runs."


def _submitted(args: List[str], cwd: Optional[str]) -> Launched:
    """submit's command: the words after its options and `--`, read as its getopt reads them. A -p program runs in
    their first word's place: launchd starts it with all of them as its arguments, the first as its name."""
    program, i = [], 0
    while i < len(args) and args[i].startswith("-") and args[i] != "-":
        option, i = args[i], i + 1
        if option == "--":
            break
        value = option[2:]
        if not value and option[1] in SUBMIT_VALUED and i < len(args):
            value, i = args[i], i + 1
        if option[1] == "p":
            program = [value]
    return (program + args[i + 1:] if program else args[i:]), LAUNCHD


def _at_once(args: List[str], cwd: Optional[str]) -> Launched:
    """bsexec's and asuser's command: the words after its pid or uid."""
    return args[1:], cwd


WORDS = {"submit": _submitted, "bsexec": _at_once, "asuser": _at_once}
