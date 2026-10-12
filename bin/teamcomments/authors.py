"""Who wrote a comment or a review read from GitHub, and one comment in the read's shape (read.py's threads,
conversation.py's comments on no line)."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

TEXT = 4000                                            # characters kept of a comment in a thread


def same(login, me):
    return bool(login) and str(login).lower() == str(me or "").lower()


def login_of(node):
    return ((node or {}).get("author") or {}).get("login") or "ghost"


def bot(node):
    """True for a bot's: GitHub's Bot type, or a login ending "[bot]"."""
    author = (node or {}).get("author") or {}
    return author.get("__typename") == "Bot" or str(author.get("login") or "").endswith("[bot]")


def comment(node, me, size=TEXT):
    """{"id", "by", "at", "url", "text" (its first `size` characters), "mine"} of a comment's node."""
    return {"id": node.get("databaseId"), "by": login_of(node), "at": node.get("createdAt"), "url": node.get("url"),
            "text": str(node.get("body") or "").strip()[:size], "mine": same(login_of(node), me)}
