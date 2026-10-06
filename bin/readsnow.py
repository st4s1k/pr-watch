"""What the review of a PR that runs now reads, so the queue never shows or starts a second pass for the same head
(bin/background.py: shown(), queue(), drop_hidden(), slots()): a private pass (the head and the title-and-description
hash its self-start read: background.begun()), else the review answering on the PR's channel while it reads a push
(bin/channelread.py: its own start file, while that channel is open and within a pass's time limit), else the live
claim of someone else's PR (start-pass's, or a pass by hand)."""
import os
import sys
from datetime import timedelta

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import channel  # noqa: E402
import prwatch  # noqa: E402
import selfnews  # noqa: E402
import selfreview  # noqa: E402

CHANNEL = "channel"                                    # the channel's review: its own start and findings files


def load(path, default):
    """background.load(): the JSON in `path` when it is of default's type, else default."""
    import background                                     # here, not at the top: it imports this
    return background.load(path, default)


def sessions_of(config):
    """The background sessions' records (bin/background.py)."""
    import background
    return load(background.home(config, "sessions.json"), {})


def private_pass(sessions, repo_name, number):
    """The record of the private pass of this PR that runs now (not its window left open for questions, not a conflict
    pass), or None."""
    return next((record for record in sessions.values()
                 if isinstance(record, dict) and record.get("private") and not record.get("passEndedAt")
                 and not record.get("conflict")
                 and record.get("repo") == repo_name and str(record.get("pr")) == str(number)), None)


def reads_now(config, repo_name, number, sessions=None, claims=None, in_channel=True):
    """(head, text): what the review of this PR that runs now reads, (None, None) when none runs or it has not read the
    PR yet. A private review: the head and the title-and-description hash its self-start read; else (in_channel) the
    channel's review reading a push (channel_reads()); someone else's PR: the head of its live claim, text None."""
    sessions = sessions_of(config) if sessions is None else sessions
    running = private_pass(sessions, repo_name, number)
    if running is not None:
        return running.get("head"), running.get("text")
    reading = channel_reads(config, repo_name, number) if in_channel else (None, None)
    if reading[0]:
        return reading
    claims = prwatch.live_claims(config) if claims is None else claims
    claim = claims.get((repo_name, int(number))) if str(number).isdigit() else None
    return (claim or {}).get("head"), None


def of_pass(config, record):
    """(head, text) the pass of this session record reads, read before its end (a Stop, its time limit, its death):
    what drop_hidden() takes off with it; never the channel's reading."""
    return reads_now(config, record.get("repo"), record.get("pr"), {"pass": record}, in_channel=False)


def already_read(running, head, text=None):
    """True when the review that runs now (reads_now()) reads `head` (whole, or its first 7) and, for a private review,
    the same title and description (`text`): a queue entry for them would only be dropped at its start."""
    have, read = running
    return bool(have and head and len(head) >= 7 and have.startswith(head) and (not text or read == text))


def entry_reads(config, entry):
    """(head, text) a queue entry is for: its own (kept since this rule), else for a private review from before it the
    newest the watcher put in line (the record's pushSeen and textSeen, or the head first seen); else (None, None)."""
    if entry.get("head"):
        return entry["head"], entry.get("text")
    if not entry.get("private"):
        return None, None
    record = selfreview.read(config, entry.get("repo"), entry.get("pr")) or {}
    if record.get("head"):
        return record.get("pushSeen") or record["head"], record.get("textSeen")
    return load(selfnews.seen_path(config, entry.get("repo"), entry.get("pr")), {}).get("head"), None


def open_channel(config, repo_name, number):
    """The PR's channel while it is open (not closing, not the note of a closed one), else None."""
    record = channel.opened(config, repo_name, number)
    return record if record and not record.get("closing") and not record.get("closed") else None


def channel_reads(config, repo_name, number, now=None):
    """(head, text) the review answering on the PR's channel reads now: its start file (bin/channelread.py), while the
    channel it was started in is open and answered by the same session (one that ended has left it: the channels'
    turn says so within a minute), for a pass's time limit (auto_review.session_minutes) at most; else (None, None)."""
    begun = load(selfreview.start_path(config, repo_name, number, CHANNEL), {})
    try:
        at = prwatch.parse_stamp(begun["at"])
    except (KeyError, TypeError, ValueError):
        return None, None
    import background
    held = open_channel(config, repo_name, number)
    limit = timedelta(minutes=background.minutes(config, "session_minutes"))
    if not held or held.get("name") != begun.get("channel") or held.get("session") != begun.get("session") \
            or held.get("left") or (now or prwatch.clock()) >= at + limit:
        return None, None
    return begun.get("head"), begun.get("text")


def channel_busy(config):
    """{"web#77", ...}: the PRs whose channel's review reads a push now: no private review of them starts meanwhile."""
    return {f"{record['repo']}#{record['pr']}" for record in channel.records(config).values()
            if record.get("repo") and str(record.get("pr", "")).isdigit()
            and channel_reads(config, record["repo"], record["pr"])[0]}
