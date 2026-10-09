"""<status>.steps.json: the file the loop of a pass (review-status.py) keeps beside its status file, and the reviewing
card reads (passcard.py). {"log": the session's log it counts in, "starts": {step: tool calls when it began},
"shown": what the running lock shows now (shown()), "finished": the card's steps once the pass ended}. Written whole
or not at all: the dashboard reads it at each change."""
from __future__ import annotations

import json
import os
import sys
from typing import Any, Dict, List, Mapping, Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from reviews import actions  # noqa: E402

SUFFIX = ".steps.json"


def saved(status: str) -> Dict[str, Any]:
    """<status>.steps.json, {} without it or when it does not read (written while read, or not ours)."""
    try:
        with open(status + SUFFIX) as source:
            found = json.load(source)
        return found if isinstance(found, dict) else {}
    except (OSError, ValueError):
        return {}


def load_starts(status: str, transcript: Optional[str]) -> Dict[int, int]:
    """{step: tool calls when it began}, only when it belongs to this session's log (`transcript`): a new pass on the
    same PR reuses the pass folder, and its counts start again from 0. Seen: "working, -41 steps" when a new pass read
    the step starts the previous pass had saved."""
    try:
        with open(status + SUFFIX) as starts:
            kept = json.load(starts)
    except (OSError, ValueError):
        return {}
    if not isinstance(kept, dict) or "starts" not in kept or (transcript and kept.get("log") != transcript):
        return {}
    return {int(step): calls for step, calls in kept["starts"].items()}


def save_starts(status: str, transcript: Optional[str], starts: Mapping[int, int],
                shown: Optional[Mapping[str, Any]] = None, finished: Optional[Mapping[str, Any]] = None) -> None:
    """`shown`: {step, actions, counts, did} the running lock shows now; the dashboard's reviewing card reads it, so the
    page and the lock count the same. `finished`: the card's steps once the pass ended (steps.finished_card(), with
    "did": every row, actions.finished_did()), kept until the next pass on the PR (start-pass, self-start)."""
    try:                                    # whole or not at all: the dashboard reads it at each change
        with open(status + SUFFIX + ".tmp", "w") as out:
            json.dump(dict({"log": transcript, "starts": starts}, **({"shown": shown} if shown else {}),
                           **({"finished": finished} if finished else {})), out)
        os.replace(status + SUFFIX + ".tmp", status + SUFFIX)
    except OSError:
        pass


def shown(current: Optional[int], steps: Mapping[int, List[Any]]) -> Optional[Dict[str, Any]]:
    """What the running lock shows now, for the card: {step, actions (the running step's), counts, did}; None before
    the log says anything of the pass."""
    return {"step": current, "actions": len(steps.get(current, [])) if current is not None else 0,
            "counts": actions.counts(steps), "did": actions.card_did(steps)} if steps else None
