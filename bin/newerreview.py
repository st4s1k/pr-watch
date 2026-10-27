"""The newer review wins: the hook (`background.py why`) refuses every change from a reopened review session
(reopened.json) while a newer review of its PR runs, is queued or ran since; reading stays allowed. A pass's own
session, also in its window open for questions, is never refused: it is the newest of its PR until it closes; a fresh
window that answers your session is newer than every pass that started before it opened.

One file is the reopened session's own: the findings file of the push `threadread.py start` handed it
(<pr>.talk.new.json, readsnow.THREAD), while it reads that push. A queued review never refuses it: no private review of
the PR starts while it reads (readsnow.thread_busy()), its recording takes the one queued for its head off the queue,
and a newer one runs after it. `threadread.py start` hands no push whose findings file this refuses, so the two agree.
"""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import readsnow  # noqa: E402
from reviews import api as reviews  # noqa: E402
import selfreview  # noqa: E402
import shortpass  # noqa: E402


def reopened_of(config, session, tmux_name=None):
    """The reopened.json record of the session (by its tmux name or its session id), or None."""
    import background                                     # here, not at the top: background imports this module
    return next((record for key, record in background.load(background.home(config, "reopened.json"), {}).items()
                 if isinstance(record, dict) and (key == tmux_name or (session and record.get("session") == session))),
                None)


def refusal(config, session, tmux_name=None, path=None):
    """The hook's answer to a change from a reopened session (by its tmux name or its session id), `path` the file an
    edit changes (None for a command): what to say, "" when none."""
    import background                                     # here, not at the top: background imports this module
    mine = reopened_of(config, session, tmux_name)
    if not mine:
        return ""
    key = (mine.get("repo"), str(mine.get("pr")))
    newer = running_newer(config, mine)
    if newer is None and not own_reading(config, mine, path):
        waiting = [entry for entry in background.load(background.home(config, "queue.json"), [])
                   if isinstance(entry, dict) and (entry.get("repo"), str(entry.get("pr"))) == key
                   and not shortpass.kind(entry)]
        if waiting:
            newer = (waiting[0].get("head"), waiting[0].get("at"), "is queued since")
    if newer is None:
        newer = latest_newer(config, mine)
    if newer is None:
        return ""
    head, since, how = newer
    try:
        since = f" {how} {prwatch.when(since)}" if since else f" {how.rsplit(' ', 1)[0]}"
    except (TypeError, ValueError):
        since = f" {how.rsplit(' ', 1)[0]}"
    old = (mine.get("head") or "")[:7] or "an older head"
    return (f"A newer review of this PR{f' ({head[:7]})' if head else ''}{since}. This session is about {old}: "
            "nothing it changes now. Close this terminal and reopen it to get the new one.")


def running_newer(config, mine):
    """(head, since, how) of a review of the reopened session `mine`'s PR that runs now, in another session, else
    None."""
    import background
    key, newer = (mine.get("repo"), str(mine.get("pr"))), None
    for record in background.load(background.home(config, "sessions.json"), {}).values():
        if isinstance(record, dict) and (record.get("repo"), str(record.get("pr"))) == key \
                and record.get("session") != mine.get("session") and not shortpass.kind(record):
            newer = (record.get("head"), record.get("startedAt"), "is running since")
    return newer


def latest_newer(config, mine):
    """(head, since, how) of the PR's latest recorded review when it is another session's and not older than the
    fresh window `mine`, else None."""
    last = reviews.latest(config, mine.get("repo"), mine.get("pr")) if str(mine.get("pr")).isdigit() else None
    if last and last.get("session") != mine.get("session") and not opened_after(mine, last):
        return last.get("head"), last.get("passEndedAt") or last.get("startedAt"), "ran at"
    return None


def replaced(config, mine):
    """True when a newer review of the reopened session `mine`'s PR runs or ran: its window takes no message and its
    `threadread.py start` is refused at once (a queued one does not count: it waits for the reading)."""
    return bool(running_newer(config, mine) or latest_newer(config, mine))


def opened_after(mine, last):
    """True when `mine` is a fresh window (bin/threadreview.py: a new session, as the review's own could not be opened
    again) opened after the pass `last` started: that pass is older than it."""
    return bool(mine.get("fresh")) and str(last.get("startedAt") or "") < str(mine.get("openedAt") or "")


def own_reading(config, mine, path):
    """True when `path` is the findings file of the push `threadread.py start` handed the reopened session `mine`,
    while it reads that push (readsnow.thread_reads())."""
    repo_name, number = mine.get("repo"), mine.get("pr")
    if not path or not repo_name or not str(number).isdigit() or not mine.get("session"):
        return False
    draft = selfreview.draft_path(config, repo_name, number, readsnow.THREAD)
    if os.path.realpath(os.path.expanduser(str(path))) != os.path.realpath(draft):
        return False
    begun = readsnow.load(selfreview.start_path(config, repo_name, number, readsnow.THREAD), {})
    return begun.get("session") == mine["session"] and bool(readsnow.thread_reads(config, repo_name, number)[0])


def edited_file(call):
    """The file a hook's tool call edits (Edit, Write, MultiEdit, NotebookEdit), else None."""
    inputs = call.get("tool_input") if isinstance(call, dict) else None
    if not isinstance(inputs, dict) or call.get("tool_name") not in reviews.EDITS:
        return None
    return inputs.get("file_path") or inputs.get("notebook_path") or None
