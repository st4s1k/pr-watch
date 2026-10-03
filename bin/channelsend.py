#!/usr/bin/python3
"""Send to channel on a My PRs finding, and Send all to channel at the card's foot: the findings you pick go into
the PR's channel (bin/channel.py) as one message from the review side, each by its id, in the words of Copy as
prompt (what is wrong and a suggested fix, never a step).

With no channel open, the press opens one first, as Open channel does, with only what was sent as its first message
(the page copies its join line). A finding sent waits for the channel's answer: until a message from another side
names its id (not the review's, not pr-watch's, not an ack, leave or close), the card shows "sent 20:58" and a second
press sends nothing ("Already in api-199 since 20:58"). Once answered, the review's session marks it (bin/selfmark.py).
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import channel  # noqa: E402
import channelfile  # noqa: E402
import channeltalk  # noqa: E402
import prwatch  # noqa: E402

FROM_CARD = "(Sent from PR Watch's My PRs card.)"      # the review's session reads it was not its own message


def live(record):
    """True for a channel that is open: not closing, not the note of a closed one."""
    return bool(record) and not record.get("closing") and not record.get("closed")


def names(text, key):
    """True when a message's text names a finding's id as a word ("f1", never "f10")."""
    return re.search(rf"(?<![\w-]){re.escape(key)}(?![\w-])", text) is not None


def unanswered(record):
    """{finding id: when it was sent} of the findings sent to this open channel that no other side's message names
    since (not the review's, not pr-watch's, not an ack, leave or close)."""
    sent = (record or {}).get("sent") or {}
    if not live(record) or not sent:
        return {}
    said = channelfile.messages(record["file"])

    def answered(key, after):
        return any(who not in (channel.ALIAS, channelfile.CLOSER) and channelfile.word(what) not in channeltalk.SAYS
                   and names(f"{what}\n{body}", key) for who, _, what, body in said[after:])
    return {key: item["at"] for key, item in sent.items()
            if isinstance(item, dict) and not answered(key, item.get("after", 0))}


def waiting(config, repo_name, number):
    """The card's: unanswered() of the PR's channel."""
    return unanswered(channel.opened(config, repo_name, number))


def message(findings, number):
    """(what, body) of one send: the findings by id, then a line saying where it came from."""
    ids = ", ".join(str(item["id"]) for item in findings)
    what = (f"finding {ids} of the private review of #{number}" if len(findings) == 1
            else f"{len(findings)} findings of the private review of #{number}: {ids}")
    return what, f"{channel.by_id(findings)}\n\n{channel.ASK_LINE} {FROM_CARD}"


def marks(findings, now, after):
    """The record's "sent" for findings sent now, after the file's first `after` messages."""
    return {str(item["id"]): {"at": channel.stamp(now), "after": after} for item in findings}


def into_open(config, repo_name, number, picked, now):
    """Under the channels' lock: the picked findings not waiting already go into the open channel as one message.
    (record or None when it closed meanwhile, the ones sent, {id: when} of the ones waiting already)."""
    with channel.locked(config):
        data = channel.records(config)
        record = data.get(channel.key_of(repo_name, number))
        if not live(record):
            return None, [], {}
        there = unanswered(record)
        fresh = [item for item in picked if str(item["id"]) not in there]
        if fresh:
            what, body = message(fresh, number)
            if not channeltalk.append(record["file"], now, channel.ALIAS, repo_name, what, body):
                return None, [], {}
            record.setdefault("sent", {}).update(marks(fresh, now, len(channelfile.sent(record["file"]))))
            channel.save(config, data)
        return record, fresh, there


def send(config, repo, number, title, review, review_folder, ids=None, now=None):
    """Sends the open findings named by ids (None: every open one) to the PR's channel, opening it when none is open:
    (ok, message, record, opened)."""
    now = now or prwatch.clock()
    name = repo["name"]
    open_ones = [item for item in (review or {}).get("findings") or [] if isinstance(item, dict) and not item.get("mark")]
    picked = open_ones if ids is None else [item for item in open_ones if str(item.get("id")) in ids]
    if not picked:
        return False, (f"{name} #{number}: no open finding {', '.join(ids)}" if ids
                       else f"{name} #{number}: no open findings to send"), None, False
    if not live(channel.opened(config, name, number)):
        what, body = message(picked, number)
        record = channel.open_channel(config, repo, number, title, dict(review, findings=picked), review_folder, now,
                                      said=(what, body), more={"sent": marks(picked, now, 1)})
        if not record.get("already"):
            prwatch.log_action(config["state_dir"], f"{name} PR {number}: sent {what} to channel {record['name']}")
            return (True, f"Sent to {record['name']}, a new channel: copied {record['line']}, paste it in a session "
                          f"open in {name}", record, True)
    record, fresh, there = into_open(config, name, number, picked, now)
    if record is None:
        return False, f"{name} #{number}: the channel closed meanwhile; press again to open a new one", None, False
    if not fresh:
        since = min(there[str(item["id"])] for item in picked)
        return True, f"Already in {record['name']} since {prwatch.when(since, now)}", record, False
    prwatch.log_action(config["state_dir"], f"{name} PR {number}: sent {message(fresh, number)[0]} to channel "
                                            f"{record['name']}")
    kept = [str(item["id"]) for item in picked if str(item["id"]) in there]
    return True, f"Sent to {record['name']}" + (f" ({', '.join(kept)} already there)" if kept else ""), record, False
