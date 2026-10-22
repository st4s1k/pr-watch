"""The private review's verdict on each decision of the PR's story (bin/tickets/decisions.py), its findings file's
"decisions": [{"id", "verdict", "says", "link"}]. The rule (the maintainer, 2026-10-19), for the ticket, Jira, the
architecture and the decisions, each with its date: when they agree, nothing to do ("agree"). They disagree: the newest
wins. A decision newer than the architecture is a doc lag ("doc lag"): the PR follows the decision and stays ready,
with a heads-up "architecture not yet updated for X". An architecture change newer than a decision and against it
("against"): not ready, and a question for the architect (decisions.against()), settled by its answer."""
from __future__ import annotations

from typing import Any, Dict, List, Optional

VERDICTS = ("agree", "doc lag", "against")
KEY = "decisions"                                      # the findings file's and the record's
HEADS_UP = "architecture not yet updated for {says}"
LONGEST = 300                                          # characters of a verdict's "says" and "link"


def checked(items: Any) -> List[Dict[str, str]]:
    """The verdicts of a findings file as kept: each with its decision's id and one of VERDICTS; the rest left out."""
    return [{"id": str(one["id"])[:20], "verdict": one["verdict"], "says": str(one.get("says") or "")[:LONGEST],
             "link": str(one.get("link") or "")[:LONGEST]}
            for one in items if isinstance(one, dict) and one.get("id") and one.get("verdict") in VERDICTS] \
        if isinstance(items, list) else []


def fields(old: Dict[str, Any], draft: Dict[str, Any], same: bool) -> Dict[str, Any]:
    """The record's KEY after a pass: this pass's verdicts, else the earlier ones of the same ticket."""
    found = checked(draft.get(KEY)) if KEY in draft else (old.get(KEY) if same else None)
    return {KEY: found} if found else {}


def against(record: Optional[Dict[str, Any]]) -> List[Dict[str, str]]:
    return [one for one in (record or {}).get(KEY) or [] if one.get("verdict") == "against"]


def lags(record: Optional[Dict[str, Any]]) -> List[str]:
    """A heads-up line per decision newer than the architecture."""
    return [HEADS_UP.format(says=one.get("says") or one.get("id")) for one in (record or {}).get(KEY) or []
            if one.get("verdict") == "doc lag"]
