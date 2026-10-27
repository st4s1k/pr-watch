#!/usr/bin/python3
"""What a handed change lends the PR's sessions: a change that names `git rebase --onto <sha> <sha>` or `git
cherry-pick <sha>` lets the sessions run that command, and its --continue and --abort, in the PR's worktree. Written
into each session's file of what it is given after its launch (guard.ALLOW, read by the guard's hook at each call:
bin/guard/lent.py), so a session started before the hand holds the grant at once.

Why: on 2026-10-19 PR Watch handed Fixing #108 a rebase onto #107's new head, and the session, in don't-ask mode, was
refused `git rebase --onto`: a hand adds no grant. It read the hand as PR Watch's job and sat idle for an hour.
"""
import glob
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import devhands  # noqa: E402
import devstart  # noqa: E402
from core import files  # noqa: E402
from guard import api as guard  # noqa: E402
from handed import api as handed  # noqa: E402
from thread import api as thread  # noqa: E402
from health import api as health  # noqa: E402

SHA = r"[0-9a-f]{7,40}"
REBASE, PICK = re.compile(rf"git rebase --onto ({SHA}) ({SHA})\b"), re.compile(rf"git cherry-pick ({SHA})\b")
CONTINUING = (["git", "rebase", "--continue"], ["git", "rebase", "--abort"],
              ["git", "cherry-pick", "--continue"], ["git", "cherry-pick", "--abort"])


def wanted(what):
    """The commands the change `what` asks for, as words: each rebase and cherry-pick it names, then --continue and
    --abort of the kind it names."""
    found = [["git", "rebase", "--onto", *one] for one in REBASE.findall(what)] \
        + [["git", "cherry-pick", sha] for sha in PICK.findall(what)]
    kinds = {words[1] for words in found}
    return found + [words for words in CONTINUING if words[1] in kinds]


def grant_files(config, key):
    """Every session's file in devgrants/ and the one of each started session of the PR `key`."""
    mine = [devhands.grants_path(config, kept["session"]) for kept in devstart.read(config).values()
            if health.live(kept) is not False and kept.get("pr") == key and kept.get("session")]
    return list(dict.fromkeys([*glob.glob(os.path.join(config["state_dir"], devhands.GRANTS, "*.json")), *mine]))


def guard_base(config, repo_name, number, branch, base):
    """The grants files that name what a session may do (guard.grown()) learn `base`, the commit `branch` now sits
    on (None: the entry goes): every file in devgrants/ and the one of each started session of the PR."""
    for path in grant_files(config, thread.key_of(repo_name, number)):
        with files.locked(path):                       # two rebases at once each keep their branch's entry
            data = files.read_tables(path)
            bases = {name: sha for name, sha in data.get(guard.BASES, {}).items() if name != branch}
            files.write_json(path, {**data, guard.BASES: {**bases, **({branch: base} if base else {})}})


def grant(config, repo_name, number, what, branch=None):
    """The commands the change `what` names, lent in the PR's worktree to its sessions; how many. A rebase of the
    PR's `branch` drops the guard's base of that branch: the session's push of the rebased commit is built on the new
    one, and PR Watch's earlier rebase must not refuse it."""
    commands = wanted(what)
    key = thread.key_of(repo_name, number)
    if branch and any(words[1] == "rebase" for words in commands):
        guard_base(config, repo_name, number, branch, None)
    for path in grant_files(config, key) if commands else []:
        lend(config, path, repo_name, number, commands)
    return len(commands)


def lend(config, path, repo_name, number, commands):
    """`commands` added to the PR's entry of the grants file `path` (guard.ALLOW), the ones it holds kept."""
    key = thread.key_of(repo_name, number)
    with files.locked(path):
        data = files.read_tables(path)
        kept = (data.get(guard.ALLOW) or {}).get(key) or {}
        more = [*(kept.get("commands") or []), *commands]
        unique = [words for i, words in enumerate(more) if words not in more[:i]]
        folder = devhands.worktree_path(config, repo_name, number)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        files.write_json(path, {**data, guard.ALLOW: {**(data.get(guard.ALLOW) or {}),
                                                      key: {"folder": folder, "commands": unique}}})


def lend_open(config, repo_name, number, session):
    """What the PR's open hands lend, put into the grants file of `session`, a session of the PR started after them
    (they wrote only the files that existed at their hand): how many commands. A done or closed hand lends nothing.

    Why: on 2026-10-20 PR Watch handed #110 a rebase, then Auto-fix started a new session whose file never held it:
    the rebase was refused and the session stopped."""
    commands = [words for change in handed.of(config["state_dir"], repo_name, number).values()
                if not change.get("done") and not change.get("closed") for words in wanted(change.get("what") or "")]
    if commands:
        lend(config, devhands.grants_path(config, session), repo_name, number, commands)
    return len(commands)
