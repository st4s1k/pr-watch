"""The checks a PR of yours never ran while GitHub blocks its merge (mergeStateStatus BLOCKED): those an open PR into
the same base of the same repo ran that this one lacks. A PR opened into a feature branch and moved to main later
never ran the checks every PR into main gets; a hand-started run of another workflow on its head does not count for
it. The card's Merge line names them, and its Checks line (bin/automerge/rules.py, dashboard/ui/ci/). The maintainer,
2026-10-13, on a card that said all its checks passed while GitHub blocked it: "now what's holding the merge?"."""
from __future__ import annotations

import sys
from typing import Any, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

BLOCKED = "BLOCKED"                                    # GitHub's mergeStateStatus when a rule of the repo holds it


def ran(rollup: Optional[List[Dict[str, Any]]]) -> Dict[Tuple[Optional[str], str], str]:
    """The checks on a head, as gh pr list's statusCheckRollup gives them: {(its workflow, its name): its name}, in
    their order. A check run's workflow is part of what it is: a deploy workflow's "test" is not CI's."""
    found: Dict[Tuple[Optional[str], str], str] = {}
    for item in rollup or []:
        name = str(item.get("context") or item.get("name") or "").strip()
        if name:
            found.setdefault((item.get("workflowName"), name), name)
    return found


def missing(pr: Dict[str, Any], listed: List[Dict[str, Any]], skip: str) -> List[str]:
    """The names of the checks the other open PRs into pr's base ran that pr never ran, each once, in the order they
    are listed; [] unless GitHub blocks pr. pr and listed as gh pr list gives them; skip: a check that is never CI
    (the repo's Stale main), in any case."""
    if pr.get("mergeStateStatus") != BLOCKED:
        return []
    own = ran(pr.get("statusCheckRollup"))
    names: Dict[Tuple[Optional[str], str], str] = {}
    for other in listed:
        if other.get("number") != pr.get("number") and other.get("baseRefName") == pr.get("baseRefName"):
            names.update({key: name for key, name in ran(other.get("statusCheckRollup")).items()
                          if key not in own and name.lower() != skip})
    return list(dict.fromkeys(names.values()))
