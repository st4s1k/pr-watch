"""Where PR Watch's own session may push: only its own branch, only on origin, overwriting only with
--force-with-lease, never deleting a branch (a deleted PR branch closes its PR). Its own branch: one the limits name
(the own fixer's: the PR's branch), or one with a key of the limits in its name (the implementing session's new
branch: the claim makes sure nobody else has one). A branch PR Watch rebased (the limits' "bases": branch → the commit
it sits on) takes only a push built on that commit: its session's lease would pass, as origin has the new head
already, and undo the rebase."""
from __future__ import annotations

import re
import sys
from typing import Dict, List, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import commands  # noqa: E402
from guard import gitcall, paths  # noqa: E402
from guard.words import short  # noqa: E402

GUARD = paths.GUARD
VALUED = ("-o", "--push-option", "--receive-pack", "--exec", "--repo")
EVERY = ("--all", "--mirror", "--tags", "--branches")
LEASE = f"{GUARD}: overwrite a branch only with --force-with-lease: drop --force, -f and the + before a branch."
DELETES = f"{GUARD}: this session never deletes a branch on GitHub."
UNNAMED = f"{GUARD}: name the branch you push to: git push origin HEAD:<your branch>."
BEHIND = (f"{GUARD}: pr-watch rebased {{branch}} onto {{base}}; this push is built on an older base and would undo "
          "it. Work on the new head: pr-watch moves your worktree there and tells you.")


def refusal(git: gitcall.Git, limits: Dict) -> str:
    """Why a git push goes where this session may not push, "" when it may (or it is no push)."""
    if git.sub != "push":
        return ""
    flags, plain, remote = _words(git.args)
    remote = remote if remote is not None else plain[0] if plain else "origin"
    if remote != "origin":
        return f"{GUARD}: push only to origin, not to {remote}."
    if flags & set(EVERY):
        return f"{GUARD}: push one branch by name, your own: no {', '.join(sorted(flags & set(EVERY)))}."
    specs = plain[1:] or ["HEAD"]
    if "force" in flags or any(spec.startswith("+") for spec in specs):
        return LEASE
    if "delete" in flags or any(spec.startswith(":") for spec in specs):
        return DELETES
    for spec in specs:
        target = _target(spec, git.folder)
        if target is None:
            return UNNAMED
        if not own(target, limits):
            return f"{GUARD}: this session pushes only to {owned(limits)}, not to {target}."
        base = (limits.get("bases") or {}).get(target)
        if base and not built_on(base, spec, git.folder):
            return BEHIND.format(branch=target, base=base[:7])
    return ""


def built_on(base: str, spec: str, folder: Optional[str]) -> bool:
    """What `spec` pushes has the commit `base` in its history. A base the folder does not know at all (git says 128:
    another repo's branch of the same name) is no reason to refuse."""
    source = spec.lstrip("+").split(":", 1)[0] or "HEAD"
    done = commands.outside(["git", "-C", folder or ".", "merge-base", "--is-ancestor", base, source], timeout=10)
    return done.returncode != 1


def own(branch: str, limits: Dict) -> bool:
    """`branch` is the session's own."""
    return branch in limits.get("branches", ()) or any(_has_key(branch, key) for key in limits.get("keys", ()))


def owned(limits: Dict) -> str:
    """Its own branches, in words."""
    keyed = [f"a branch with {key} in its name" for key in limits.get("keys", ())]
    return " or ".join(list(limits.get("branches", ())) + keyed) or "no branch"


def _has_key(branch, key):
    return bool(re.search(r"(?<![A-Za-z0-9])" + re.escape(key) + r"(?![0-9])", branch, re.I))


def _words(args: List[str]):
    """({"force", "delete"} and the --all-like flags given, the plain words: remote and refspecs, the --repo remote
    or None)."""
    flags, plain, remote, i = set(), [], None, 0
    while i < len(args):
        arg, given = args[i], None
        name = arg
        if arg.startswith("--") and "=" in arg:
            name, given = arg.split("=", 1)
        if arg == "--":
            plain.extend(args[i + 1:])
            break
        if name in VALUED and given is None and i + 1 < len(args):
            given, i = args[i + 1], i + 1
        if name == "--repo":
            remote = given
        elif name in EVERY:
            flags.add(name)
        elif name == "--force" or short(arg, "f"):
            flags.add("force")
        elif name == "--delete" or short(arg, "d"):
            flags.add("delete")
        elif not arg.startswith("-"):
            plain.append(arg)
        i += 1
    return flags, plain, remote


def _target(spec: str, folder: Optional[str]) -> Optional[str]:
    """The branch a refspec pushes to (HEAD: the one `folder` is on); None when not known."""
    target = spec.lstrip("+").split(":", 1)[-1]
    if target in ("HEAD", "@"):
        target = gitcall.branch(folder)
    if target.startswith("refs/heads/"):
        target = target[len("refs/heads/"):]
    return target if target and "$" not in target else None
