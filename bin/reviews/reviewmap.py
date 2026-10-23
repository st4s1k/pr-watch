"""The map of a teammate's PR you review, GET /api/map/review?repo=&number=: where it is, what it went through and what
is left, in the PR map's shape (tickets/statemap.py): {"ok", "review" ("<repo>#<n>"), "repo", "number", "author", "done"
(a row per state reached, in the order first reached; the Reviewing now row also "rounds": [{"at", "kind", "outcome"}]),
"now" ({"part", "state", "label", "since", "words", "running"}), "toGo" (the way to Merged), "taken" (the moves made),
"keptFrom", "partial" (the history starts after the PR opened)}. No state is kept for the PR: its history is turned, here,
from the facts the logs keep (reviewfacts.py) into moves of REVIEWED (reviewstates.py); Now is always the card's band
(state_of(), from the card's "turn"), so the map and the card never disagree: a history that ends elsewhere gets one
more move to it, by "check". GET /api/map/review/diagram: the picture, at its own size. Merged (not on a card, on the
Merged list): Merged. On neither: 404."""
from __future__ import annotations

import sys
from typing import Any, Callable, Dict, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, statedraw, statemachine  # noqa: E402
from reviews import reviewfacts, reviewstates  # noqa: E402

MAP = "/api/map/review"
DIAGRAM = "/api/map/review/diagram"
SCOPE = ".smap svg"                                    # where the page puts the picture
TITLE = "A reviewed PR's states"
TURNS = {"reviewing": "Reviewing now", "queued": "Queued", "me": "Your turn", "ready": "Ready for your approval",
         "author": "Author's turn", "skipped": "Not reviewed"}          # the card's turn (server.turn_of) and its state
SETTLED = ("Author's turn", "Ready for your approval", "Approved", reviewstates.QUIET)
REVIEWING, APPROVED, AUTHOR, READY, YOURS = ("Reviewing now", "Approved", "Author's turn", "Ready for your approval",
                                              "Your turn")
Status = Callable[[], Dict[str, Any]]


def state_of(card: Dict[str, Any]) -> str:
    """The state the card shows: its turn (turn_of), and for a "done" one: a draft, approved, or reviewed with nothing
    open (a Comments-only pass). Merged for a card on the Merged list."""
    if card.get("mergedAt"):
        return "Merged"
    if card.get("turn") in TURNS:
        return TURNS[card["turn"]]
    if card.get("draft"):
        return "Draft"
    return APPROVED if card.get("reviewDecision") == "APPROVED" else reviewstates.QUIET


class _Walk:
    """The moves the facts make, one after the other: each kind of fact has its handler (HANDLERS)."""

    def __init__(self, card: Dict[str, Any]):
        self.moves: List[Dict[str, Any]] = []
        self.rounds: List[Dict[str, Any]] = []
        self.state: Optional[str] = None
        self.at: Optional[str] = None
        self.approved = False
        self.before: Optional[str] = None              # the settled state a push or comment left, until its pass ends
        self.pending: Optional[Dict[str, Any]] = None  # news that landed while a pass ran: it is read at the pass's end
        self.comments = card.get("level") == "comments" or bool(card.get("commentsClean"))
        self.round: Optional[Dict[str, Any]] = None

    def go(self, to: str, fact: Dict[str, Any]) -> None:
        if to != self.state:
            self.moves.append({"from": self.state, "to": to, "at": fact["at"], "by": fact["by"], "why": fact["why"]})
            self.state, self.at = to, fact["at"]

    def opened(self, fact: Dict[str, Any]) -> None:
        self.go(reviewstates.DUE[0] if fact["auto"] else YOURS, fact)

    def news(self, fact: Dict[str, Any]) -> None:
        if self.state == REVIEWING:                    # what lands in a pass is applied at its end, after its result
            self.pending = fact
            return
        if self.state in SETTLED:
            self.before = self.state
        self.go(reviewstates.DUE[0] if fact["auto"] else YOURS, fact)

    def start(self, fact: Dict[str, Any]) -> None:
        self.round = {"at": fact["at"], "kind": fact["why"], "outcome": "running"}
        self.rounds.append(self.round)
        self.go(REVIEWING, fact)

    def end(self, fact: Dict[str, Any]) -> None:
        run = fact["run"]
        if self.round:
            self.round["outcome"] = run["outcome"]
            self.round = None
        self.go(self._settled(run), fact)
        self.before = None
        if self.pending:
            self.news(dict(self.pending, at=fact["at"]))
            self.pending = None

    def _settled(self, run: Dict[str, Any]) -> str:
        """Where a pass's end leaves the PR: stopped, findings, an approval before it, a recheck with nothing new (the
        state before its due), else Reviewed with nothing open (a Comments-only pass) or Ready for your approval."""
        if run["stopped"]:
            return YOURS
        if run["findings"]:
            return AUTHOR
        if self.approved:
            return APPROVED
        if run["outcome"] == reviewfacts.OUTCOME_NOT_KEPT:
            return AUTHOR
        if run["kind"] == "recheck" and self.before:
            return self.before
        return reviewstates.QUIET if self.comments else READY

    def approval(self, fact: Dict[str, Any]) -> None:
        self.approved = True
        if self.state in SETTLED:
            self.go(APPROVED, fact)


HANDLERS = {"opened": _Walk.opened, "news": _Walk.news, "start": _Walk.start, "end": _Walk.end,
            "approved": _Walk.approval}


def history(found: List[Dict[str, Any]], card: Dict[str, Any]) -> Dict[str, Any]:
    """{"state", "at", "moves": [{from, to, at, by, why}], "rounds"}: the facts (reviewfacts.facts) walked in time order
    through REVIEWED, then one more move by "check" to the card's own state when the walk ended elsewhere."""
    walk = _Walk(card)
    for fact in found:
        HANDLERS[fact["kind"]](walk, fact)
    now = state_of(card)
    if walk.state != now:
        at = max(walk.at or "", card.get("activeAt") or card.get("mergedAt") or "") or clock.now()
        walk.go(now, {"at": at, "by": statemachine.CHECK, "why": ""})
    return {"state": walk.state, "at": walk.at, "moves": walk.moves, "rounds": walk.rounds}


def _card(status: Status, repo: str, number: str) -> Optional[Dict[str, Any]]:
    """The PR's card on the page (an open one, or one on the Merged list), None for neither."""
    data = status()
    for one in [pr for entry in data.get("repos") or [] if entry.get("name") == repo for pr in entry.get("prs") or []] \
            + (data.get("merged") or {}).get("prs", []):
        if one.get("number") == int(number) and one.get("repo", repo) == repo:
            return one
    return None


def _owner(state: str) -> str:
    return (reviewstates.REVIEWED.owners.get(state) or ("",))[0]


def answer(state_dir: str, repo: str, number: str, status: Status) -> Tuple[int, Dict[str, Any]]:
    """GET map/review: (200, the map of the PR `repo`#`number` (module docstring)), or (404, why) when it is on no card
    and not merged."""
    table = reviewstates.REVIEWED
    card = _card(status, repo, number) if str(number).isdigit() else None
    if card is None:
        return 404, {"ok": False, "message": f"No PR {repo}#{number} to show"}
    found = reviewfacts.facts(state_dir, repo, int(number), card)
    walked = history(found, card)
    entry, state = {"moves": walked["moves"]}, walked["state"]
    done = statemachine.rows([(table, entry)], (table.name, state))
    for row in done:
        row["rounds"] = walked["rounds"] if row["state"] == REVIEWING else []
    return 200, {"ok": True, "review": f"{repo}#{number}", "repo": repo, "number": int(number),
                 "author": card.get("authorName") or card.get("author"), "done": done,
                 "now": {"part": table.name, "state": state, "label": statemachine.label(table, state),
                         "since": walked["at"], "words": _owner(state), "running": state == REVIEWING},
                 "toGo": [{"part": table.name, "state": one, "label": statemachine.label(table, one), "who": _owner(one)}
                          for one in statemachine.way(table, state, "Merged")],
                 "taken": statemachine.taken([(table, entry)]),
                 "keptFrom": found[0]["at"] if found else None,
                 "partial": bool(found) and found[0]["kind"] != "opened"}


def picture() -> Tuple[int, Dict[str, Any]]:
    """GET map/review/diagram: the review's picture without its own style (the page colours it), and its class rules."""
    return 200, {"ok": True, "svg": statedraw.svg(reviewstates.PARTS, reviewstates.SIZE, TITLE, style=False,
                                                  view=reviewstates.VIEW), "css": statedraw.scoped_rules(SCOPE)}


def routes(status: Status) -> Dict[Tuple[str, str], Callable[..., Tuple[int, Dict[str, Any]]]]:
    """The two addresses, for a server that has the cards (`status`: its page state, no GitHub call)."""
    def first(query: Dict[str, List[str]], name: str) -> str:
        return (query.get(name) or [""])[0]
    return {("GET", MAP): lambda query, state_dir: answer(state_dir, first(query, "repo"), first(query, "number"), status),
            ("GET", DIAGRAM): lambda query, state_dir: picture()}
