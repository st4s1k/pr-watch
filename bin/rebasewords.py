"""What Auto-rebase (bin/rebase.py) says: its PR comment after a push, and the My PRs card's line for a result."""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402


FILES = 5                                              # the files the comment names at most, then "and N more"


def code(text):
    """`text` as inline code, its fence longer than any run of backticks in it."""
    fence = "`" * (max((len(run) for run in re.findall(r"`+", text)), default=0) + 1)
    return f"{fence}{text}{fence}" if fence == "`" else f"{fence} {text} {fence}"


def changes(result):
    """In plain words, whether the PR's own changes moved with the rebase."""
    if result["patches"]:
        return "The changes are the same; only the base moved."
    if result["patches"] is None:
        return "The changes could not be compared with the ones before the rebase: worth a second look."
    files = result.get("changedFiles") or []
    if not files:
        return "The rebase changed the patches: worth a second look."
    named = ", ".join(code(name) for name in files[:FILES])
    more = f" and {len(files) - FILES} more" if len(files) > FILES else ""
    return f"The rebase changed the patches in {named}{more}: worth a second look."


def after_rebase(number, base):
    """Why a PR built on another of yours moved: that one was rebased."""
    return f"#{number} was rebased on {base}"


def body(result, check):
    """The PR comment after a push: only what the PR's readers need (what it is on and why, the heads, whether the
    changes moved, the check when one ran); nothing about pr-watch or its settings."""
    lines = [f"Rebased on {result['base']} {result['main'][:7]}"
             + (f" after {result['after']}" if result.get("after") else "")
             + f": new head {result['newHead'][:7]} (was {result['head'][:7]}).",
             changes(result)]
    if check and result.get("check"):
        lines.append(f"{code(check)} {result['check']} after the rebase.")
    return "\n".join(lines)


def comment(repo, number, result, check):
    prwatch.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{number}/comments",
               "-f", f"body={body(result, check)}")


def card_text(result):
    """The card's line: what it did, or why it skipped."""
    if result["state"] == "rebased":
        patches = {True: "patches unchanged", False: "patches changed", None: "patches not compared"}[result["patches"]]
        check = {"passed": "check passed", None: "no check"}.get(result.get("check"), result.get("check"))
        local = ", your local branch moved to it" if result.get("local") == "moved" else ""
        return f"rebased on {result['base']} {result['main'][:7]}, {patches}, {check}{local}"
    return result["text"]
