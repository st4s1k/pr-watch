"""The waits feature: a story can wait for someone outside GitHub. A mark per ticket, "Waits for Lena: which markets
count as void?", set by a session's command or a card's form; the PR it was set on and the PRs stacked on it (or,
set for the story, every PR of the ticket) show it amber and Merge holds them until it is cleared (README.md beside it: what it takes, what it gives, the files it owns). A PR
can also wait for another PR of its ticket to merge (after.py: the plan's "Merges first:"). register(host) plugs in
its three addresses; the top finds a PR's ticket and calls the rest."""
import sys
from typing import Any, Collection, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from waits import after, marks, routes, words  # noqa: E402

FILE, SET, CLEAR, AFTER_CLEAR = marks.FILE, routes.SET, routes.CLEAR, routes.AFTER_CLEAR


def read(state_dir: str) -> Dict[str, words.Mark]:
    """{ticket: its mark}."""
    return marks.read(state_dir)


def of(found: Dict[str, words.Mark], keys: Iterable[str]) -> Optional[Tuple[str, words.Mark]]:
    """(ticket, mark) of the first of a PR's ticket keys that has one, else None."""
    return marks.of(found, keys)


def holds(mark: words.Mark, repo_name: str, number: int, mine: List[marks.Pr]) -> bool:
    """Whether the mark holds the PR: a story mark every PR of its ticket; else the PR it was set on and the PRs
    stacked on it (mine: your open PRs in the PR's repo, each with number, branch, base)."""
    return marks.holds(mark, repo_name, number, mine)


def put(state_dir: str, log: marks.Log, place: marks.Place, ticket: str, said: Dict[str, Any], by: str,
        at: str) -> Tuple[Optional[words.Mark], str]:
    """The ticket's mark set from said {who, what, link, story} and its line logged: (the mark, ""), or (None, what
    is wrong) and nothing changed. place: (repo name, PR number, where it was set), the line's end; without
    said["story"] the mark holds that PR and the PRs on it."""
    return marks.put(state_dir, log, place, ticket, said, by, at)


def clear(state_dir: str, log: marks.Log, place: marks.Place, ticket: str) -> Optional[words.Mark]:
    """The ticket's mark gone and logged; the one it had, or None."""
    return marks.clear(state_dir, log, place, ticket)


def forget(state_dir: str, open_tickets: Collection[str], open_prs: Collection[str]) -> List[str]:
    """The marks of tickets no open PR of yours is on go, and those set on a PR that is not open ("<repo>#<PR>" of
    each open PR); the tickets dropped."""
    return marks.forget(state_dir, open_tickets, open_prs)


def card(ticket: Optional[str], found: Optional[Tuple[str, words.Mark]], you: Iterable[str] = ()) -> Dict[str, Any]:
    """A card's "wait": {"ticket": the PR's (the form sets it; None while Jira is asked for its story), "mark": None
    or {who, what, link, linkName, by, at, ticket: the one it is kept under, pr: "<repo>#<PR>" it holds from, None
    for the whole story, yours: its who is you}}. you: the names you go by (your login, your GitHub name)."""
    if not found:
        return {"ticket": ticket, "mark": None}
    kept, mark = found
    return {"ticket": ticket, "mark": dict(mark, ticket=kept, pr=mark.get("pr"),
                                           linkName=words.link_name(mark.get("link") or ""),
                                           yours=words.yours(mark.get("who"), you))}


def waits_for(mark: Optional[words.Mark]) -> Optional[str]:
    """Who a card's mark (card()) waits for: "you" when it is yours, else its who; None for no mark."""
    return None if not mark else words.YOU if mark.get("yours") else mark.get("who")


def after_keep(state_dir: str, pr: str, first: str, key: str, at: str, since: str = "") -> bool:
    """PR `pr` waits for `first` to merge ("<repo>#<PR>" each, or "<repo>" before its PR opens, of ticket `key`, a PR
    opened after `since`); True when kept now."""
    return after.keep(state_dir, pr, first, key, at, since)


def after_of(state_dir: str, pr: str) -> Optional[Dict[str, Any]]:
    """{"pr": the PR it waits for, in words ("web #45"), "closed": True once that one closed unmerged}, or None."""
    return after.of(state_dir, pr)


def after_settle(state_dir: str, log: marks.Log, look: after.Look) -> None:
    """Each wait, its first repo looked at (look(repo, ticket, since) -> that repo's newest PR of the ticket, {"number",
    "state"}, or None): it takes its number, goes once it merged (one line each), and is kept closed while it is closed
    unmerged."""
    after.settle(state_dir, log, look)


def after_forget(state_dir: str, open_prs: Collection[str]) -> List[str]:
    """The waits of PRs not in `open_prs` ("<repo>#<PR>" of each open PR of yours) go; those dropped."""
    return after.forget(state_dir, list(open_prs))


def after_clear(state_dir: str, log: marks.Log, pr: str) -> Optional[Dict[str, Any]]:
    """PR `pr` waits for no other PR now, one line; the entry it had, or None."""
    return after.clear(state_dir, log, pr)


def register(host: Any) -> None:
    """Its three addresses: the card's form, the mark's Clear and the Clear of a PR it waits for (routes)."""
    host.on("routes", lambda: routes.table(host))
