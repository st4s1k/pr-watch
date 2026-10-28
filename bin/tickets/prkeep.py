"""A PR of yours's state kept at each check, for the state map: its card's facts (dashboard/mine.py's cards()) become
one state of the PR table (prstates.PR), kept log-only through the state machine's door in
<state_dir>/myprs/states.json with its last moves (core/statemachine.py). keep() is the cards' turn, with the time of
the check that read them (or the fact's own); merged() is a check hook: a PR the merged read has merged moves to
Merged at its merge time, with the ticket's other open PRs it waits for. Never raises: a failure is one line in
state-machine.log."""
from __future__ import annotations

import os
import sys
from typing import Any, Dict, List, Mapping, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files, log, statemachine  # noqa: E402
from core.statemachine import CHECK  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from merged import api as merged_read  # noqa: E402
from tickets import prstates  # noqa: E402

FILE = os.path.join("myprs", "states.json")            # in the state folder
SHORT = 7                                              # characters of a commit's name
# the state each kind of missing point makes, first match first (the merge line's kind: "merged", "ready")
BY_KIND = (("draft", "Draft"), ("conflict", "Conflicts with main"), ("failing", "Check failing"),
           ("behind", "Behind main"), ("wait", "Held"), ("readers", "Held"), ("reviewing", "In review"),
           ("unreviewed", "In review"), ("local", None), ("rebased", None), ("calls", "Your call"), ("findings", "Fixing"),
           ("comments", "Fixing"), ("gap", "Fixing"))


def path(state_dir: str) -> str:
    return os.path.join(state_dir, FILE)


def state_of(card: Dict[str, Any]) -> Tuple[str, str]:
    """(the PR table's state, the words why) the facts of a card of My PRs make: the first rule that fits wins. Held:
    a person, or unpushed work, is waited for. Reworking, Chat, Merge refused and Closed are never set here."""
    merge = card["merge"] or {}
    if merge.get("kind") == "merged":
        return "Merged", merge.get("text") or "merged"
    missing = card["ready"]["missing"]
    for kind, state in BY_KIND:
        found = next((one for one in missing if one["kind"] == kind), None)
        if found:
            return (state or ("Pushing" if card["fixPush"]["ready"] else "Staged")), _why(card, state, found["say"])
    if merge.get("kind") == "ready":
        return "Merging", merge.get("text") or "ready to merge"
    return "Waits for GitHub", "nothing open"


def _waits(held: Mapping[str, Any], key: str, ticket: Optional[str]) -> List[str]:
    """The other PRs of the ticket still open (kept, not Merged or Closed): its merge waits for them."""
    if not ticket:
        return []
    return [other for other, one in held.items() if other != key and (one or {}).get("ticket") == ticket
            and (one or {}).get("state") not in ("Merged", "Closed")]


def _ticketed(state: str, why: str, ticket: Optional[str], waits: List[str]) -> str:
    """A move to Merged names the PR's ticket and the ticket's other open PRs, so a watch links the moves and expects
    the ticket's next step only at the last PR's merge."""
    if state != "Merged" or not ticket:
        return why
    return f"{why} · {ticket}" + (f" · waits for {', '.join(waits)}" if waits else "")


def _reviewed(card: Dict[str, Any], state: Optional[str]) -> Optional[str]:
    """When the review the findings are from was read: for Fixing because of findings, not a comment or a gap."""
    found = any(one["kind"] == "findings" for one in card["ready"]["missing"])
    return (card.get("review") or {}).get("reviewedAt") if state == "Fixing" and found else None


def _why(card: Dict[str, Any], state: Optional[str], say: str) -> str:
    """The words of a state's first point: Fixing names the review the findings are from, in local time."""
    if _reviewed(card, state):
        local = clock.parse_stamp(card["review"]["reviewedAt"]).astimezone().strftime("%H:%M")
        return f"{say.split(' · ')[0]} from the {local} review"
    return say


def _when(state_dir: str, card: Dict[str, Any], state: str, kept: Dict[str, Any], why: str,
          checked: Mapping[str, Optional[str]]) -> Tuple[Optional[str], str]:
    """(the time, the words) of a move: the fact's own time when it has one: the review's for Fixing, the push's for
    In review after Pushing, neither before the move it follows; else the check's."""
    reviewed = _reviewed(card, state)
    if reviewed and reviewed >= (kept.get("at") or ""):
        return reviewed, why
    pushed = fixpush.of(state_dir, card["repo"], card["number"]).get("pushed") or {}
    if state == "In review" and kept.get("state") == "Pushing" and pushed.get("sha") == card.get("head") \
            and pushed.get("at") and pushed["at"] >= (kept.get("at") or ""):
        return pushed["at"], f"pushed {str(pushed['sha'])[:SHORT]}"
    return checked.get(card["repo"]), why


def keep(state_dir: str, cards: List[Dict[str, Any]], checked: Mapping[str, Optional[str]]) -> None:
    """Each card's state kept when it differs from the kept one. checked: {repo name: the time its check read it}."""
    held = (files.read_json(path(state_dir)).get(prstates.PR.name) or {})
    for card in cards:
        key = f"{card.get('repo')}#{card.get('number')}"
        try:
            state, why = state_of(card)
            why = _ticketed(state, why, card.get("ticket"), _waits(held, key, card.get("ticket")))
            if (held.get(key) or {}).get("state") == state:
                continue
            at, why = _when(state_dir, card, state, held.get(key) or {}, why, checked)
            statemachine.move(state_dir, path(state_dir), prstates.PR, key, state, CHECK, why=why, at=at,
                              extra={"ticket": card.get("ticket")})
            held[key] = {**(held.get(key) or {}), "state": state, "ticket": card.get("ticket")}   # for the next card
        except Exception as failure:                   # a full disk, a broken file: the check goes on
            log.log_action(state_dir, f"{prstates.PR.name} {key}: could not keep its state: {log.one_line(failure)}",
                           name=statemachine.LOG)


def merged(state_dir: str) -> None:
    """A PR of yours the merged read says merged, kept in another state, moves to Merged at its merge time. One never
    kept is not added."""
    try:
        held = files.read_json(path(state_dir)).get(prstates.PR.name) or {}
        for key, found in merged_read.merged_prs(state_dir).items():
            if found.get("mine") and (held.get(key) or {}).get("state") not in (None, "Merged"):
                by = found.get("mergedBy")
                ticket = held[key].get("ticket")
                why = _ticketed("Merged", f"merged by {by}" if by else "merged", ticket, _waits(held, key, ticket))
                statemachine.move(state_dir, path(state_dir), prstates.PR, key, "Merged", CHECK, why=why,
                                  at=found.get("mergedAt"))
                held[key] = {**held[key], "state": "Merged"}   # for the next one of this pass
    except Exception as failure:
        log.log_action(state_dir, f"{prstates.PR.name}: could not keep the merged PRs: {log.one_line(failure)}",
                       name=statemachine.LOG)
