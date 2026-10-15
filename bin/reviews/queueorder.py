"""The queue's order (queue.json, queue.py): two queues, the passes on other people's PRs and your private reviews,
each in its own order: the ones asked for with Review now first, then the ones you placed (the dashboard's drag:
reorder()), then the ones that waited auto_review.max_wait or longer, then the smallest; a short pass after the full
reviews. Go first sends a PR in line to the front (hurry())."""
from __future__ import annotations

import sys
from datetime import datetime
from typing import Any, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core.files import locked, write_json  # noqa: E402
from core.log import log_action  # noqa: E402
from reviews import records  # noqa: E402
from reviews.ready import stamp  # noqa: E402
from reviews.top import Top  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402


def in_order(top: Top, entries: Iterable[Dict[str, Any]], config: Optional[Dict[str, Any]] = None,
             now: Optional[datetime] = None) -> List[Dict[str, Any]]:
    """The queue's order: the passes on other people's PRs, then your private reviews (My PRs), each queue in its
    own order (each has its own slots: startstep.slots()): the ones asked for with Review now first, in the order they
    were asked for (a tie: the one put in line first; a retry only when Go first sent it there), then the ones you
    placed (the dashboard's drag: reorder()) in your order, then the ones that waited auto_review.max_wait or longer
    (the top's overdue()), oldest first, so smaller ones cannot keep a big one waiting, then smallest first, a retry
    after its time limit last. Without config: no wait counts."""
    def line(group: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
        asked = sorted((e for e in group if ahead(e)), key=lambda e: e.get("at") or "")
        asked += sorted((e for e in group if placed(e)), key=lambda e: e["placed"])
        late = {id(e): top.overdue(config, e, now or top.clock()) for e in group} if config else {}
        old = sorted((e for e in group if e not in asked and late.get(id(e))),   # a tie (the hours began): smallest
                     key=lambda e: (late[id(e)], e.get("lines") or 0, e.get("at") or ""))
        return asked + old + sorted((e for e in group if e not in asked and e not in old),
                                    key=lambda e: (bool(e.get("retried")), e.get("lines") or 0, e.get("at") or ""))
    entries = list(entries)
    return [e for private in (False, True) for is_short in (False, True)   # short passes after the full reviews
            for e in line([e for e in entries if bool(e.get("private")) == private
                           and bool(shortpasses.kind(e)) == is_short])]


def ahead(entry: Optional[Dict[str, Any]]) -> bool:
    """True for a line entry asked for (Review now, Go first) that goes ahead of the ones that only came in: a retry
    after its time limit only when Go first sent it to the front (else it waits last, and Go first can move it); not
    one you placed in your own order since (reorder(): yours wins, and Go first can send it to the front again)."""
    return bool(entry) and bool(entry.get("asked")) and bool(entry.get("front") or not entry.get("retried")) \
        and "placed" not in entry


def placed(entry: Dict[str, Any]) -> bool:
    """True for a line entry you put in your own order (reorder()): its "placed" is its rank there."""
    return isinstance(entry.get("placed"), int) and not isinstance(entry.get("placed"), bool)


def reorder(config: Dict[str, Any], keys: Optional[List[str]], by: str = "you") -> Tuple[bool, str]:
    """Your own order of the queue (the dashboard's drag, Move up / down): keys, "web#78" each, in the order you want
    them. Each one queued gets its rank ("placed"), each group apart (the others' PRs, your private reviews: one never
    goes into the other); a queued PR not named loses its rank and goes after the placed ones, as a PR that comes in
    later does. A Review now or Go first on a placed PR takes it out of your order, to the very front (hurry()).
    keys None: back to the automatic order. Returns (ok, message); actions.log gets one line."""
    path = records.home(config, "queue.json")
    with locked(path):
        entries = records.load(path, [])
        queued = {f"{entry.get('repo')}#{entry.get('pr')}": entry for entry in entries if not shortpasses.kind(entry)}
        if keys is None:
            changed = [entry for entry in entries if "placed" in entry]
            for entry in changed:
                entry.pop("placed")
            if changed:
                write_json(path, entries)
            said = "queue back to the automatic order"
        else:
            wanted = [key for key in dict.fromkeys(keys) if key in queued]
            if not wanted:
                return False, "Nothing of that is queued now."
            for entry in entries:
                entry.pop("placed", None)
            for rank, key in enumerate(wanted):
                queued[key]["placed"] = rank
            write_json(path, entries)
            said = "queue reordered by you: " + ", ".join(key.replace("#", " #") for key in wanted)
    log_action(config["state_dir"], f"{said} (from {by})")
    return True, said[0].upper() + said[1:]


def in_line(entry: Optional[Dict[str, Any]], hours: bool) -> bool:
    """True for a line entry that Review now leaves as it is: asked for already, or decided and not waiting for its
    author (hours: in the working hours). One that waits for them is not: the press takes it into the ask."""
    return bool(entry) and not entry.get("quietUntil") and (bool(entry.get("asked"))
                                                            or entry.get("why") == "auto" and hours)


def hurry(top: Top, config: Dict[str, Any], repo: Dict[str, Any], number: int, front: bool = False) -> None:
    """Review now on a PR that waits for its author: asked for (with the other asks, no wait), a full review, counted as
    it was. front: Go first on a PR in line (its card's line says so, a retry goes first too), the rest as it was."""
    path = records.home(config, "queue.json")
    with locked(path):
        entries = records.load(path, [])
        mine = [entry for entry in entries if (entry.get("repo"), entry.get("pr")) == (repo["name"], number)
                and not shortpasses.kind(entry)]          # a short pass keeps its place
        for entry in mine:                                # to the end: asked in the same second, press order holds
            entry.update(asked=True, at=stamp(top.clock()), **({"front": True} if front else {top.FULL_REVIEW: True}))
            entry.pop("placed", None)                     # out of your order: to the very front
        write_json(path, [entry for entry in entries if entry not in mine] + mine)
