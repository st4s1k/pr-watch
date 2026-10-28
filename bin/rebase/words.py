"""What Auto-rebase (steps.py) says: its PR comment after a push, the My PRs card's line for a result, and the one
line for the PR's ticket's session (session_line(): bin/rebasetell.py tells it)."""
from __future__ import annotations

import re
import sys
from typing import Any, Dict, Optional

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


def parent_fixed(result):
    """PR Watch's own fix session pushed the PR it is built on: it moved onto that one's new head."""
    return f"Rebased on #{result['parent']['number']}'s new head {code(result['main'][:7])}."


SAME_DIFF = "This PR's diff is unchanged."             # the words ticket-workflow's push note uses
NOTES = {None: (main_moved, "The changes are the same; only the base moved."),   # why it moved: (first line, unchanged)
         "merged": (parent_merged, SAME_DIFF), "moved": (parent_moved, SAME_DIFF), "fixed": (parent_fixed, SAME_DIFF)}
STACKED = ("moved", "fixed")                           # on a PR of yours that pr-watch or its fix session pushed


def conflict_text(base, main, files, parent=None):
    """A skip's words for a conflict: with the base branch, or with the new head of the PR it is built on."""
    named, under = ", ".join(files[:FILES]), parent or {}
    if under.get("kind") in STACKED:
        return f"conflicts with #{under['number']}'s new head {main[:7]}: {named}"
    return f"conflicts with {base} in {named}"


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


PATCHES = {True: "patches unchanged", False: "patches changed", None: "patches not compared"}   # result["patches"]
LOCAL = ", your local branch moved to it"              # after a push your own checkout's branch followed
YOURS = "yours to do"                                  # a skip: tried again only once main or the branch moves
AGAIN = {"lease": "pr-watch tries again at its next check"}   # with Auto-rebase on: the branch's new head is tried


def local(result):
    return LOCAL if result.get("local") == "moved" else ""


def card_text(result):
    """The card's line: what it did, or why it skipped."""
    if result["state"] == "rebased":
        check = {"passed": "check passed", None: "no check"}.get(result.get("check"), result.get("check"))
        return f"rebased on {result['base']} {result['main'][:7]}, {PATCHES[result['patches']]}, {check}{local(result)}"
    return result["text"]


# ---------- the line for the PR's ticket's session ----------

def onto_main(result):
    return f"rebased onto {result['base']} {result['main'][:7]}"


def onto_merged(result):
    return f"#{result['parent']['number']} merged: base set to {result['base']}, rebased onto {result['main'][:7]}"


def onto_parent(result):
    parent = result["parent"]
    on = f" {parent['on'][:7]}" if parent.get("on") else ""
    return f"rebased onto #{parent['number']} {result['main'][:7]}, which is now on {parent['base']}{on}"


def onto_fixed(result):
    return f"rebased onto #{result['parent']['number']}'s new head {result['main'][:7]}"


# why it moved: result["parent"]["kind"]
ONTO = {None: onto_main, "merged": onto_merged, "moved": onto_parent, "fixed": onto_fixed}


def session_patches(result):
    """Whether the PR's own changes moved (the files whose patches changed), and that its private review reads them
    (bin/myprs/selfcarry.py's "rebased")."""
    files, same = result.get("changedFiles") or [], result.get("patches")
    said = f"{PATCHES[False]} in {', '.join(files)}" if same is False and files else PATCHES[same]
    return said + (": the review reads them" if result.get("review") == "rebased" else "")


def pushed_line(result):
    return (f"{ONTO[(result.get('parent') or {}).get('kind')](result)}, new head {result['newHead'][:7]}, "
            f"{session_patches(result)}{local(result)}")


def skipped_line(result, again):
    return f"{result['text']}, {AGAIN.get(result.get('why'), YOURS) if again else YOURS}"


def based_line(result):
    """Only its base set after the PR below merged: it was on main already."""
    parent = result.get("parent") or {}
    return f"#{parent['number']} merged: base set to {result['base']}, on it already" \
        if parent.get("kind") == "merged" else None


def session_line(result: Dict[str, Any], again: bool) -> Optional[str]:
    """The line for the PR's ticket's session of a result (results.py's), or None: nothing to say. A push says what
    it moved onto, the new head and the patches; a skip why and whose it is; a base set alone that the PR below
    merged. again: Auto-rebase is on, so a push made meanwhile is tried again at its next check."""
    lines = {"rebased": pushed_line, "skipped": lambda found: skipped_line(found, again), "current": based_line}
    say = lines.get(result.get("state", ""))
    return say(result) if say else None
