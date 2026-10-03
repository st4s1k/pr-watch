"""Open channel and Send to channel on a My PRs card, on the server: which PR of yours, its private review, and what
the press may do (bin/channel.py opens a channel, bin/channelsend.py sends findings into it). The review joins after
the answer when "join" says so (server.py's join_channel)."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "bin"))
import background  # noqa: E402
import channel  # noqa: E402
import channelsend  # noqa: E402
import selfreview  # noqa: E402


class Refused(Exception):
    """What the press cannot do, in the toast's words."""


def target(config, repos, request):
    """(repo, number, pr, review, the review's folder) of the press (repos: the dashboard's last read of GitHub, each
    with "mine"); Refused when it is not an open PR of yours with open findings, or its review runs now."""
    name, number = str(request.get("repo") or ""), request.get("pr")
    repo = next((entry for entry in config["repos"] if entry["name"] == name), None)
    if repo is None or not isinstance(number, int):
        raise Refused("which PR?")
    pr = next((pr for entry in repos if entry.get("name") == name for pr in entry.get("mine") or []
               if pr.get("number") == number), None)
    if pr is None:
        raise Refused(f"{name} #{number} is not one of your open PRs")
    review = selfreview.read(config, name, number) or {}
    if not any(isinstance(f, dict) and not f.get("mark") for f in review.get("findings") or []):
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
    return ok, message, record and dict(record, opened=opened, join=opened or bool(record.get("left")))
