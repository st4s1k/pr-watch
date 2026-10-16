"""The wait marks, one per ticket, in <state_dir>/waits.json:

    {"<ticket>": {"who": "Lena", "what": "which markets count as void?", "link": "https://…" or "",
                  "by": who set it, as the card says it (a session's name, "you"), "at": when,
                  "pr": "<repo>#<PR>" it was set on: it holds that PR and the PRs stacked on it; none: every PR of
                  the ticket (set with "story", or kept from before 2026-10-16)}}

The ticket is the PR's story (bin/ticketsession.py of_pr()), in every repo; a PR with no ticket is its own
("<repo>#<PR>"). The top finds it and the PR's place in its stack; here only the file and holds(). Each change is
one line in actions.log (place: the PR it was changed on and where, its line's end). A mark goes when it is cleared,
once no open PR of yours is on its ticket any more, or once the PR it was set on is not open (forget())."""
import os
import sys
from typing import Any, Callable, Collection, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from waits import words  # noqa: E402

FILE = "waits.json"                                    # in the state folder
Place = Tuple[str, int, str]                           # (repo name, PR number, where: "API-12: pr-watch-ctl.sh wait")
Log = Callable[[str, str], Any]                        # the host's log(state_dir, line): actions.log
Pr = Dict[str, Any]                                    # an open PR of yours on its card: number, branch, base, fork


def path(state_dir: str) -> str:
    return os.path.join(state_dir, FILE)


def read(state_dir: str) -> Dict[str, words.Mark]:
    """{ticket: its mark}."""
    return files.read_tables(path(state_dir))


def of(marks: Dict[str, words.Mark], keys: Iterable[str]) -> Optional[Tuple[str, words.Mark]]:
    """(ticket, mark) of the first of keys that has one (the PR's story first), else None."""
    return next(((key, marks[key]) for key in keys if key and key in marks), None)


def pr_key(repo_name: str, number: int) -> str:
    return f"{repo_name}#{number}"


def holds(mark: words.Mark, repo_name: str, number: int, mine: List[Pr]) -> bool:
    """Whether the mark holds the PR: a story mark every PR of its ticket; else the PR it was set on and each PR whose
    base chain reaches it (mine: your open PRs in the PR's repo; a fork's branch is another repo's)."""
    if not mark.get("pr"):
        return True
    by_branch = {pr["branch"]: pr for pr in mine if pr.get("branch") and not pr.get("fork")}
    by_number = {pr["number"]: pr for pr in mine}
    at: Optional[Pr] = {"number": number, "base": (by_number.get(number) or {}).get("base")}
    seen = set()
    while at and at["number"] not in seen:
        if pr_key(repo_name, at["number"]) == mark["pr"]:
            return True
        seen.add(at["number"])
        at = by_branch.get(at.get("base"))
    return False


def made(who: Any, what: Any, link: Any, by: str, at: str) -> Tuple[Optional[words.Mark], str]:
    """(the mark, "") or (None, what is wrong with it)."""
    who, what, url = words.one_line(who, words.WHO), words.one_line(what, words.WHAT), words.link(link)
    if not who or not what:
        return None, "say who it waits for and what: both are needed"
    if url is None:
        return None, "the link must start with http:// or https://"
    return {"who": who, "what": what, "link": url, "by": by, "at": at}, ""


def put(state_dir: str, log: Log, place: Place, ticket: str, said: Dict[str, Any], by: str,
        at: str) -> Tuple[Optional[words.Mark], str]:
    """The ticket's mark set from said {who, what, link, story} (a new one replaces it) and logged: (the mark, ""), or
    (None, what is wrong with it) and nothing changed. Without said["story"] it holds the PR of place and the PRs on
    it."""
    mark, wrong = made(said.get("who"), said.get("what"), said.get("link"), by, at)
    if not mark:
        return None, wrong
    if not said.get("story"):
        mark["pr"] = pr_key(place[0], place[1])
    before = read(state_dir).get(ticket)
    files.put_key(path(state_dir), ticket, mark)
    log(state_dir, words.logged(place[0], place[1], ticket, before, mark, place[2]))
    return mark, ""


def clear(state_dir: str, log: Log, place: Place, ticket: str) -> Optional[words.Mark]:
    """The ticket's mark goes, logged; returns it, or None when it had none (no line then)."""
    before = read(state_dir).get(ticket)
    if before:
        files.drop_keys(path(state_dir), [ticket])
        log(state_dir, words.logged(place[0], place[1], ticket, before, None, place[2]))
    return before


def forget(state_dir: str, open_tickets: Collection[str], open_prs: Collection[str]) -> List[str]:
    """The marks of tickets no open PR of yours is on go, and those set on a PR that is not open (open_tickets: every
    key of each open PR's ticket, read in every repo; open_prs: "<repo>#<PR>" of each); returns the tickets dropped."""
    return files.drop_keys(path(state_dir), [ticket for ticket, mark in read(state_dir).items()
                                             if ticket not in open_tickets or mark.get("pr", "") not in ("", *open_prs)])
