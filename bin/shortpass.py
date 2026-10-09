"""The short passes: a short session on a PR that does one job and posts no review (no claim, no lock, no approval, no
triage note of its own), queued after the full reviews of its queue, apart from Review now, Go first and your order.
Each kind is named by the key that carries its data in its queue entry and its session's record, and is one module of
the same shape (loaded only when used):

    conflict  bin/conflictpass.py   suggests how to resolve a conflict with main (the conflict check: bin/rebase/)
    checks    bin/checkpass.py      investigates the failing checks at the PR's head and suggests a fix

A kind's module gives NOUN (how the logs name its pass), GONE (why one in line did not start), AGAIN (what starts
another after one died), SETTING (its switch, bin/shortevent.py), its look for bin/shortlooks.py (look(), READS: what
of the check's reads it takes, FAILED: its error record's words, SOURCE), still_due(config, repo, entry) -> None
when no longer due, prompt(config, repo, number, session, name, own, private, limit, stay, here) and
allowed_tools(own, spelled, here), and, when some of what that list allows must stay refused, denied_tools(spelled)
(launch_flags()); its commands are bin/shortcommands.py's."""
import importlib

KINDS = {"conflict": "conflictpass", "checks": "checkpass"}   # the entry's key: its module
LISTED = {"conflict": "conflicts", "checks": "checks"}     # the queue listing's key per kind (background.listing())
CARD = {"conflict": "conflictQueued", "checks": "checksQueued"}   # a card's key for its kind's entry in line


def kind(entry):
    """The short pass a queue entry or a session record is, None for a review."""
    return next((key for key in KINDS if isinstance(entry, dict) and entry.get(key)), None)


def module(entry):
    """The module of the entry's kind, None for a review."""
    found = kind(entry)
    return importlib.import_module(KINDS[found]) if found else None


def noun(entry):
    found = module(entry)
    return found.NOUN if found else None


def slot(entry):
    """{kind: its data} of a short pass (to queue it again), {} for a review."""
    found = kind(entry)
    return {found: entry[found]} if found else {}


def taken(entry):
    """What background.queue() takes to drop the entry's short pass from the line: {kind: True}, {} for a review."""
    found = kind(entry)
    return {found: True} if found else {}


def data(short):
    """The data of a short pass given to background.queue() ({kind: data}), None for none or a drop ({kind: True})."""
    found = kind(short)
    return short[found] if found and isinstance(short[found], dict) else None


def queued(listing, key):
    """A card's short passes in line: {its CARD key: the entry, or None} from background.listing() for the PR `key`."""
    return {CARD[one]: (listing.get(LISTED[one]) or {}).get(key) for one in KINDS}


def launch_flags(found, spelled):
    """Claude Code's flags of a short pass of the kind module `found` after its allowed list: its denied_tools()."""
    denied = getattr(found, "denied_tools", None)
    return ["--disallowedTools", *denied(spelled)] if denied else []


def nouns():
    return [importlib.import_module(name).NOUN for name in KINDS.values()]
