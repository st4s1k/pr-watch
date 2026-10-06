#!/usr/bin/python3
"""Findings reach the session that fixes them by themselves: a private review that leaves open findings opens its
PR's channel (bin/channel.py), as Open channel on the card does, while auto_review.open_channel is on (the default).

- reviewed(): selfreview.end() calls it with the new record: an open channel hears the result (channeltalk.result());
  with none open and a finding left open, the channel opens, marked "auto", one per PR.
- due_joins(): the channels' turn (channeljoin.settle_channels()): the review that found them joins such a channel
  once its pass has ended. The turn only claims the join (once, under the channels' lock) and starts this script's
  join in a process of its own: the turn runs under the sessions' lock, which the join takes too, and the page's read
  runs the turn as well (channeljoin.join_channel(): typed into its window, else reopened with its memory).
With the PR's own Auto-fix on (bin/autofix.py), a Claude session open in a clone of that repo, on that PR's branch,
hears of it from pr-watch's hook (bin/channelhint.py) and joins by the open-channel skill's rule.

    channelauto.py join <repo> <pr>    the review joins its PR's channel (what due_joins() starts)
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
import channeltalk  # noqa: E402
import channelwords  # noqa: E402
import prwatch  # noqa: E402

SOURCE = "channels"                                    # in the Errors panel
JOIN_AGAIN = timedelta(minutes=10)                     # a join that said nothing by then (its process died): again


def on(config):
    """auto_review.open_channel: on unless turned off."""
    return (config.get("auto_review") or {}).get("open_channel", True) is not False


def reviewed(config, repo, number, record, now=None):
    """A private review recorded `record`: its result goes into the PR's open channel; with none open, the setting on
    (or the PR's own Auto-fix: bin/autofix.py, its new findings go by themselves) and a finding left open, the channel
    opens by itself. Returns the record of the channel it opened, or None. Never
    raises: the review is recorded already, and its pass must end."""
    try:
        return open_after(config, repo, number, record, now)
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo['name']} #{number}: the channel for the private review's findings "
                       f"did not open: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       fix_hint="Open channel on its My PRs card opens it.", state_dir=config["state_dir"])
        return None


def open_after(config, repo, number, record, now):
    if channeltalk.result(config, repo["name"], number, record, now) \
            or not (on(config) or autofix.active(config, repo["name"], number)) \
            or not channelwords.open_findings(record):
        return None
    if not (channel.opened(config, repo["name"], number) or {"closed": True}).get("closed"):
        return None                                       # one closing still waits for its acks: the next review opens
    import background                                     # here, not at the top: it imports selfreview, which imports this
    live = background.load(background.home(config, "sessions.json"), {}).get(background.session_name(repo["name"], number))
    live = live if isinstance(live, dict) else {}
    opened = channel.open_channel(config, repo, number, record.get("title"), record, live.get("copy") or live.get("where"),
                                  now, more={"auto": True})
    if opened.get("already"):
        return None
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: channel {opened['name']} opened by itself: "
                       f"{len(channelwords.open_findings(record))} open findings; the review joins once its pass has ended")
    return opened


def join_due(record, now):
    """True for a channel opened by itself that the review has not joined, and is not joining now."""
    return bool(record.get("auto")) and not any(record.get(key) for key in ("closing", "joined", "joinWhy", "left")) \
        and not (record.get("joining") and now < prwatch.parse_stamp(record["joining"]) + JOIN_AGAIN)


def due_joins(config, now, start=None):
    """The channels' turn: each channel opened by itself that nobody joined yet gets the review that found them, once
    no pass of that PR's private review runs: claimed once (two turns side by side: one join), then joined by a
    process of its own (start(repo, pr), else spawn()). Returns what to log."""
    import background                                     # here, not at the top: it imports selfreview, which imports this
    sessions, said = background.load(background.home(config, "sessions.json"), {}), []
    for record in list(channel.records(config).values()):
        if not join_due(record, now):
            continue
        running = sessions.get(background.session_name(record["repo"], record["pr"]))
        if isinstance(running, dict) and not running.get("passEndedAt"):
            continue                                      # its pass still runs: it joins at a later turn
        if channel.once(config, record["repo"], record["pr"], lambda kept: join_due(kept, now),
                        {"joining": channel.stamp(now)}):
            (start or spawn)(record["repo"], record["pr"])
            said.append(f"{record['repo']} PR {record['pr']}: the review joins channel {record['name']}, opened by itself")
    return said


def spawn(repo_name, number):
    """This script's join, in a process of its own that outlives the turn (a watcher cycle ends at once)."""
    subprocess.Popen([sys.executable, "-B", os.path.abspath(__file__), "join", repo_name, str(int(number))], cwd=HERE,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                     start_new_session=True)


def main():
    args = sys.argv[1:]
    if len(args) != 3 or args[0] != "join" or not args[2].isdigit():
        sys.exit(__doc__)
    import channeljoin                                    # here: it imports this module
    config, repo_name, number = prwatch.load(), args[1], int(args[2])
    try:
        how, tmux, why = channeljoin.join_channel(config, repo_name, number)[:3]
    except Exception as failure:                          # said on the card and in Errors, and not tried again
        channel.joined(config, repo_name, number, None, None, f"the join failed: {prwatch.one_line(failure, 160)}")
        prwatch.report(SOURCE, "error", f"{repo_name} #{number}: the review did not join the channel that opened by "
                       f"itself: {prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       fix_hint="Close the channel on its My PRs card and open it again.", state_dir=config["state_dir"])
        return
    prwatch.log_action(config["state_dir"], f"{repo_name} PR {number}: " + channeljoin.said(how, tmux, why))


if __name__ == "__main__":
    main()
