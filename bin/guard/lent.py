"""What PR Watch lends a running session after its launch, beyond its launch's permission list (fixed in the
session's flags, which never grow): a rebase or a cherry-pick a hand names, in the PR's worktree (bin/handgrants.py),
and a word of pr-watch-ctl.sh a release gave it (limits' ctl_words, grown). The hook says such a command allowed
(api.py: allowed()); the guard's own checks ran before. Only a plain command is lent: one with a pipe, a
substitution or a second command is left to the launch's list."""
from __future__ import annotations

import os
import re
import shlex
import subprocess
import sys
from typing import Dict, List, Sequence

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from guard import ctlcall  # noqa: E402

ALLOW = "allow"                                        # the `more` file's entry of {PR: {"folder", "commands"}}
LENT = "lent"                                          # grown limits' [{"folder", "words"}]
CTL = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), ctlcall.CTL)
UNSAFE = set(";&|<>`$()\n\\")
SHA = re.compile(r"[0-9a-f]{7,40}")                   # a commit id, short or full


def commands(given: object) -> List[Dict]:
    """[{"folder", "words"}] of the entries of the `more` file's ALLOW ({PR: {"folder", "commands": [[word]]}})."""
    found: List[Dict] = []
    for entry in (given.values() if isinstance(given, dict) else []):
        for words in (entry.get("commands") or []) if isinstance(entry, dict) else []:
            if entry.get("folder") and isinstance(words, list):
                found.append({"folder": str(entry["folder"]), "words": [str(word) for word in words]})
    return found


def allows(command: str, cwd: str, limits: Dict) -> bool:
    """True when `command`, run in `cwd`, is lent: pr-watch-ctl.sh with a word of the grown ctl_words, or git with
    the words of a lent command in its folder."""
    if not command.strip() or UNSAFE & set(command):
        return False
    try:
        words = shlex.split(command)
    except ValueError:
        return False
    if os.path.realpath(words[0]) == os.path.realpath(CTL):
        return len(words) > 1 and words[1] in (limits.get("ctl_words") or [])
    folder, rest = _git_folder(words, cwd)
    return folder is not None and any(_same(one["words"], rest, folder) and _inside(folder, one["folder"])
                                      for one in limits.get(LENT) or [])


def _same(lent_words: Sequence[str], asked: Sequence[str], folder: str) -> bool:
    """True when `asked` is the lent words, each commit id of them matched by prefix (7 characters or more), and,
    for a lent rebase, with the folder's own branch as one more word at its end."""
    if lent_words[:2] == ["git", "rebase"] and len(asked) == len(lent_words) + 1:
        if asked[-1] != _branch(folder):
            return False
        asked = asked[:-1]
    return len(asked) == len(lent_words) and all(_word(given, word) for given, word in zip(lent_words, asked))


def _word(lent_word: str, asked: str) -> bool:
    if SHA.fullmatch(lent_word) and SHA.fullmatch(asked):
        return lent_word.startswith(asked) or asked.startswith(lent_word)
    return lent_word == asked


def _branch(folder: str) -> str:
    """The branch the folder has checked out ("" when none)."""
    done = subprocess.run(["git", "-C", folder, "symbolic-ref", "--short", "-q", "HEAD"], capture_output=True, text=True)
    return done.stdout.strip()


def _git_folder(words: Sequence[str], cwd: str):
    """(the folder a git command runs in, its words without a -C folder), or (None, []) for another command."""
    if words[0] != "git":
        return None, []
    if len(words) > 2 and words[1] == "-C":
        return os.path.join(cwd, words[2]), ["git", *words[3:]]
    return cwd, list(words)


def _inside(folder: str, parent: str) -> bool:
    folder, parent = os.path.realpath(folder), os.path.realpath(parent)
    return folder == parent or folder.startswith(parent + os.sep)
