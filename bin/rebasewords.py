"""What Auto-rebase (bin/rebase.py) says: its PR comment after a push, and the My PRs card's line for a result."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
import prwatch  # noqa: E402


def comment(repo, number, result, check):
    lines = [f"Rebased on {result['base']} {result['main'][:7]}"
             + (f" after {result['after']} merged" if result.get("after") else "")
             + f": new head {result['newHead'][:7]} (was {result['head'][:7]}).",
             {True: "Patches unchanged (git range-diff).", False: "Patches changed in the rebase (git range-diff).",
              None: "Patches: git range-diff could not tell."}[result["patches"]],
             f"Check `{check}`: passed." if check else "No check command set for this repo.",
             "", "_Auto-rebase by pr-watch, for the PR's author._"]
    prwatch.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{number}/comments",
               "-f", f"body={chr(10).join(lines)}")


def card_text(result):
    """The card's line: what it did, or why it skipped."""
    if result["state"] == "rebased":
        patches = {True: "patches unchanged", False: "patches changed", None: "patches not compared"}[result["patches"]]
        check = {"passed": "check passed", None: "no check"}.get(result.get("check"), result.get("check"))
        local = ", your local branch moved to it" if result.get("local") == "moved" else ""
        return f"rebased on {result['base']} {result['main'][:7]}, {patches}, {check}{local}"
    return result["text"]
