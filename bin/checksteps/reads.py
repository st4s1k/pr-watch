"""The read step's words: what GitHub gave for each repo, from the cards the check wrote."""
import sys
from typing import Any, Dict, List, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from checksteps.changes import line  # noqa: E402
from checksteps.steps import seconds  # noqa: E402


def of(cards: Dict[str, Any], errors: Dict[str, Any]) -> Tuple[str, List[Dict[str, Any]]]:
    """("4 repos, 23 PRs", one line per repo): "api: 5 PRs · 3 s" (its read's seconds), amber "web: failed: why" for a
    repo that failed. cards: {repo name: cards read this check}; errors: {repo name: what failed}."""
    lines, count = [], 0
    for name in sorted(set(cards) | {name for name, why in errors.items() if why}):
        if errors.get(name):
            lines.append(line(f"{name}: failed: {errors[name]}", True))
            continue
        found = cards[name]
        total = len(found.get("prs") or []) + len(found.get("mine") or [])
        count += total
        lines.append(line(f"{name}: {total} PR{'' if total == 1 else 's'} · "
                          f"{seconds(found.get('readFrom'), found.get('fetchedAt') or '')} s"))
    return f"{len(lines)} repo{'' if len(lines) == 1 else 's'}, {count} PRs", lines
