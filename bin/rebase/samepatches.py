"""Whether a push to a PR of yours only rebased it (your own rebase by hand, or anyone's): git range-diff finds its
commits at the new head with the patches they had at the head its private review read, no merge commit in either
range. The top moves that review to the new head then, as after pr-watch's own Auto-rebase (bin/selfcarry.py:
carried()), and the watcher queues no pass. Changed patches, a merge commit, or anything it cannot read: a push as
always.

Compared in pr-watch's own clone (clone.prepare(), never your checkout): the review's commits are those from where its
head left the base it read (`read_base`, kept by self-start: a PR built on another one whose branch was pushed over
since), else from where it leaves the PR's base branch now; the push's, from where it leaves that branch. A push that
only adds commits is no rebase: no range-diff."""
from __future__ import annotations

import sys
from typing import Any, Dict, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import git  # noqa: E402
from core.host import Host  # noqa: E402
from rebase import clone, rangediff  # noqa: E402


def same_patches(host: Host, config: Dict[str, Any], repo: Dict[str, Any], number: int, old: str,
                 read_base: Optional[str], head: str) -> Optional[Tuple[str, str, str]]:
    """(pr-watch's clone, the PR's base branch, the commit of it `head` sits on) when the PR's commits at `head` have
    the patches they had at `old` (`read_base`: the base's commit the review read, or None), else None. Raises when
    GitHub, the fetch or git fails."""
    base = host.github.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json", "baseRefName",
                          timeout=60)["baseRefName"]
    where, tip = clone.prepare(host, config, repo, base)
    if not fetched(where, old, head) or not git.run(where, "merge-base", "--is-ancestor", old, head)[0]:
        return None                                    # gone, or a push that only adds commits: no rebase
    new_base = git.must(where, "merge-base", head, tip)
    old_base = git.must(where, "merge-base", old, read_base if read_base and fetched(where, read_base)
                        else new_base)
    if rangediff.merges(git.run, where, old_base, old) is not False or \
            rangediff.merges(git.run, where, new_base, head) is not False:
        return None
    same, _ = rangediff.compare(git.run, where, old_base, old, new_base, head)
    return (where, base, new_base) if same else None


def fetched(where, *shas):
    """True when the clone has these commits, those it lacked fetched by their sha as refs.py fetches (one pushed
    over since the clone's last fetch); False when origin no longer gives one."""
    if not all(git.has(where, sha) for sha in shas):
        try:
            git.ask_origin(where, git.fetchable(where), *git.FETCH, *shas)
        except RuntimeError:
            return False
    return all(git.has(where, sha) for sha in shas)
