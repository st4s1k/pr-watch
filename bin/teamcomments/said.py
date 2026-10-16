"""What your session said of each teammate's comment, with the reply it drafted (`pr-watch-ctl.sh comment`:
bin/commentreport.py), <state_dir>/team-comments/said.json:

    {"<repo name>#<number>": {"<thread id>": {"state": "fixed" | "your call" | "not changed", "why", "reply" (the
                                             draft, "" for none), "at", "head" (the PR's head as the last check
                                             read it: a fix is staged on it), "seen" (the newest teammate's
                                             comment of the thread then, by GitHub's id), "folder" or "diff"
                                             (where a fix is: the folder checked as it was said, or the diff
                                             sent: bin/fixplace.py), "asked" (the head the review was asked to
                                             read the fix at, with that place), "posted" (when your Post
                                             sent it), "unsure" (that post timed out: it may not have landed),
                                             "waits" (a "not changed" reply posted with Post every reply on:
                                             Merge waits until its author reads it, readback.py),
                                             "pushed" (the push that carried its fix, made by your
                                             session as Auto-push told it)}}}

A new word replaces the last; a draft already posted stays posted while its text is the same. The draft goes to GitHub
only by your Post on the card, or, for a fix that push carried, by your session's post-replies (post.py): claim()
takes it once, under the file's lock, so two clicks post it once; a post that may not have landed is settled by the
first read after it (landed()). The check drops the threads no longer
read (resolved on GitHub, the PR merged or closed)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files  # noqa: E402
from teamcomments import named, read  # noqa: E402

FIXED, CALL, UNCHANGED = "fixed", "your call", "not changed"
STATES = (FIXED, CALL, UNCHANGED)                      # the command's words, in its usage's order
POST_FIELDS = ("posted", "unsure", "waits")            # what a post wrote: kept while the draft is the same


def path(state_dir):
    return os.path.join(state_dir, read.FOLDER, "said.json")


def of(state_dir):
    """{"<repo>#<number>": {thread id: its word}}."""
    return files.read_tables(path(state_dir))


def change(state_dir, key, thread_id, edit):
    """One thread's word changed by edit(word) -> the new word ({} or None: it goes), under the file's lock; returns
    what edit() gave."""
    where = path(state_dir)
    with files.locked(where):
        data = files.read_tables(where)
        words = dict(data.get(key) or {})
        new = edit(dict(words.get(thread_id) or {}))
        if new:
            words[thread_id] = new
        else:
            words.pop(thread_id, None)
        data[key] = words
        files.write_json(where, {one: kept for one, kept in data.items() if kept})
    return new


def say(state_dir, key, thread_id, state, why, reply, at, head=None, seen=0, folder="", diff=None):
    """Your session's word on one thread, having seen the teammates' comments up to the id `seen`, with where its fix
    is (folder, or diff: "" and None for none); the draft's post kept only while its text is the same."""
    def edit(last):
        same = reply and last.get("reply") == reply
        kept = {name: last.get(name) for name in POST_FIELDS} if same else {}
        return {name: value for name, value in {"state": state, "why": why, "reply": reply or "", "at": at,
                                                "head": head, "seen": seen, "folder": folder or None,
                                                "diff": diff or None, **kept}.items() if value is not None}
    return change(state_dir, key, thread_id, edit)


def claim(state_dir, key, thread_id, at, waits=None):
    """The word whose draft ("reply") is to be posted now, marked posted at `at`; None when there is none or it was
    posted already. waits(word) -> True: the post holds Merge until the comment's author reads it (readback.py)."""
    taken = {}

    def edit(last):
        if last.get("reply") and not last.get("posted"):
            taken.update(last)
            return dict(last, posted=at, **({"waits": True} if waits and waits(last) else {}))
        return last
    change(state_dir, key, thread_id, edit)
    return taken or None


def unclaim(state_dir, key, thread_id, unsure=False):
    """A post GitHub refused: the draft can be posted again; unsure: one that timed out, kept posted until the next
    read says whether it landed (landed())."""
    change(state_dir, key, thread_id, lambda last: dict(last, unsure=True) if unsure
           else {one: value for one, value in last.items() if one not in POST_FIELDS})


def unsure(state_dir):
    """The PRs ("<repo>#<number>") with a post that may have landed: the check reads each until a read settles it
    (landed()), its updated time moved or not (a quiet PR with only comments on no line is read no other way)."""
    return {key for key, words in of(state_dir).items()
            if any(isinstance(word, dict) and word.get("unsure") for word in words.values())}


def landed(state_dir, found):
    """The check's turn: each post that may not have landed, read since it was sent, is settled by that read. Your
    reply in the thread as Post sent it, or in the conversation ending with its draft (Post sends it after the
    comment's link and quote, named.reply_to(), and the quote follows an edit of the comment): posted; none: it did
    not land, and Post is back. found: read.read()."""
    for key, words in of(state_dir).items():
        record = found.get(key) or {}
        for thread in record.get("threads") or []:
            word = words.get(thread["id"]) or {}
            if not word.get("unsure") or str(record.get("readAt") or "") <= str(word.get("posted") or ""):
                continue
            draft = word["reply"].strip()
            sent = named.reply_to(thread, draft).strip()[:read.TEXT]     # a reply past read.TEXT is read cut
            there = any(one.get("mine") and (one.get("text") == sent or thread.get("kind")
                                             and str(one.get("text") or "").endswith(draft))
                        for one in thread.get("comments") or [])
            if there:
                change(state_dir, key, thread["id"], lambda last: {one: value for one, value in last.items()
                                                                   if one != "unsure"})
            else:
                unclaim(state_dir, key, thread["id"])


def asked(state_dir, key, thread_id, head):
    """The review was asked to read this thread's fix at `head`: not again at that head. The diff sent with it went
    with that ask: it is not kept."""
    change(state_dir, key, thread_id,
           lambda last: {**{name: value for name, value in last.items() if name != "diff"}, "asked": head} if last
           else last)


def pushed(state_dir, key, thread_ids, sha):
    """The threads whose fix the push `sha` carried: the card says so, the next push does not name them."""
    for thread_id in thread_ids:
        change(state_dir, key, thread_id, lambda last: dict(last, pushed=sha) if last.get("state") == FIXED else last)


def prune(state_dir, found):
    """The words of threads (and PRs) the read no longer has go. found: read.read()."""
    files.keep_only(path(state_dir), read.thread_ids(found))
