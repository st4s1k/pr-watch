"""What Auto-rebase (steps.py) says: its PR comment after a push, and the My PRs card's line for a result."""
from __future__ import annotations

import re
import sys
from typing import Any, Dict

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402


FILES = 5                                              # the files the comment names at most, then "and N more"


def code(text):
    """`text` as inline code, its fence longer than any run of backticks in it."""
    fence = "`" * (max((len(run) for run in re.findall(r"`+", text)), default=0) + 1)
    return f"{fence}{text}{fence}" if fence == "`" else f"{fence} {text} {fence}"


def main_moved(result):
    """Rebased on main: what it is on, the PR whose merge moved main when its subject says so, the heads."""
    after = f" after {result['after']}" if result.get("after") else ""
    return (f"Rebased on {result['base']} {result['main'][:7]}{after}: new head {result['newHead'][:7]} "
            f"(was {result['head'][:7]}).")


def parent_merged(result):
    """The PR it was built on merged: it moved onto main ("merged", never "rebased", for that PR)."""
    return f"#{result['parent']['number']} merged; rebased on {result['base']} {code(result['main'][:7])}."


def parent_moved(result):
    """The PR it is built on was rebased: it moved onto that one's new head, which sits on `on` of its base."""
    parent = result["parent"]
    now_on = parent["base"] + (f" {code(parent['on'][:7])}" if parent.get("on") else "")
    return f"Rebased on #{parent['number']} {code(result['main'][:7])}, which is now on {now_on}."


SAME_DIFF = "This PR's diff is unchanged."             # the words ticket-workflow's push note uses
NOTES = {None: (main_moved, "The changes are the same; only the base moved."),   # why it moved: (first line, unchanged)
         "merged": (parent_merged, SAME_DIFF), "moved": (parent_moved, SAME_DIFF)}


def note(result):
    """(its first line, the words for unchanged patches) by why the PR moved: result["parent"]["kind"], or None."""
    return NOTES[(result.get("parent") or {}).get("kind")]


def changes(result):
    """In plain words, whether the PR's own changes moved with the rebase."""
    if result["patches"]:
        return note(result)[1]
    if result["patches"] is None:
        return "The changes could not be compared with the ones before the rebase: worth a second look."
    files = result.get("changedFiles") or []
    if not files:
        return "The rebase changed the patches: worth a second look."
    named = ", ".join(code(name) for name in files[:FILES])
    more = f" and {len(files) - FILES} more" if len(files) > FILES else ""
    return f"The rebase changed the patches in {named}{more}: worth a second look."


def body(result, check):
    """The PR comment after a push: only what the PR's readers need (what it is on and why, the heads on main,
    whether the changes moved, the check when one ran); nothing about pr-watch or its settings."""
    lines = [note(result)[0](result), changes(result)]
    if check and result.get("check"):
        lines.append(f"{code(check)} {result['check']} after the rebase.")
    return "\n".join(lines)


def comment(host: Host, repo: Dict[str, Any], number: int, result: Dict[str, Any], check: str) -> None:
    host.github.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{number}/comments",
                   "-f", f"body={body(result, check)}")


def card_text(result):
    """The card's line: what it did, or why it skipped."""
    if result["state"] == "rebased":
        patches = {True: "patches unchanged", False: "patches changed", None: "patches not compared"}[result["patches"]]
        check = {"passed": "check passed", None: "no check"}.get(result.get("check"), result.get("check"))
        local = ", your local branch moved to it" if result.get("local") == "moved" else ""
        return f"rebased on {result['base']} {result['main'][:7]}, {patches}, {check}{local}"
    return result["text"]
