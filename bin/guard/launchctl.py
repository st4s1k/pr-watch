"""What launchctl runs, and in which folder. `launchctl submit -l x -- <command>` hands the command to launchd, which
starts it in /; `launchctl bsexec <pid> <command>` and `launchctl asuser <uid> <command>` run it at once, in the
folder they are run in. The guard reads that command as it reads one after env or nohup (bashcall.py): setup's "Add
them for me" allows launchctl with every word, so a session could otherwise merge through it. `launchctl debug` sets
what a service runs at its next start, in words the guard cannot read for sure, and `load` and `bootstrap` start what
a plist names, which the guard never reads: they are refused. Any other launchctl word (list, print …) runs no
command. launchd also writes the files submit's -o and -e and debug's --stdout and --stderr name: the guard reads them
as writes, submit's from /, debug's from a folder it cannot know."""
from __future__ import annotations

import os
import sys
from typing import List, Optional, Sequence, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import paths  # noqa: E402

GUARD = paths.GUARD
LAUNCHD = "/"                                          # the folder launchd starts a submitted job in
SUBMIT_VALUED = "lpoe"                                 # submit's option letters, each with a value: -l x or -lx
SUBMIT_LOGS = "oe"                                     # submit's options whose value is a file launchd writes
DEBUG_LOGS = ("--stdout", "--stderr")                  # debug's, each with a file or none (the terminal)
UNREAD = ("debug", "load", "bootstrap")                # set or start what a service runs, unread by the guard

Launched = Tuple[List[str], Optional[str]]             # the command, and its folder (None: not known)
Written = List[Tuple[str, Optional[str]]]              # the files, each with the folder it is read from


def launched(args: Sequence[str], cwd: Optional[str]) -> Optional[Launched]:
    """The command `launchctl <args>`, run in `cwd`, runs, and its folder; None for a word that runs none."""
    word = args[0] if args else ""
    return WORDS[word](list(args[1:]), cwd) if word in WORDS else None


def logs(args: Sequence[str]) -> Written:
    """The files launchd writes for `launchctl <args>`, each with the folder its path is read from."""
    word = args[0] if args else ""
    return LOGS[word](list(args[1:])) if word in LOGS else []


def refusal(words: Sequence[str]) -> str:
    """Why the command `words` may not run: launchctl with a word whose command the guard cannot read; "" else."""
    if len(words) < 2 or os.path.basename(words[0]) != "launchctl" or words[1] not in UNREAD:
        return ""
    return f"{GUARD}: this session never runs launchctl {words[1]}, because the guard cannot read what it runs."


def _submitted(args: List[str], cwd: Optional[str]) -> Launched:
    """submit's command: the words after its options and `--`. A -p program runs in their first word's place: launchd
    starts it with all of them as its arguments, the first as its name."""
    options, start = _submit_options(args)
    program = [value for letter, value in options if letter == "p"][-1:]
    return (program + args[start + 1:] if program else args[start:]), LAUNCHD


def _submit_options(args: List[str]) -> Tuple[List[Tuple[str, str]], int]:
    """submit's options as (letter, value), read as its getopt reads them, and where its command starts."""
    options, i = [], 0
    while i < len(args) and args[i].startswith("-") and args[i] != "-":
        option, i = args[i], i + 1
        if option == "--":
            break
        value = option[2:]
        if not value and option[1] in SUBMIT_VALUED and i < len(args):
            value, i = args[i], i + 1
        options.append((option[1], value))
    return options, i


def _submit_logs(args: List[str]) -> Written:
    """submit's -o and -e: launchd opens them from /, as it starts the job there."""
    return [(value, LAUNCHD) for letter, value in _submit_options(args)[0] if letter in SUBMIT_LOGS and value]


def _debug_logs(args: List[str]) -> Written:
    """debug's --stdout and --stderr before its `--`: each with the word after it, unless that is another option.
    The folder they are read from is not known."""
    words = args[:args.index("--")] if "--" in args else args
    return [(path, None) for option, path in zip(words, words[1:]) if option in DEBUG_LOGS and not path.startswith("-")]


def _at_once(args: List[str], cwd: Optional[str]) -> Launched:
    """bsexec's and asuser's command: the words after its pid or uid."""
    return args[1:], cwd


WORDS = {"submit": _submitted, "bsexec": _at_once, "asuser": _at_once}
LOGS = {"submit": _submit_logs, "debug": _debug_logs}
