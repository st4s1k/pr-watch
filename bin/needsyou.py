#!/usr/bin/python3
"""What waits for your decision on My PRs, plainly. A call is a finding gone to you ("your call": the review and your
session did not agree, bin/settle/), a teammate's comment your session left to you ("your call" with why:
bin/teamcomments/), a push of the settled fixes held by something only you can clear (bin/pushfixes.py: your checkout
off the PR's branch, or changes in it that are not the fixes), a dev session Auto-fix could not start
(bin/devstart.py: no clone, the branch gone, too many running), a conflict session that gave the conflict back or
could not push it (bin/conflictsession/), a check session that could not fix its check (bin/checksession/), or the
session told about the PR held by a prompt in its window (bin/promptwait.py: it waits for your approval). Each shows on its card (an amber
"needs your call" at the end of the first line, the card first in My PRs: dashboard/ui/needsyou/), in the page's
header ("Needs you · 2"), in the menu-bar icon's count and its panel (/api/summary: count()), and as one
notification when it is new (announce(), never again for the same one; a shared call, one session's prompt
that holds several PRs, never again on any PR).

Kept: <state_dir>/needsyou.json, {"<repo>#<PR>": {"shown": [<call key>, …]}}: the calls already notified. A call's
key is new each time: a finding's names when it went to you, a comment's when your session left it to you, a held
push its patch; a failed start's is its ticket and reason, so a start that fails again the same way is not notified
again; a prompt's is its session and when it began to wait.
"""
import os
import sys
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
import cardread  # noqa: E402
import devstart  # noqa: E402
from checksession import api as checksession  # noqa: E402
from conflictsession import api as conflictsession  # noqa: E402
import promptwait  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from core import files, pagelink  # noqa: E402
from fixpush import api as fixpush  # noqa: E402
from health import api as health  # noqa: E402
from settle import api as settle  # noqa: E402
from teamcomments import api as teamcomments  # noqa: E402
from thread import api as thread  # noqa: E402

FILE = "needsyou.json"                                 # in the state folder
SOURCE = "my PRs"                                      # in the Errors panel


def path(config):
    return os.path.join(config["state_dir"], FILE)


def of(config, repo_name, number, record=None, head=None, current=True, listed=None):
    """[{"key", "id", "text"}]: one PR's calls, the findings gone to you first, the teammates' comments left to you
    last; record: its private review (read when None), head: the PR's head (the review's when None: a push held at
    another head is not this one's); current False: that review is not of the head, so only the comments count;
    listed: Claude Code's session list, or a function that gives it (read here when None)."""
    state_dir = config["state_dir"]
    comments = teamcomments.calls(state_dir, repo_name, number)
    prompted = promptwait.call(config, repo_name, number, listed)   # whatever review: the session's prompt holds it
    if not current:
        return prompted + comments
    record = (selfreview.read(config, repo_name, number) or {}) if record is None else record or {}
    entries = settle.of(state_dir, repo_name, number)
    found = [{"key": f"call:{one}:{entries[one].get('at')}", "id": one,
              "text": f"{one}: {entries[one].get('why') or 'no agreement'}"}
             for one in settle.calls(record.get("findings") or [], entries)]
    held = fixpush.shown(fixpush.of(state_dir, repo_name, number), record, head or record.get("head"))
    if held and held["needs"]:
        found.append({"key": f"push:{record['local']['patch']}", "id": "", "text": held["text"]})
    return found + devstart.call(config, repo_name, number) + conflictsession.call(config, repo_name, number) \
        + checksession.call(config, repo_name, number) + prompted + comments


def count(config):
    """The calls of your open PRs on the last check's cards, those of a private review only when it is of each one's
    head, as its card shows them (dashboard/mine.py): the menu-bar icon's count, read from the state folder alone."""
    total, listed = 0, health.once()                   # Claude Code's session list: once, and only if a PR needs it
    for name, cards in cardread.load(config)["repos"].items():
        for pr in cards.get("mine") or []:
            record, head = selfreview.read(config, name, pr["number"]), pr.get("head") or ""
            current = selfreview.up_to_date(record, head)
            total += len(of(config, name, pr["number"], record, head, current, listed))
    return total


def announce(config, repo_name, number, listed=None):
    """One notification for each call of the PR not notified yet (the Notifications switch and the working hours
    decide, as for every notification); a shared one not notified on any PR either. listed: as of()'s. Never raises:
    what made the call is done already."""
    try:
        calls, key = of(config, repo_name, number, listed=listed), thread.key_of(repo_name, number)
        with files.locked(path(config)):
            data = files.read_tables(path(config))
            shown = set((data.get(key) or {}).get("shown") or [])   # a key is never made again: only today's stay
            anywhere = {one for kept in data.values() for one in (kept or {}).get("shown") or []}
            files.write_json(path(config), {**data, key: {"shown": sorted(call["key"] for call in calls)}})
        for call in calls:
            if call["key"] not in (anywhere if call.get("shared") else shown):
                prwatch.notify_by_rule(config, f"{repo_name} #{number} needs your call: {call['text']}",
                                       group=f"pr-watch-needs-you {key} {call['key']}",
                                       card=pagelink.card(repo_name, number, mine=True))   # its card on My PRs
    except Exception as failure:
        prwatch.report(SOURCE, "warning", f"{repo_name} #{number}: what needs your call was not notified: "
                       f"{prwatch.one_line(failure, 200)}", detail=traceback.format_exc(),
                       state_dir=config["state_dir"])


def drop(config, keys):
    """The PRs merged or closed ("<repo>#<PR>"): their calls are gone."""
    return files.drop_keys(path(config), keys)
