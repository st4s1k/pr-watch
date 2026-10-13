"""Which teammate's say a comment of yours in a PR's conversation answers (conversation.py): only the one it names, by
its link, its quote (GitHub's "> " of that say's text, whole or a part of it; the latest say it fits), or an @login of
its author (then that author's latest say before yours). A link outranks a quote, and a quote an @login: "> the flag
reads as a count … @kim, ok?" answers the quoted say, not kim's. A comment that names nothing answers only the latest
say before it; one that names only what is no say before it (someone who said nothing, the PR's description) answers
none. The others stay open. Post starts a reply in the conversation with the say's link and quote (reply_to()),
unless the draft links it already, so the reply answers that say whatever came after it, or came before with the same
words. A quote or a link inside someone else's quote, and an @ in code (`@Transactional`), name nothing.

A say is a thread of conversation.py's shape: its first comment, {"id", "by", "at", "url", "text"}, is the say."""
import re
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

QUOTE = 120                                            # characters of a say's line that Post quotes, cut at a word
MENTION = re.compile(r"(?<![\w@/.-])@([A-Za-z0-9][\w-]*)")   # an @login: not in an email address or a path
QUOTED = re.compile(r"^\s*>")                          # a quoted line of markdown
ONCE = re.compile(r"^\s*>(?!\s*>)\s?")                  # a line quoted once: a quote in a quote is someone else's
POSTED = re.compile(r"^> \[[^\]\n]+\]\([^)\s]+\):")      # the first line of a reply Post sent: the say's link
CODE = re.compile(r"```.*?```|~~~.*?~~~|`[^`\n]*`", re.S)   # code, where an @ is nobody's login
NOT_QUOTABLE = re.compile(r"^(>|```|~~~)")             # a line Post never quotes: a quote of its own, a code fence


def plain(text):
    """Text as compared: each run of white space one space."""
    return " ".join(str(text or "").split())


def own(text):
    """A comment's own words: its lines outside its quotes."""
    return "\n".join(one for one in str(text or "").splitlines() if not QUOTED.match(one))


def quotes(text):
    """The lines a comment quotes once, each plain, a cut's "…" at its end dropped."""
    return [part for part in (plain(ONCE.sub("", one)).rstrip("…").strip() for one in str(text or "").splitlines()
                              if ONCE.match(one)) if part]


def holds(say, part):
    """True when the say's own words have `part` (plain) as whole words: a say that quoted it only does not."""
    return re.search(r"(?<!\w)" + re.escape(part) + r"(?!\w)", plain(own(say.get("text")))) is not None


def linked(text, say):
    """True when the text links the say, its URL's anchor (#issuecomment-7, #pullrequestreview-8), in its own words
    or in the first line of a reply Post sent: a link in someone else's quote is theirs."""
    anchor = str(say.get("url") or "").partition("#")[2]
    words = "\n".join(one for one in str(text or "").splitlines() if not QUOTED.match(one) or POSTED.match(one))
    return bool(anchor) and re.search("#" + re.escape(anchor) + r"(?!\d)", words) is not None


def say_of(thread):
    return (thread.get("comments") or [{}])[0]


def latest(threads):
    return max(threads, key=lambda one: str(say_of(one).get("at") or ""), default=None)


def mentioned(text):
    """The logins a comment @mentions in its own words, out of its code (`@Transactional`), in lower case."""
    return {login.lower() for login in MENTION.findall(CODE.sub("", own(text)))}


def answers(reply, threads):
    """The ids of the threads (says) a comment of yours answers, of those said before it (module docstring)."""
    before = [one for one in threads if str(say_of(one).get("at") or "") < str(reply.get("at") or "")]
    text = reply.get("text")
    ways = ([one for one in before if linked(text, say_of(one))],
            [latest([one for one in before if holds(say_of(one), part)]) for part in quotes(text)],
            [latest([one for one in before if str(say_of(one).get("by") or "").lower() == login])
             for login in mentioned(text)])
    found = next((way for way in ways if any(way)), None)
    if found is None and not (quotes(text) or mentioned(text)):
        found = [latest(before)]
    return {one["id"] for one in found or [] if one}


def quotable(text):
    """The say's line Post quotes: its first that is no quote of its own nor a code fence, cut after a word within
    QUOTE characters, with "…" (a line with no space there stays whole, so its quote still holds as whole words); ""
    for none."""
    first = next((one.strip() for one in str(text or "").splitlines()
                  if one.strip() and not NOT_QUOTABLE.match(one.strip())), "")
    if len(first) <= QUOTE or " " not in first[:QUOTE + 1]:
        return first
    return first[:QUOTE + 1].rsplit(" ", 1)[0].rstrip() + "…"


def reply_to(thread, reply):
    """What Post sends as the reply to the thread: in a review thread, the draft as it is; in the conversation (a
    thread with a "kind"), the draft after a quote of the say that links it, "> [lena](<its URL>): Rename the flag…"
    (a link alone when no line of it can be quoted, a quote alone when it has no URL), unless the draft links it
    already. The link names it whatever its words: a quote alone fits a later say with the same first line."""
    say = say_of(thread)
    if not thread.get("kind") or linked(reply, say):
        return reply
    quoted, url = quotable(say.get("text")), say.get("url")
    who = f"[{say.get('by')}]({url})" if url else ""
    named = f"> {who}: {quoted}" if who and quoted else f"> {quoted}" if quoted else who
    return f"{named}\n\n{reply}" if named else reply
