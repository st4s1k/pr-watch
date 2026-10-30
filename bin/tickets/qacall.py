"""QA's call at a merge (move.py): a ticket whose story's status comment says in its For QA part "Can QA test it: No"
goes to Closed when its PR merges, never to Ready to Test, whatever Settings › Jira moves' row says. The status comment
is the story's newest comment with a For QA part (a ticket with no parent is its own story); "Yes", "Partly" or no
For QA part keeps the row. The maintainer, 2026-10-27, of a ticket that changed test code only: "a ticket that QA
can't test should not go in ready for test", then "closed"."""
from __future__ import annotations

import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.host import Host  # noqa: E402
from tickets import jiracomments, read, search  # noqa: E402

POINTS = ("merge", "story")                            # the points a PR's merge reaches (movepoints.py)
CLOSED = "Closed"
SAID = "Closed: QA cannot test it"                     # the row's words once it moved
FOR_QA = "For QA"
CALL = re.compile(r"Can QA test it\W*(\w+)", re.IGNORECASE)


def story_of(state_dir: str, key: str) -> str:
    """The story whose status comment speaks for `key`: its parent for a subtask, else `key` itself."""
    data = read.kept(state_dir)
    row = next((one for one in [*(data.get("rows") or []), *(data.get("family") or [])] if one["key"] == key), {})
    return search.story(row) or key


def cannot_test(host: Host, site: str, state_dir: str, key: str) -> bool:
    """True when the status comment of `key`'s story says QA cannot test it. jira.Failed when Jira cannot be read."""
    for comment in jiracomments.comments(host, site, story_of(state_dir, key)):      # newest first
        text = search.flat_text(comment.get("body"))
        if FOR_QA in text:
            found = CALL.search(text.rsplit(FOR_QA, 1)[1])
            return bool(found) and found.group(1).lower() == "no"
    return False
