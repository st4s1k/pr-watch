#!/usr/bin/python3
"""Auto-fix, per PR: a switch on each My PRs card with open findings (or with its own on), shown while Enable Auto-fix
(auto_fix.on, the switch next to My PRs' title) is on; off by default. On, pr-watch sends that PR's open findings (none
marked Done, Not relevant, Left as is or fixed locally) to the Claude session on its branch now
(dashboard/minechannel.py), then each new wave of that PR by itself (bin/channelcarry.py, bin/devtell.py, the hook:
bin/channelhint.py), to fix them, run the repo's tests and stage the change; never a commit or a push. Off, nothing goes
to your sessions by itself for that PR; Send to channel still tells them, to read. Kept per PR in
<state_dir>/autofix.json ({"<repo>#<PR>": true}); each flip a settings.log line.

The maintainer: "autofix should be per PR ... so that I would have some time to review the findings, maybe make some
decisions on some of them, dismiss some of them", then "I think the button on the card should say Auto-fix or
something like that, cause Fix may imply only this round of issues", "can be a toggle".
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import channel  # noqa: E402
import channelwords  # noqa: E402
import prwatch  # noqa: E402

FILE = "autofix.json"                                  # in the state folder
SAID = "config changed: auto_fix of {repo} #{pr}: {old} → {new} ({by})"   # settings.log: the Activity panel's


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    """{"<repo>#<PR>": True} of the PRs whose Auto-fix is on."""
    try:
        with open(path(config)) as source:
            data = json.load(source)
        return {key: True for key, value in data.items() if value is True} if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def active(config, repo_name, number, kept=None):
    """True when pr-watch tells the session on this PR's branch each new finding by itself: Enable Auto-fix on, and
    the PR's own Auto-fix on (kept: read(), when several PRs are asked at once)."""
    return channelwords.auto_fix(config) and \
        (read(config) if kept is None else kept).get(channel.key_of(repo_name, number)) is True


def card(config, repo_name, number):
    """The card's switch: {"on": the PR's Auto-fix}, or None while Enable Auto-fix is off (no switch)."""
    return {"on": active(config, repo_name, number)} if channelwords.auto_fix(config) else None


def put(config, repo_name, number, on, by):
    """The PR's Auto-fix set, under the channels' lock, and said in settings.log when it changed; True when it did."""
    key = channel.key_of(repo_name, number)
    with channel.locked(config):
        kept = read(config)
        if kept.get(key, False) is on:
            return False
        kept.pop(key, None)
        prwatch.write_json(path(config), {**kept, **({key: True} if on else {})})
    prwatch.log_action(config["state_dir"], SAID.format(repo=repo_name, pr=int(number), old=str(not on).lower(),
                                                        new=str(on).lower(), by=by), prwatch.SETTINGS_LOG)
    return True
