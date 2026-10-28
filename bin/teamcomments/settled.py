"""Where each teammate's comment on a PR of yours stands, as a finding's settle does, from the read, your marks and your
session's words (no file of its own). An open one (not resolved or answered on GitHub, its reply not posted, not marked
on the card) is settled once your session said it fixed or not changed; "your call" waits for you (bin/needsyou.py), one
with no word waits for your session. A word (and its post) holds only while no teammate's comment came that the session
had not seen: then the comment is open and waits for a new word. An approving review's note your session said not
changed is no longer open (noted()): it has no thread to resolve or reply under, so Merge does not wait on it. Auto-push
(bin/pushready.py) pushes once nothing waits, and only a fix the review read: one said fixed after the review last read
your local work waits for that read."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from teamcomments import marks, read, said  # noqa: E402

CALLS, WAITING = "calls", "waiting"                    # what an open comment waits for: flow()'s keys


def current(thread, word):
    """Your session's word on the thread while it still holds, else {}: a teammate's comment came that the session
    had not seen when it spoke."""
    return word if word and int(word.get("seen") or 0) >= read.newest(thread) else {}


def threads(state_dir, repo_name, number):
    """[(thread, your mark or None, your session's word that holds or {})] of one PR as last read."""
    key = f"{repo_name}#{int(number)}"
    mine, words = marks.of(state_dir).get(key) or {}, said.of(state_dir).get(key) or {}
    return [(thread, mine.get(thread["id"]), current(thread, words.get(thread["id"]) or {}))
            for thread in (read.read(state_dir).get(key) or {}).get("threads") or []]


def replied(thread, word):
    """True when a reply of yours answers it: on GitHub, or posted from the card."""
    return bool(thread.get("answered") or word.get("posted"))


def noted(thread, word):
    """True for an approving review's note your session said not changed, with no reply of yours to it: the approval
    asks nothing more, and GitHub cannot resolve the note nor take a reply under it, so the word settles it, as a
    posted reply would. A drafted reply keeps its Post."""
    return bool(thread.get("approved")) and word.get("state") == said.UNCHANGED and not replied(thread, word)


def is_open(thread, mark, word):
    """True while the comment needs someone: not resolved or answered on GitHub, its reply not posted, not marked, no
    approving review's note left as it is (noted()). word: one that holds (current())."""
    return read.unresolved(thread) and not (replied(thread, word) or mark or noted(thread, word))


def waits(thread, mark, word):
    """CALLS (gone to you), WAITING (no word from your session) or None (settled, or not open)."""
    if not is_open(thread, mark, word) or word.get("state") not in (None, said.CALL):
        return None
    return CALLS if word.get("state") else WAITING


def flow(state_dir, repo_name, number, head=None, since=None, anyhead=False):
    """{"calls": the open ones gone to you, "waiting": the open ones your session said nothing of, "fixed": the ones
    said fixed on `head` (the PR's head the review read at) and not pushed yet, "unread": of those, the ones said
    after `since` (the review's last read of your local work)}, each a list of labels. anyhead: "fixed" holds the ones
    said on any head (a rebase or another's push moved the PR since)."""
    found = {CALLS: [], WAITING: [], "fixed": [], "unread": []}
    for thread, mark, word in threads(state_dir, repo_name, number):
        name, waiting = read.label(thread), waits(thread, mark, word)
        if waiting:
            found[waiting].append(name)
        if word.get("state") == said.FIXED and not word.get("pushed") and (anyhead or word.get("head") == head):
            found["fixed"].append(name)
            if not since or str(word.get("at") or "") > since:
                found["unread"].append(name)
    return found


def unasked(state_dir, repo_name, number, head):
    """[(thread, its word)] said fixed on `head` (the review's), not pushed, whose fix the review was not asked to read
    at that head."""
    return [(thread, word) for thread, _, word in threads(state_dir, repo_name, number)
            if word.get("state") == said.FIXED and not word.get("pushed") and word.get("head") == head
            and word.get("asked") != head]


def calls(state_dir, repo_name, number):
    """[{"key", "id", "text"}]: the open comments your session left to you, as bin/needsyou.py lists a call; the key
    is new with each word."""
    return [{"key": f"comment:{thread['id']}:{word.get('at')}", "id": read.label(thread),
             "text": f"{read.label(thread)} from {thread.get('by')}: {word.get('why') or 'your session asks you'}"}
            for thread, mark, word in threads(state_dir, repo_name, number) if waits(thread, mark, word) == CALLS]


def fixes(state_dir, repo_name, number):
    """{label: its few words for the commit}: "lena at src/db.py:42: <why>" ("lena in the conversation: <why>"), for
    each comment said fixed."""
    return {read.label(thread): f"{thread.get('by')} {read.where_is(thread)}: {word.get('why') or 'fixed'}"
            for thread, _, word in threads(state_dir, repo_name, number) if word.get("state") == said.FIXED}


def replies(state_dir, repo_name, number, unchanged=False):
    """[thread] whose drafted reply is not posted yet nor answered on GitHub, said fixed and its fix carried by a push
    your session was told to make: what your session posts after that push (bin/postreplies.py). unchanged: the ones
    said not changed too (Post every reply on, no push due: readback.py); else a no to a teammate waits for your
    Post."""
    def due(thread, word):
        if word.get("state") == said.UNCHANGED:
            return unchanged and read.unresolved(thread) and not replied(thread, word)   # an approval's note too
        return word.get("state") == said.FIXED and word.get("pushed") and is_open(thread, None, word)
    return [thread for thread, _, word in threads(state_dir, repo_name, number)
            if word.get("reply") and due(thread, word)]


def pushed(state_dir, repo_name, number, labels, sha):
    """The push `sha` your session was told to make carried the fixes of these labels (a finding's ids among them are
    left alone)."""
    ids = [thread["id"] for thread, _, _ in threads(state_dir, repo_name, number) if read.label(thread) in labels]
    said.pushed(state_dir, f"{repo_name}#{int(number)}", ids, sha)
