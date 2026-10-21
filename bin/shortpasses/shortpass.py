"""The short passes: a short session on a PR that does one job and posts no review (no claim, no lock, no approval, no
triage note of its own), queued after the full reviews of its queue, apart from Review now, Go first and your order.
Each kind is named by the key that carries its data in its queue entry and its session's record, and registers here
(register()) with the queue listing's key for its entries, a card's key for its entry in line, and how its module
loads (only when used). The app's kinds: bin/shortpass.py, which registers them until each moves with its feature.
A kind's module gives NOUN (how the logs name its pass), GONE (why one in line did not start), AGAIN (what starts
another after one died), SETTING (its switch, shortevent.py), its look for shortlooks.py (look(), READS: what of the
check's reads it takes, FAILED: its error record's words, SOURCE), still_due(config, repo, entry) -> None when no
longer due, prompt(config, repo, number, session, name, own, private, limit, stay, here) and allowed_tools(own,
spelled, here), and, when some of what that list allows must stay refused, denied_tools(spelled) (launch_flags());
its commands for shortcommands.py: command(), and READ_COMMANDS when its session reads more between start and end."""
from __future__ import annotations

from typing import Any, Callable, Dict, List, NamedTuple, Optional


class Kind(NamedTuple):
    listed: str                                        # the queue listing's key for its entries (background.listing())
    card: str                                          # a card's key for its entry in line
    load: Callable[[], Any]                            # its module, loaded only when used


TABLE: Dict[str, Kind] = {}                            # each kind by its entry's key, in the order registered


def register(key: str, listed: str, card: str, load: Callable[[], Any]) -> None:
    """A kind of short pass, by the key that carries its data. One registered again takes its place."""
    TABLE[key] = Kind(listed, card, load)


def kinds() -> List[str]:
    return list(TABLE)


def listed(key: str) -> str:
    """The queue listing's key for the entries of the kind `key` (background.listing())."""
    return TABLE[key].listed


def modules() -> Dict[str, Any]:
    """Each kind's module, by its key: each one loaded."""
    return {key: found.load() for key, found in TABLE.items()}


def kind(entry: Any) -> Optional[str]:
    """The short pass a queue entry or a session record is, None for a review."""
    return next((key for key in TABLE if isinstance(entry, dict) and entry.get(key)), None)


def module(entry: Any) -> Any:
    """The module of the entry's kind, None for a review."""
    found = kind(entry)
    return TABLE[found].load() if found else None


def noun(entry: Any) -> Optional[str]:
    found = module(entry)
    return found.NOUN if found else None


def slot(entry: Any) -> Dict[str, Any]:
    """{kind: its data} of a short pass (to queue it again), {} for a review."""
    found = kind(entry)
    return {found: entry[found]} if found else {}


def taken(entry: Any) -> Dict[str, bool]:
    """What background.queue() takes to drop the entry's short pass from the line: {kind: True}, {} for a review."""
    found = kind(entry)
    return {found: True} if found else {}


def data(short: Any) -> Optional[Dict[str, Any]]:
    """The data of a short pass given to background.queue() ({kind: data}), None for none or a drop ({kind: True})."""
    found = kind(short)
    return short[found] if found and isinstance(short[found], dict) else None


def queued(listing: Dict[str, Any], key: str) -> Dict[str, Any]:
    """A card's short passes in line: {its card key: the entry, or None} from background.listing() for the PR `key`."""
    return {found.card: (listing.get(found.listed) or {}).get(key) for found in TABLE.values()}


def launch_flags(found: Any, spelled: Callable[[str], List[str]]) -> List[str]:
    """Claude Code's flags of a short pass of the kind module `found` after its allowed list: its denied_tools()."""
    denied = getattr(found, "denied_tools", None)
    return ["--disallowedTools", *denied(spelled)] if denied else []


def folder_flags(own: str) -> List[str]:
    """["--add-dir", own] for a short pass: its own folder, where it saves a run's whole log and then greps it. Don't-ask
    mode refuses even a read outside the session's folders. Writes stay the pass's rules."""
    return ["--add-dir", own]


def nouns() -> List[str]:
    return [found.NOUN for found in modules().values()]
