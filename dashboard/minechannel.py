"""The channel presses on a My PRs card, on the server (action()): Open channel, Send to channel, the PR's Auto-fix
switch (bin/autofix.py), Close, and the channel box's Stop telling, Tell again and a session picked (bin/devtell.py).
Which PR of yours, its private review, and what the press may do (bin/channel.py opens a channel, bin/channelsend.py
sends findings into it, bin/channelcarry.py brings them to the session on the PR's branch). The review joins after
the answer when "join" says so (server.py's join_channel)."""
import os
import sys
import threading

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import autofix  # noqa: E402
import background  # noqa: E402
import channel  # noqa: E402
import channelcarry  # noqa: E402
import channelsend  # noqa: E402
import channelwords  # noqa: E402
import devsession  # noqa: E402
import devtell  # noqa: E402
import presence  # noqa: E402
import selfreview  # noqa: E402

ACTIONS = ("channel-open", "channel-send", "channel-autofix", "channel-close", "channel-tell")


class Refused(Exception):
    """What the press cannot do, in the toast's words."""


def yours(config, repos, request):
    """(repo, number, pr) of the press (repos: the cards the last check read, each with "mine"); Refused when it is not
    an open PR of yours."""
    name, number = str(request.get("repo") or ""), request.get("pr")
    repo = next((entry for entry in config["repos"] if entry["name"] == name), None)
    if repo is None or not isinstance(number, int):
        raise Refused("which PR?")
    pr = next((pr for entry in repos if entry.get("name") == name for pr in entry.get("mine") or []
               if pr.get("number") == number), None)
    if pr is None:
        raise Refused(f"{name} #{number} is not one of your open PRs")
    return repo, number, pr


def target(config, repos, request):
    """(repo, number, pr, review, the review's folder) of the press; Refused when it is not an open PR of yours with
    open findings, or its review runs now."""
    repo, number, pr = yours(config, repos, request)
    name = repo["name"]
    review = selfreview.read(config, name, number) or {}
    if not channelwords.open_findings(review):
        raise Refused(f"{name} #{number}: no open findings to talk about")
    live = background.listing(config)["sessions"].get(f"{name}#{number}")
    if live and live.get("phase") == "reviewing":
        raise Refused(f"{name} #{number}: its review runs now; open the channel once it is done")
    last = background.latest(config, name, number) or {}
    return repo, number, pr, review, last.get("copy") or last.get("where") or (live or {}).get("where")


def open_channel(config, repos, request):
    """Open channel: (ok, message, record); the record's "join": the review joins (a new channel, or one it left)."""
    try:
        repo, number, pr, review, folder = target(config, repos, request)
    except Refused as why:
        return False, str(why), None
    record = channel.open_channel(config, repo, number, pr.get("title"), review, folder)
    record = dict(record, join=not record.get("already") or bool(record.get("left")))
    if record.get("already"):
        return True, f"Channel {record['name']} is open already: copied its join line" + (
            ", and the review joins again" if record.get("left") else ""), record
    return True, f"Channel {record['name']} opened: copied {record['line']}, paste it in a session open in {repo['name']}", record


def send(config, repos, request):
    """Send to channel (an "id": that finding; none: every open one): (ok, message, record); the record's "opened": a
    new channel (the page copies its join line), "join": the review joins (a new channel, or one it left)."""
    try:
        repo, number, pr, review, folder = target(config, repos, request)
    except Refused as why:
        return False, str(why), None
    ids = None if request.get("id") is None else [str(request["id"])]
    ok, message, record, opened = channelsend.send(config, repo, number, pr.get("title"), review, folder, ids)
    if ok:
        message += told_too(config, repo["name"], request, record)
    return ok, message, record and dict(record, opened=opened, join=opened or bool(record.get("left")))


def auto_fix(config, repos, request):
    """A PR's own Auto-fix switch (bin/autofix.py; "on": true or false): (ok, message, record). On, its open findings
    go to the Claude session on its branch now (owed to it, in its channel, opened as Open channel opens one when none
    is: the record's "join"), then each new wave by itself; off, nothing more by itself. While its review runs, or
    with nothing open, only the switch moves: what comes next goes by itself."""
    try:
        repo, number, _ = yours(config, repos, request)
    except Refused as why:
        return False, str(why), None
    name, on = repo["name"], request.get("on") is True
    if not channelwords.auto_fix(config):
        return False, f"{name} #{number}: Enable Auto-fix is off, next to the My PRs title", None
    autofix.put(config, name, number, on, "dashboard: its My PRs card")
    if not on:
        return True, f"{name} #{number}: Auto-fix off: nothing goes to its Claude session by itself", None
    try:
        repo, number, pr, review, folder = target(config, repos, request)
    except Refused:
        return True, f"{name} #{number}: Auto-fix on: each new finding goes to the Claude session on its branch", None
    record = channel.open_channel(config, repo, number, pr.get("title"), review, folder)
    ids = [str(item["id"]) for item in channelwords.open_findings(review) if item.get("id")]
    devtell.owe(config, name, number, ids)
    said = f"{name} #{number}: Auto-fix on: {', '.join(ids)} {'goes' if len(ids) == 1 else 'go'} to its Claude session " \
        "now, then each new finding"
    return True, said + hears(config, name, review.get("branch"), record), \
        dict(record, opened=False, join=not record.get("already") or bool(record.get("left")))


def carry(config, name, number):
    """What a press changed goes to the sessions now, in a thread of its own (a send takes up to a minute or two)."""
    threading.Thread(target=channelcarry.pressed, args=(config, name, number), daemon=True).start()


def told_too(config, name, request, record):
    """A Send press goes to the Claude session on the PR's branch as well: with the PR's Auto-fix on, as the channel's
    message (nothing to add); off, as findings owed to it (they may be in the channel already). What the toast adds."""
    number = request["pr"]
    if autofix.active(config, name, number):
        return ""
    review = selfreview.read(config, name, number) or {}
    ids = [request["id"]] if request.get("id") is not None else \
        [item["id"] for item in channelwords.open_findings(review) if item.get("id")]
    devtell.owe(config, name, number, ids)
    return hears(config, name, review.get("branch"), record)


def hears(config, name, branch, record):
    """Who on the PR's branch is told (the channel box's first), in the toast's words."""
    tell = devtell.of(config, name, record["pr"])
    there = devsession.ordered(devsession.on_branch(config, name, branch, presence.sessions(), {record.get("session")}),
                               tell.get("pick"), (tell.get("told") or {}).get("session"))
    if not there:
        return f"; no Claude session on {branch or 'its branch'} to tell"
    who = there[0]["name"] or "its Claude session"
    return f"; telling {who}" if there[0]["messaging"] else f"; {who} takes no session messages: Copy as prompt"


PRESSES = {"channel-open": open_channel, "channel-send": send, "channel-autofix": auto_fix}   # on a PR of yours


def mac_only(body, remote):
    """An answer as the page gets it: the phone's status (alone, or with an action's answer) has no picker of your
    sessions, whose rows show what you typed in them."""
    if not remote or not isinstance(body, dict):
        return body
    if isinstance(body.get("status"), dict):
        return dict(body, status=mac_only(body["status"], remote))
    if not any((pr.get("channel") or {}).get("tell") for pr in body.get("myPrs") or []):
        return body
    strip = lambda tell: {key: value for key, value in tell.items() if key != "sessions"}   # noqa: E731
    return dict(body, myPrs=[dict(pr, channel=dict(pr["channel"], tell=strip(pr["channel"]["tell"])))
                             if (pr.get("channel") or {}).get("tell") else pr for pr in body["myPrs"]])


def action(config, repos, request, remote):
    """One channel press (ACTIONS) on a PR of the last read (repos): (HTTP code, its answer, whether the review joins
    now). It starts and types into sessions: on the Mac only. A Send goes to the session on the PR's branch at once
    (a press is yours: also with the PR's Auto-fix off), and so do the open findings when its Auto-fix goes on."""
    if remote:
        return 400, {"ok": False, "message": "Channels open and close only on the Mac itself."}, False
    act, name = request.get("action"), str(request.get("repo") or "")
    if act in PRESSES:
        ok, message, record = PRESSES[act](config, repos, request)
        if ok and act != "channel-open":
            carry(config, name, request["pr"])
        return 200 if ok else 400, {"ok": ok, "message": message, **({
            "name": record["name"], "line": record["line"], "opened": record.get("opened", False)} if record else {})}, \
            bool(ok and record and record.get("join"))
    try:
        number = int(request.get("pr"))
    except (TypeError, ValueError):
        return 400, {"ok": False, "message": "which PR?"}, False
    if act == "channel-tell":
        ok, message = devtell.press(config, name, number, request.get("do"), request.get("session"),
                                    request.get("name"))
        if ok:
            carry(config, name, number)
    else:
        ok = channel.close(config, name, number, "closed on its card")
        message = f"{name} #{number}: channel closed" if ok else f"{name} #{number}: no channel open"
    return 200 if ok else 400, {"ok": ok, "message": message}, False
