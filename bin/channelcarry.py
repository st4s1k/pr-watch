#!/usr/bin/python3
"""pr-watch carries a channel's messages, so no side watches its file (Claude Code ends every watch after 30 min at
most, and only a turn of that session starts it again): what the side that fixes writes to the review (or to all) is
typed into the review's window (bin/paneinput.py; a review that left joins again and reads the log), and what the
review and pr-watch write to that side goes to the Claude session on the PR's branch through Claude Code's messaging
(bin/devsession.py, bin/devtell.py): with the PR's Auto-fix on (bin/autofix.py), the open findings when a session is
first told (or you turn it on), then each new message; off, only the findings you send from the card (Send to
channel). The one told stays the one told
while it is on the branch, unless you pick another. Only the channels pr-watch opened since ("carried" in their
record; their file says so in place of the watch).

- due(): the channels' turn: a channel with a message past its cursor, something owed (Stop telling, a Send) or,
  with the PR's Auto-fix on, a session on the branch to tell gets one run (claimed once: two turns side by side start one).
- plan(): what goes to your side, as a plain function; run(): the run; spawn() starts it in a process of its own,
  pressed() at once after a press on the card.

    channelcarry.py run <repo> <pr>
"""
import os
import subprocess
import sys
import traceback
from datetime import timedelta

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import autofix  # noqa: E402
import channel  # noqa: E402
import channelauto  # noqa: E402
import channelfile  # noqa: E402
import channelwords  # noqa: E402
import devsession  # noqa: E402
import devtell  # noqa: E402
import paneinput  # noqa: E402
import presence  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402

SOURCE = "channels"                                    # in the Errors panel
CLAIM_AGAIN = timedelta(minutes=5)                     # a run that said nothing by then (its process died): again
JOIN_AGAIN = timedelta(minutes=10)                     # a review that left is asked to join again at most this often
JOINED = ("open session", "reopened", "fresh")         # the review answers in its window
QUIET = ("ack", "leave")                               # lines your session is not told
REVIEW = ("pr-watch brings {count} from channel {name} ({file}); nobody watches the file, so answer in it as before:"
          "\n\n{messages}")


def to_review(messages):
    """The messages of the side that fixes to the review (or to all), an ack aside."""
    return [one for one in messages if one[0] not in (channel.ALIAS, channelfile.CLOSER)
            and one[1] in (channel.ALIAS, "all") and channelfile.word(one[2]) != "ack"]


def to_you(record, messages):
    """What goes to your session with Auto-fix on: the review's and pr-watch's messages to your side (or to all), acks
    and leaves aside."""
    return [one for one in messages if one[0] in (channel.ALIAS, channelfile.CLOSER)
            and one[1] in (record["repo"], "all") and channelfile.word(one[2]) not in QUIET]


def claimable(record, now):
    return not record.get("carrying") or now >= prwatch.parse_stamp(record["carrying"]) + CLAIM_AGAIN


def due(config, now, start=None, found=None, look=None):
    """The channels' turn: each carried channel with something to carry gets one run, claimed once: in a process of
    its own (start(repo, pr), else spawn()) when it has something slow to do (a message to type into the review's
    window, or one for a session on the branch), else here (its cursor moves past what nobody takes). A session on
    the branch is looked for (git) only while the one told no longer runs or another was picked. A message sent long
    enough ago is delivered or not (devtell.settle()). Returns what to log; a failure is one warning, never the
    turn's."""
    said, listed = [], {}

    def sessions():                                       # Claude Code's list, read once per turn and only if needed
        if "found" not in listed:
            listed["found"] = presence.sessions() if found is None else found
        return listed["found"] or []
    try:
        devtell.settle(config, now)
        fixing, tells = autofix.read(config), devtell.read(config)
        for record in list(channel.records(config).values()):
            if not record.get("carried") or record.get("closed") or not claimable(record, now):
                continue
            auto = autofix.active(config, record["repo"], record["pr"], fixing)
            tell = tells.get(channel.key_of(record["repo"], record["pr"])) or {}
            new = channelfile.messages(record["file"])[record.get("carry", 0):]
            owed = bool(new or tell.get("owed") or tell.get("findings"))
            told = (tell.get("told") or {}).get("session")
            if not owed and (not auto or record.get("closing") or told in {one["session"] for one in sessions()}
                             and tell.get("pick") in (None, told)):
                continue
            planned = plan(config, record, tell, new, sessions_on_branch(config, record, sessions(), look))
            typing = record.get("joined") in JOINED and record.get("tmux") and to_review(new)
            if not (owed or planned) or not channel.once(config, record["repo"], record["pr"],
                                                         lambda kept: claimable(kept, now),
                                                         {"carrying": channel.stamp(now)}):
                continue
            if planned or typing:
                (start or spawn)(record["repo"], record["pr"])
            else:
                said += run(config, record["repo"], record["pr"], now, found=sessions(), look=look)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"pr-watch could not carry the channels' messages: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(), state_dir=config["state_dir"])
    return said


def review_side(config, record, items, now, type_into=None, join=None):
    """The messages for the review typed into its window; a review that left joins again (and reads the log); one
    still joining reads it when it joins. Returns what to log."""
    if not items:
        return []
    import channeljoin                                    # here: it imports this module
    repo_name, number = record["repo"], record["pr"]
    text = REVIEW.format(count=f"{len(items)} new message{'' if len(items) == 1 else 's'}", name=record["name"],
                         file=record["file"], messages=channelwords.as_text(items))
    if record.get("joined") in JOINED and record.get("tmux") and channeljoin.answering(config, record):
        log = presence.transcript(record["session"]) if record.get("session") else None
        typed = (type_into or paneinput.type_into)(record["tmux"], text, log, paneinput.size(log))
        return [f"{repo_name} PR {number}: {len(items)} message(s) of channel {record['name']} typed into the "
                f"review's window (tmux {record['tmux']}): {typed}"]
    if record.get("left") and channel.once(
            config, repo_name, number, lambda kept: kept.get("left") and (
                not kept.get("rejoin") or now >= prwatch.parse_stamp(kept["rejoin"]) + JOIN_AGAIN),
            {"rejoin": channel.stamp(now)}):
        (join or channelauto.spawn)(repo_name, number)
        return [f"{repo_name} PR {number}: the review left channel {record['name']}; it joins again to answer"]
    return []


def plan(config, record, tell, new, sessions):
    """What goes to your side now, or None: (the session, what it is told in a few words, the message, the part of the
    telling it settles: "findings" or "owed"). In order: the findings a press owes (Send, or the PR's Auto-fix turned
    on: whatever the switch says now), the line owed to one you stopped telling, then with the PR's Auto-fix on the
    open findings for a session told the first time, else the new messages for your side. sessions: devsession.on_branch()'s. Writes and sends nothing."""
    auto, told = autofix.active(config, record["repo"], record["pr"]), (tell.get("told") or {}).get("session")
    review = selfreview.read(config, record["repo"], record["pr"]) or {}
    branch = review.get("branch") or ""
    sessions = devsession.ordered(sessions, tell.get("pick"), told)
    target = sessions[0] if sessions and sessions[0]["messaging"] else None   # else the hook's way, at its next prompt
    if tell.get("findings") and target:
        return target, ", ".join(tell["findings"]), devtell.first(record, review, branch, auto, tell["findings"]), \
            "findings"
    if tell.get("owed") == "stop":
        gone = next((one for one in sessions if one["session"] == tell.get("stopped") and one["messaging"]), None)
        return (gone, "stopped telling", devtell.stopped(record, branch), "owed") if gone else None
    if not target or not auto or tell.get("stopped") == target["session"]:
        return None
    if told != target["session"]:
        findings = channelwords.open_findings(review)
        ids = ", ".join(str(item.get("id")) for item in findings)
        return (target, ids, devtell.first(record, review, branch, auto), None) \
            if findings and not record.get("closing") else None
    items = to_you(record, new)
    return (target, prwatch.one_line(" · ".join(one[2] for one in items), 120),
            devtell.carried(record, branch, items, auto), None) if items else None


def your_side(config, record, new, now, sessions, send=None):
    """What plan() says goes to your side; what it cannot give (nobody there to take it) is dropped. Returns what to
    log."""
    repo_name, number = record["repo"], record["pr"]
    tell = devtell.of(config, repo_name, number)
    planned = plan(config, record, tell, new, sessions)
    settles = {planned[3]} if planned else {"findings", "owed"}
    if "findings" in settles and tell.get("findings"):
        devtell.owe(config, repo_name, number, tell["findings"], paid=True)
    if "owed" in settles and tell.get("owed"):
        devtell.change(config, repo_name, number, {"owed": None})
    return deliver(config, record, *planned[:3], now, send) if planned else []


def deliver(config, record, target, what, text, now, send=None):
    """One message to the session, and what came of it on the card (devtell.record_told() logs it)."""
    log = devtell.size(target["session"])
    status, notice = (send or devtell.send)(config, target, text)
    devtell.record_told(config, record, target, now, what, status, notice, log)
    return []


def run(config, repo_name, number, now=None, send=None, type_into=None, join=None, found=None, look=None):
    """One run for a PR's channel: the messages past its cursor carried to each side, then the cursor moves past them
    and the claim goes (also when a step fails). Returns what to log."""
    now = now or prwatch.clock()
    record = channel.opened(config, repo_name, number)
    if not record or not record.get("carried") or record.get("closed"):
        return []
    messages = channelfile.messages(record["file"])
    try:
        new = messages[record.get("carry", 0):]
        on_branch = sessions_on_branch(config, record, presence.sessions() if found is None else found, look)
        return review_side(config, record, to_review(new), now, type_into, join) \
            + your_side(config, record, new, now, on_branch, send)
    finally:                                              # this opening of the channel: a reopened one starts at 0
        channel.once(config, repo_name, number, lambda kept: (kept.get("file"), kept.get("openedAt"))
                     == (record["file"], record.get("openedAt")),
                     {"carry": max(len(messages), record.get("carry", 0)), "carrying": None})


def sessions_on_branch(config, record, found, look=None):
    """The sessions on the PR's branch (devsession.on_branch()), the channel's review aside."""
    branch = (selfreview.read(config, record["repo"], record["pr"]) or {}).get("branch")
    return devsession.on_branch(config, record["repo"], branch, found, {record.get("session")}, look)


def logged(config, repo_name, number):
    """run(), its lines in actions.log; a failure is one warning in Errors (the next turn tries what is left)."""
    try:
        for line in run(config, repo_name, number):
            prwatch.log_action(config["state_dir"], line)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: pr-watch could not carry its channel's messages: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(), state_dir=config["state_dir"],
                       repo=repo_name)


def pressed(config, repo_name, number):
    """A press on the card (Send, Stop telling, Tell again, a session picked): a run now, claimed as the turn claims
    one (the dashboard runs it in a thread of its own); with one running, the next turn does it."""
    now = prwatch.clock()
    if channel.once(config, repo_name, number, lambda kept: kept.get("carried") and not kept.get("closed")
                    and claimable(kept, now), {"carrying": channel.stamp(now)}):
        logged(config, repo_name, number)


def spawn(repo_name, number):
    """This script's run, in a process of its own that outlives the turn (a send takes up to a minute or two)."""
    subprocess.Popen([sys.executable, "-B", os.path.abspath(__file__), "run", repo_name, str(int(number))], cwd=HERE,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                     start_new_session=True)


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] != "run" or not args[2].isdigit():
        sys.exit(__doc__)
    logged(prwatch.load(), args[1], int(args[2]))


if __name__ == "__main__":
    main()
