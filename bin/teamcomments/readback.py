"""Post every reply (Settings › Automation, `post_every_reply.on`, on by default): your session's "not changed" reply to a
teammate's comment goes up by itself (bin/postreplies.py), and once posted the comment holds Merge until its author
reads it: the teammate your reply answers (the thread's latest comment not yours) replies, resolves the thread, or
approves the PR after your reply. The card says "waits for <login> to read your reply". An approving review's note
holds nothing: the approval asks nothing more. Off: a "not changed" reply waits for your Post, and one posted while
it is off counts as answered, as before; one posted while it was on holds until it is read, or marked on the card.
The maintainer, 2026-10-13: "consistency and congruency is key, take from ticket workflow the inspiration and make it
automated"."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import read, said  # noqa: E402


def on(config):
    """Post every reply: on unless config.json says false."""
    return (config.get("post_every_reply") or {}).get("on") is not False


def holds(config):
    """said.claim()'s waits: with the switch on, a "not changed" reply posted holds Merge until it is read."""
    return lambda word: on(config) and word.get("state") == said.UNCHANGED


def replied_at(thread, word):
    """When your reply went up: your latest comment in the thread as read, or the post's own time before that read."""
    return max([str(one.get("at") or "") for one in thread.get("comments") or [] if one.get("mine")]
               + [str(word.get("posted") or "")])


def answers(thread):
    """Whom your reply answers: the author of the thread's latest comment not yours (who opened it, for none)."""
    return next((one.get("by") for one in reversed(thread.get("comments") or []) if not one.get("mine")),
                thread.get("by"))


def unread(thread, word, record):
    """The login Merge waits for to read your "not changed" reply, or None: no such reply holds (none posted with the
    switch on, an approving review's note, the thread resolved on GitHub), or the teammate it answers approved the PR
    or said anything on it since. word: your session's word while it holds (settled.current(): a reply in the thread
    itself ends it, and the comment waits for a new word); record: the PR as read."""
    if not word.get("waits") or word.get("state") != said.UNCHANGED or thread.get("approved") \
            or not read.unresolved(thread):
        return None
    author, since = answers(thread), replied_at(thread, word)
    if str(((record or {}).get("approvals") or {}).get(author) or "") > since:
        return None
    spoke = any(one.get("by") == author and not one.get("mine") and str(one.get("at") or "") > since
                for other in (record or {}).get("threads") or [] for one in other.get("comments") or [])
    return None if spoke else author
