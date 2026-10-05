#!/usr/bin/python3
"""What pr-watch says by itself in a PR's channel (bin/channel.py), so no side waits on nobody.

- result(): every private review of a PR whose channel is open posts its result there, as review → <the repo>: new,
  fixed and still open, each by id, in the words of Copy as prompt (selfreview.end()); the new ones count as sent.
- marked(): a finding you mark on the card is final; the open channel hears it from pr-watch, so the review never
  marks it again and the other side knows.
- turn(): the channels' turn (channeljoin.settle_channels()): a review side whose session ended gets its leave line
  ("review → all: leave"), and the card says so; a message to the review with no answer for NO_ANSWER min gets one
  line from pr-watch, which the card shows; a channel whose PR has no open finding left is closed (the close line,
  the acks, then its session), and the card says why.
"""
import os
import sys
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import channel  # noqa: E402
import channelfile  # noqa: E402
import channelwords  # noqa: E402
import prwatch  # noqa: E402

NO_ANSWER = 5                                          # min: a message to the review with no answer gets one line
SAYS = ("ack", "leave", "close")                       # lines that ask for no answer
COME_BACK = "Open channel on the card brings it back"


def append(path, now, sender, to, what, body=""):
    """One message at the end of a channel file; False when it is gone."""
    try:
        with open(path, "a") as out:
            out.write(f"\n### [{channel.local_time(now)}] {sender} → {to}: {what}\n" + (f"\n{body.rstrip()}\n" if body else ""))
        return True
    except OSError:
        return False


def result(config, repo_name, number, record, now=None):
    """A private review's result into the PR's open channel: what is new, fixed and still open, by id; the new ones
    count as sent (bin/channelsend.py: the card offers no Send for them until the other side answers). False when no
    channel is open."""
    if not isinstance(record, dict):
        return False
    now = now or prwatch.clock()
    findings = channelwords.open_findings(record)
    new = [item for item in findings if item.get("since") == "new"]
    left = [item for item in findings if item.get("since") != "new"]
    fixed = record.get("fixed") or [] if record.get("previousHead") else []
    parts = [channelwords.by_id(new)] if new else []
    parts += [f"Still open: {', '.join(item['id'] for item in left)}"] if left else []
    parts += [f"Fixed: {', '.join(str(item.get('id')) for item in fixed)}"] if fixed else []
    head = str(record.get("head") or "")[:7]
    what = f"private review at {head}: {len(new)} new, {len(fixed)} fixed, {len(left)} still open"
    with channel.locked(config):                          # the message and its marks together, as a press sends
        data = channel.records(config)
        ours = data.get(channel.key_of(repo_name, number))
        if not ours or ours.get("closing") or not append(ours["file"], now, channel.ALIAS, ours["repo"], what,
                                                         "\n\n".join(parts) or "Nothing left open."):
            return False
        if new:
            ours.setdefault("sent", {}).update(channel.sent_marks(new, now, len(channelfile.sent(ours["file"]))))
            channel.save(config, data)
    return True


def marked(config, repo_name, number, finding, mark, now=None):
    """A mark set by hand on the card into the PR's open channel, from pr-watch to all. False when none is open."""
    ours = channel.opened(config, repo_name, number)
    if not ours or ours.get("closing"):
        return False
    what = f"{finding} marked {mark} on the card by the person: final" if mark else f"{finding} open again, set on the card"
    return append(ours["file"], now or prwatch.clock(), channelfile.CLOSER, "all", what,
                  "A mark set by hand is final: the review does not change it. (Written by pr-watch.)" if mark else "")


def nothing_left(review):
    """Why a channel has nothing left to talk about (its PR's review has no open finding), else ""."""
    head = str((review or {}).get("head") or "")[:7]
    findings = [item for item in (review or {}).get("findings") or [] if isinstance(item, dict)]
    if not head or any(not item.get("mark") for item in findings):
        return ""
    import selfreview                                     # here, not at the top: it imports channelauto, which imports this
    local = [str(item.get("id")) for item in findings if item.get("mark") == selfreview.LOCALLY]
    if local:
        return (f"ready to push: {', '.join(local)} fixed locally against {head}, nothing left open; a push of exactly "
                "that change needs no new review")
    return (f"every finding is marked done or not relevant at {head}" if findings
            else f"all fixed at {head}" if review.get("fixed") else f"nothing open at {head}")


def unanswered(path, now):
    """(who, since) of a message to the review with no answer for NO_ANSWER min, else None."""
    messages = channelfile.sent(path)
    last = channelfile.last_message(path)
    if not messages or not last or not last.get("at"):
        return None
    who, to, what = messages[-1]
    if to != channel.ALIAS or who in (channel.ALIAS, channelfile.CLOSER) or channelfile.word(what) in SAYS:
        return None
    since = prwatch.parse_stamp(last["at"])
    return (who, since) if now >= since + timedelta(minutes=NO_ANSWER) else None


def no_answer_why(record):
    """Why the review has not answered, as the no-answer line says it."""
    if record.get("left"):
        return "its session ended"
    if record.get("joined") == channel.NOT_SENT:          # its join line waits in its window
        return record["joinWhy"]
    if not record.get("joined"):
        return f"nobody joined: {record['joinWhy']}" if record.get("joinWhy") else "it is still joining"
    return f"its session runs but did not answer ({'busy' if record.get('carried') else 'busy, or its watch stopped'}" \
        "): Open terminal shows it"


def turn(config, now, answering, review_of, pending):
    """The channels' turn: the leave line of a review side whose session ended (answering(record): its session still
    runs in its window; None: tmux cannot tell now), the line for a message with no answer, the close of a channel with
    nothing left (review_of(repo, pr): its private review; never while pending(repo, pr): a private review of it runs
    or is queued, whose result goes into the channel). Returns what to log."""
    said = []
    for record in channel.records(config).values():
        if record.get("closing"):
            continue
        repo_name, number = record["repo"], record["pr"]
        why = "" if pending(repo_name, number) else nothing_left(review_of(repo_name, number))
        if why:
            channel.close(config, repo_name, number, why, now)
            said.append(f"{repo_name} PR {number}: channel {record['name']} closed: {why}")
            continue
        if record.get("joined") not in (None, channel.NOT_SENT) and record.get("tmux") and answering(record) is False:
            if channel.left(config, repo_name, number, record.get("session"), now):
                append(record["file"], now, channel.ALIAS, "all", "leave",
                       f"Its session ended; {COME_BACK}. (Written by pr-watch.)")
                said.append(f"{repo_name} PR {number}: the review that answered on channel {record['name']} ended")
            continue
        waiting = unanswered(record["file"], now)
        asked = channel.stamp(waiting[1]) if waiting else None   # once per message, also with two turns side by side
        if waiting and channel.once(config, repo_name, number, lambda kept: kept.get("unanswered") != asked,
                                    {"unanswered": asked}):
            who, since = waiting
            append(record["file"], now, channelfile.CLOSER, who,
                   f"no answer from {channel.ALIAS} since {channel.local_time(since)[11:]}: {no_answer_why(record)}")
            said.append(f"{repo_name} PR {number}: no answer on channel {record['name']} since {since}")
    return said
