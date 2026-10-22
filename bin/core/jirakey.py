"""A Jira key standing on its own in a name or a text: never part of a longer word or number ("ABC-12" is not in
"XABC-12" or "ABC-123"), in any case (a branch is often lower case). Shared by the ticket a PR names
(bin/cards/ticketkey.py) and My tickets' branches on origin (bin/tickets/branches.py)."""
from __future__ import annotations

import re


def standing(pattern: str) -> re.Pattern:
    """A regex for `pattern` (a key escaped, or a key's own regex) standing on its own, in any case."""
    return re.compile(rf"(?<![A-Za-z0-9]){pattern}(?![A-Za-z0-9])", re.I)
