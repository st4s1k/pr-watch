"""How much a PR's own diff changed between two of its heads, for a head rebased or rewritten since: GitHub's compare
of the two heads then holds what the base branch gained too, so each head's own diff is read instead (GitHub's compare
of base...head: from their merge base), and the changed lines one of them has and the other has not are counted.
bin/selfrecheck.py's SHARE rule reads it; compared() is its one way to GitHub's compare.

Why: a rewrite was "not measured", so its pass stayed a recheck however much changed (trading PR 198: its one commit
went from 21 files, +353 -299, to 29 files, +41 -1200)."""
import sys
from collections import Counter

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import github  # noqa: E402

FILES = "[.files[]? | {name: .filename, patch: .patch, changes: .changes}]"


def compared(repo, base, head, jq):
    """GitHub's compare of base...head, read through `jq`; None when gh failed or said nothing."""
    try:
        return github.gh(repo["host"], "api", f"repos/{repo['repo']}/compare/{base}...{head}", "--jq", jq,
                          timeout=60)
    except RuntimeError:
        return None


def files(repo, base, head):
    """{file: {"patch", "changes"}} of the PR's diff at `head` against the branch `base`; None when gh failed.
    GitHub gives no patch for a binary or a very big file."""
    said = compared(repo, base, head, FILES)
    if not isinstance(said, list):
        return None
    return {item["name"]: item for item in said if isinstance(item, dict) and item.get("name")}


def changed(group):
    """(the changed lines of these files' patches, "+code" or "-code", counted; the changes of those with no patch).
    Hunk headers and context lines are left out."""
    lines, unread = Counter(), 0
    for file in group:
        if file.get("patch") is None:
            unread += int(file.get("changes") or 0)
        else:
            lines.update(line for line in file["patch"].splitlines() if line[:1] in ("+", "-"))
    return lines, unread


def apart(then, now):
    """How many changed lines differ between two groups of files: their patches' lines both ways, and for the files
    with no patch, whose lines cannot be compared, the difference of their changes."""
    (old, old_unread), (new, new_unread) = changed(then), changed(now)
    return sum((old - new).values()) + sum((new - old).values()) + abs(old_unread - new_unread)


def differ(then, now):
    """How many changed lines one diff has and the other has not (files() of each): file by file for a file in both,
    and the files in only one taken together, so a file renamed with the same lines counts none."""
    both = set(then) & set(now)
    pairs = [([then[name]], [now[name]]) for name in sorted(both)]
    pairs.append(([file for name, file in then.items() if name not in both],
                  [file for name, file in now.items() if name not in both]))
    return sum(apart(old, new) for old, new in pairs)


def measure(repo, base, then, now):
    """How many changed lines differ between the PR's diff at head `then` and at head `now`, both against the branch
    `base`; None when GitHub's compare of either did not answer."""
    old = files(repo, base, then)
    new = None if old is None else files(repo, base, now)
    return None if new is None else differ(old, new)
