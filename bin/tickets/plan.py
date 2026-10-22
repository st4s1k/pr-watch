"""plan.md, the plan PR Watch's own session writes in a ticket's folder (skills/pr-implement gives its shape), read
for the ticket's row and card: the lines "Repo:", "Why this repo:", "Also needs:" (a repo PR Watch does not watch),
"Tests not run here:" and "Not run by CI:" (the tests that ran neither here nor in CI: someone runs them first), then
one item per acceptance criterion, "- [planned|test written|done] <criterion>", with "  Test: <its test>" on the line
under it. "Also in: <repo>: <change>", one line per other watched repo the criteria need, starts PR Watch's own
session there (parts.py); "Merges first: <repo>" names the repo whose PR merges before the others'."""
from __future__ import annotations

import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

FILE = "plan.md"
STATUSES = ("planned", "test written", "done")         # a criterion's
LINES = {"Repo": "repo", "Why this repo": "why", "Also needs": "needs", "Tests not run here": "untested",
         "Not run by CI": "notByCi"}
ITEM = re.compile(r"- \[(" + "|".join(STATUSES) + r")\] (.+)")
TEST = re.compile(r"\s+Test: (.+)")
ALSO, FIRST = "Also in", "Merges first"                # a part in another watched repo; the repo that merges first


def criteria(number: int) -> str:
    """"1 criterion", "4 criteria"."""
    return "1 criterion" if number == 1 else f"{number} criteria"


def done_of(listed: list) -> str:
    """", 3 of 4 criteria" of read()'s criteria, "" for none."""
    done = sum(one["status"] == "done" for one in listed)
    return f", {done} of {criteria(len(listed))}" if listed else ""


def read(text: str) -> dict:
    """{"repo", "why", "needs", "untested", "notByCi": each line's text or None (the first of each counts), "also":
    [{"repo", "change"}] of each "Also in:" line, "first": the "Merges first:" repo or None, "criteria":
    [{"text", "test", "status"}]}. An item with a status not in STATUSES is no criterion; a criterion with no Test:
    line right under it has test None."""
    found: dict = {name: None for name in LINES.values()}
    criteria: list = []
    also: list = []
    first = None
    last = None                                        # the criterion on the line just above, for its Test: line
    for line in text.splitlines():
        line = line.rstrip()
        item, test = ITEM.fullmatch(line), TEST.fullmatch(line)
        name, _, value = line.partition(":")
        if item:
            last = {"text": item.group(2).strip(), "test": None, "status": item.group(1)}
            criteria.append(last)
            continue
        if test and last:
            last["test"] = test.group(1).strip()
        elif name == ALSO:
            repo, _, change = value.partition(":")
            if repo.strip() and change.strip():
                also.append({"repo": repo.strip(), "change": change.strip()})
        elif name == FIRST and value.strip() and first is None:
            first = value.strip()
        elif name in LINES and value.strip() and found[LINES[name]] is None:
            found[LINES[name]] = value.strip()
        last = None
    return {**found, "also": also, "first": first, "criteria": criteria}
