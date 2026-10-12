"""pr-watch's own clone of a repo (<state_dir>/checkouts/<repo>, the one its passes use; never your folder), where
Auto-rebase, Rebase now, the compare of a rebase of yours (samepatches.py) and the conflict check work: made the first
time (gh repo clone, without file contents until they are read) and fetched; the fetch moves only origin's branches.
Nothing is checked out or trusted here: a pass's start does that (bin/background.py's checkout(), the same folder)."""
from __future__ import annotations

import os
import shutil
import sys
from typing import Any, Dict, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.host import Host  # noqa: E402


def clone(host: Host, config: Dict[str, Any], repo: Dict[str, Any]) -> str:
    """The clone's folder, made the first time and fetched now."""
    where = os.path.join(config["state_dir"], "checkouts", repo["name"])
    if not os.path.exists(os.path.join(where, ".git")):
        shutil.rmtree(where, ignore_errors=True)       # a clone that broke off halfway
        os.makedirs(os.path.dirname(where), exist_ok=True)
        host.github.gh_text(repo["host"], "repo", "clone", repo["repo"], where, "--", "--filter=blob:none", "--quiet",
                            timeout=600)
    git.ask_origin(where, git.fetchable(where), "fetch", "--quiet", "origin")
    return where


def fetched(where: str, *shas: str) -> bool:
    """True when the clone has these commits, those it lacked fetched by their sha as refs.py fetches (one pushed
    over since the clone's last fetch); False when origin no longer gives one."""
    if not all(git.has(where, sha) for sha in shas):
        try:
            git.ask_origin(where, git.fetchable(where), *git.FETCH, *shas)
        except RuntimeError:
            return False
    return all(git.has(where, sha) for sha in shas)


def holding(host: Host, config: Dict[str, Any], repo: Dict[str, Any], *shas: str) -> str:
    """The clone, fetched now, its login at hand (git.AUTH), when it has these commits (fetched()); "" when GitHub, the
    fetch or git fails, or origin no longer gives one."""
    try:
        where = clone(host, config, repo)
    except Exception:                                  # GitHub, the clone or the fetch failed: nothing to read
        return ""
    git.use(where, repo)
    return where if fetched(where, *shas) else ""


def prepare(host: Host, config: Dict[str, Any], repo: Dict[str, Any], base: str) -> Tuple[str, str]:
    """(the clone, fetched, its push credential at hand (git.AUTH); the sha of origin/<base> there)."""
    where = clone(host, config, repo)
    git.use(where, repo)
    return where, git.must(where, "rev-parse", f"refs/remotes/origin/{base}")


def default_branch(host: Host, repo: Dict[str, Any]) -> str:
    """The repo's default branch, as GitHub names it (main when it does not say)."""
    return host.github.gh_text(repo["host"], "api", f"repos/{repo['repo']}", "--jq", ".default_branch") or "main"
