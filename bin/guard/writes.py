"""Where a simple command writes: its redirects' targets, and the paths the usual file commands change (a table: the
command, then how its words name what it writes). git is gitcall.py's. What a program does inside (a script,
python -c) is not seen: the guard reads plain commands, it is no sandbox."""
from __future__ import annotations

import os
import sys
from typing import Callable, Dict, List, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard.words import operands, short, values  # noqa: E402

DUPLICATES = (">&", "<&")                              # 2>&1, <&3: a stream, not a file
READS = ("<", "<<", "<<-", "<<<")                      # redirects that only read
HERE = "."                                             # the command's own folder (curl -O, wget)


def _remote(word):
    head = word.split("/", 1)[0]
    return ":" in head                                    # host:path, a copy to another machine


def _target(args):
    """cp, ln, install, rsync, scp: their -t folder, else their last word."""
    named = values(args, None, ("-t", "--target-directory"))
    if named:
        return named
    words = operands(args, ("-S", "--suffix", "-m", "--mode", "-o", "-g", "-e", "--rsh"))
    return [word for word in words[-1:] if not _remote(word)] if len(words) > 1 else []


def _sed(args):
    if not any(arg == "--in-place" or arg.startswith("--in-place=") or short(arg, "i") for arg in args):
        return []
    words = operands(args, ("-e", "--expression", "-f", "--file", "-l"))
    scripted = any(arg in ("-e", "--expression", "-f", "--file") or arg.startswith("--expression=") for arg in args)
    return words if scripted else words[1:]


def _perl(args):
    if not any(short(arg, "i") for arg in args):
        return []
    words = operands(args, ("-e", "-E", "-I", "-M", "-m"))
    return words if any(arg in ("-e", "-E") for arg in args) else words[1:]


def _find(args):
    if "-delete" not in args:
        return []
    starts = []
    for arg in args:
        if arg.startswith("-") or arg in ("(", "!"):
            break
        starts.append(arg)
    return starts or [HERE]


def _curl(args):
    named = values(args, "o", ("--output",)) + values(args, None, ("--output-dir",))
    whole = any(arg in ("--remote-name", "--remote-name-all") or short(arg, "O") for arg in args)
    return [word for word in named if word != "-"] + ([HERE] if whole else [])


def _wget(args):
    named = values(args, "O", ("--output-document",)) + values(args, "P", ("--directory-prefix",))
    return [word for word in named if word != "-"] or ([HERE] if named != ["-"] else [])


WRITERS: Dict[str, Callable[[List[str]], List[str]]] = {
    "tee": lambda args: operands(args),
    "touch": lambda args: operands(args, ("-r", "-t", "-d")),
    "mkdir": lambda args: operands(args, ("-m",)),
    "rm": operands, "rmdir": operands, "unlink": operands, "shred": operands,
    "truncate": lambda args: operands(args, ("-s", "-r")),
    "chmod": lambda args: operands(args)[1:], "chown": lambda args: operands(args)[1:],
    "chgrp": lambda args: operands(args)[1:],
    "cp": _target, "ln": _target, "install": _target, "rsync": _target, "scp": _target, "ditto": _target,
    "mv": lambda args: operands(args, ("-t", "--target-directory", "-S")) + values(args, None, ("-t",)),
    "sed": _sed, "gsed": _sed, "perl": _perl,
    "dd": lambda args: [arg[3:] for arg in args if arg.startswith("of=")],
    "find": _find, "curl": _curl, "wget": _wget,
}


def redirected(redirects: List[Tuple[str, str]]) -> List[str]:
    """The targets of a simple command's redirects that it writes (as written: paths.py resolves them)."""
    return [target for operator, target in redirects if operator not in READS
            and not (operator in DUPLICATES and (target.isdigit() or target == "-"))]


def written(words: List[str]) -> List[str]:
    """The words of one simple command that name a path it writes (as written: paths.py resolves them)."""
    program = os.path.basename(words[0]) if words else ""
    return WRITERS[program](words[1:]) if program in WRITERS else []
