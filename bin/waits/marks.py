"""The wait marks, one per ticket, in <state_dir>/waits.json:

    {"<ticket>": {"who": "Lena", "what": "which markets count as void?", "link": "https://…" or "",
                  "by": who set it, as the card says it (a session's name, "you"), "at": when}}

The ticket is the PR's story, as one dev session per ticket keys it (bin/ticketsession.py of_pr()); a PR with no
ticket is its own ("<repo>#<PR>"). The top finds it; here only the file. Each change is one line in actions.log
(place: the PR it was changed on and where, its line's end). A mark goes when it is cleared, or once no open PR of
yours is on its ticket any more (forget())."""
import os
import sys
from typing import Any, Callable, Collection, Dict, Iterable, List, Optional, Tuple

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from waits import words  # noqa: E402

FILE = "waits.json"                                    # in the state folder
Place = Tuple[str, int, str]                           # (repo name, PR number, where: "API-12: pr-watch-ctl.sh wait")
Log = Callable[[str, str], Any]                        # the host's log(state_dir, line): actions.log


def path(state_dir: str) -> str:
    return os.path.join(state_dir, FILE)


def read(state_dir: str) -> Dict[str, words.Mark]:
    """{ticket: its mark}."""
    return files.read_tables(path(state_dir))


def of(marks: Dict[str, words.Mark], keys: Iterable[str]) -> Optional[Tuple[str, words.Mark]]:
    """(ticket, mark) of the first of keys that has one (the PR's story first), else None."""
    return next(((key, marks[key]) for key in keys if key and key in marks), None)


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
    """The ticket's mark set from said {who, what, link} (a new one replaces it) and logged: (the mark, ""), or
    (None, what is wrong with it) and nothing changed."""
    mark, wrong = made(said.get("who"), said.get("what"), said.get("link"), by, at)
    if not mark:
        return None, wrong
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


def forget(state_dir: str, open_tickets: Collection[str]) -> List[str]:
    """The marks of tickets no open PR of yours is on go (open_tickets: every key of each open PR's ticket, read in
    every repo); returns the tickets dropped."""
    return files.drop_keys(path(state_dir), [ticket for ticket in read(state_dir) if ticket not in open_tickets])
