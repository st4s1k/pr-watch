"""A git command's parts: the folder it runs in (-C, --work-tree, --git-dir, else the command's folder), its subcommand
and that subcommand's words; whether it only reads that folder (a table: a subcommand, then when it only reads);
the folders clone and worktree add make; and the branch a folder is on. The guard reads them for a push
(pushes.py) and for git in a folder that is not the session's (bashcall.py)."""
from __future__ import annotations

import os
import sys
from typing import Callable, Dict, List, NamedTuple, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands  # noqa: E402
from guard import paths  # noqa: E402
from guard.words import operands  # noqa: E402

VALUED = {"-C", "-c", "--git-dir", "--work-tree", "--namespace", "--exec-path", "--super-prefix", "--config-env"}
READS = {"status", "log", "show", "diff", "rev-parse", "rev-list", "ls-files", "ls-tree", "ls-remote", "cat-file",
         "grep", "blame", "annotate", "describe", "shortlog", "show-ref", "for-each-ref", "name-rev", "merge-base",
         "help", "version", "var", "check-ignore", "check-attr", "whatchanged", "range-diff", "cherry",
         "count-objects", "diff-tree", "diff-files", "diff-index", "show-branch", "verify-commit", "verify-tag", ""}
BRANCH_CHANGES = {"-d", "-D", "-m", "-M", "-c", "-C", "-f", "-u", "--delete", "--move", "--copy", "--force",
                  "--set-upstream-to", "--unset-upstream", "--edit-description"}
LISTING = ("--contains", "--merged", "--no-merged", "--points-at", "--sort", "--format")   # they take a word
READS_WHEN: Dict[str, Callable[[List[str]], bool]] = {   # a subcommand that reads with these words, changes without
    "branch": lambda args: not operands(args, LISTING) and not any(arg.split("=", 1)[0] in BRANCH_CHANGES
                                                                   for arg in args),
    "tag": lambda args: not operands(args, LISTING) or any(arg in ("-l", "--list") for arg in args),
    "config": lambda args: any(arg in ("--get", "--get-all", "--get-regexp", "--list", "-l") for arg in args),
    "remote": lambda args: not args or args[0] in ("-v", "--verbose", "get-url", "show"),
    "stash": lambda args: args[:1] in (["list"], ["show"]),
    "worktree": lambda args: args[:1] == ["list"],
}
CLONE_VALUED = ("-b", "--branch", "-o", "--origin", "--depth", "--reference", "-c", "--config", "--filter", "-u",
                "--upload-pack", "--separate-git-dir", "-j", "--jobs")


class Git(NamedTuple):
    folder: Optional[str]                                # None: a folder that cannot be known
    sub: str                                             # "" for git alone
    args: List[str]


def parts(args: List[str], cwd: Optional[str], names: Dict[str, str]) -> Git:
    """`args`: the words after `git`."""
    folder, i = cwd, 0
    while i < len(args) and args[i].startswith("-"):
        option, value = args[i], None
        if "=" in option and option.split("=", 1)[0] in VALUED:
            option, value = option.split("=", 1)
        elif option in VALUED and i + 1 < len(args):
            value, i = args[i + 1], i + 1
        if option in ("-C", "--work-tree", "--git-dir") and value is not None:
            folder = paths.resolve(value, folder, names)
        i += 1
    return Git(folder, args[i] if i < len(args) else "", args[i + 1:])


def changes_folder(git: Git) -> bool:
    """It changes the folder it runs in: it does more than read there (clone only makes a new one)."""
    if git.sub in READS or git.sub == "clone":
        return False
    reads = READS_WHEN.get(git.sub)
    return not (reads and reads(git.args))


def made(git: Git) -> List[str]:
    """The folders it makes, as written: clone's and worktree add's."""
    if git.sub == "clone":
        words = operands(git.args, CLONE_VALUED)
        return words[1:2] or [os.path.basename(words[0].rstrip("/")).rsplit(".git", 1)[0]] if words else []
    if git.sub == "worktree" and git.args[:1] == ["add"]:
        return operands(git.args[1:], ("-b", "-B", "--reason"))[:1]
    return []


def branch(folder: Optional[str]) -> str:
    """The branch `folder` is on; "" when none (no folder, no repo, a detached head)."""
    if not folder:
        return ""
    done = commands.outside(["git", "-C", folder, "symbolic-ref", "--quiet", "--short", "HEAD"], timeout=10)
    return done.stdout.strip() if done.returncode == 0 else ""
