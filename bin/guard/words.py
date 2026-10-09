"""A command's words, as its options and operands: the words that are no option, an option's values in each of its
spellings (-o X, -oX, -sSo X, --output X, --output=X), and whether a short option is in a cluster (-uf has f). Every
rule reads commands through these, the same way."""
from __future__ import annotations

import sys
from typing import List, Optional, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed


def operands(args: Sequence[str], valued: Sequence[str] = ()) -> List[str]:
    """The words that are no option (all of them after `--`); an option in `valued` takes the next word. An empty
    word (sed -i '') and `-` (stdin or stdout) are none."""
    found, skip, ended = [], False, False
    for arg in args:
        if skip:
            skip = False
        elif ended or not arg.startswith("-") or arg == "-":
            found.append(arg)
        elif arg == "--":
            ended = True
        else:
            skip = arg in valued
    return [arg for arg in found if arg and arg != "-"]


def short(arg: str, letter: str) -> bool:
    """`arg` is a cluster of short options with `letter` in it: -f, -uf, -pi."""
    return arg.startswith("-") and not arg.startswith("--") and letter in arg[1:]


def values(args: Sequence[str], letter: Optional[str], names: Sequence[str]) -> List[str]:
    """The values of an option: its short `letter` (the rest of its cluster, or the next word when it ends one) and
    its long `names` (the next word, or after `=`)."""
    found = []
    for i, arg in enumerate(args):
        follows = args[i + 1] if i + 1 < len(args) else None
        if arg in names and follows is not None:
            found.append(follows)
        elif "=" in arg and arg.split("=", 1)[0] in names:
            found.append(arg.split("=", 1)[1])
        elif letter and short(arg, letter):
            rest = arg[arg.index(letter, 1) + 1:]
            if rest:
                found.append(rest)
            elif follows is not None:
                found.append(follows)
    return found


def skip_options(args: Sequence[str], valued: Sequence[str]) -> List[str]:
    """The words from the first that is no option: `nice -n 5 git push` is `git push` (-n takes a word)."""
    i = 0
    while i < len(args) and args[i].startswith("-"):
        i += 2 if args[i] in valued else 1
    return list(args[i:])
