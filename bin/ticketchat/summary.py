"""The one line My PRs shows for a closed Ticket chat: what waits for you first, else the last thing said."""
from typing import Any, Mapping, Sequence, Tuple

LONGEST = 120                                          # characters of the line
ASKS = ("ask", "plan", "ticket-needed")                # what the session puts to you: it waits for your move
ENDS = ("status", "pr-ready")                          # what ends a wait: a question taken back, the build, the PR
QUIET = ("status", "working")                          # not worth a line


def said(message: Mapping[str, Any]) -> str:
    """What a message says on one line: the card's label when it has one (a plan's "The plan · KEY"), else its text."""
    return " ".join(str(message["fields"].get("label") or message["text"]).split())[:LONGEST]


def line_of(messages: Sequence[Mapping[str, Any]]) -> Tuple[str, bool]:
    """(the line, whether it waits for you): the newest ask, plan or ticket-needed with no message of yours and no
    ending (ENDS) after it (True), else the last message that is no status or working line; ("", False) with none."""
    for message in reversed(messages):
        if message["who"] == "you" or message["kind"] in ENDS:
            break
        if message["kind"] in ASKS:
            return said(message), True
    shown = [one for one in messages if one["kind"] not in QUIET]
    return (said(shown[-1]), False) if shown else ("", False)


def unread(messages: Sequence[Mapping[str, Any]], seen: int) -> bool:
    """Whether the session said something (no status or working line) after message number `seen`."""
    return any(one["who"] == "session" and one["kind"] not in QUIET and one["n"] > seen for one in messages)
