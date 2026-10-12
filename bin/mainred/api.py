"""The main-red feature: one notification when a repo's main goes red ("trading: main went red", the failing check and
when; a click opens its page), and one when it is green again ("trading: main is green again", how long it was
red), by the host's rule (the Notifications switch, the working hours). From main's own CI as the cards' read keeps
it (bin/mainci.py), compared at each check with what the last one settled (turns.py), kept in
<state_dir>/main-ci.json. README.md beside it: what it takes, what it gives, the files it owns."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import files, log  # noqa: E402
from mainred import turns  # noqa: E402

FILE = "main-ci.json"                                  # {"<repo name>": turns.kept()}
CARDS = "dashboard-cards.json"                         # the cards the check wrote, whole (bin/cardread.py FILE)
SOURCE = "main's CI"                                   # the Errors panel's name for this feature's failures
FAILED = "Main's red and green notifications were not checked"


def group(name):
    """The notification's group: a repo's green again takes the place of its red."""
    return f"pr-watch-main-{name}"


def main_url(cards):
    """The repo's main on GitHub, its commits: what a click on "green again" opens."""
    return f"https://{cards.get('host')}/{cards.get('repo')}/commits/{cards.get('branch')}"


def read_well(cards):
    return bool(cards) and not cards.get("stale") and not cards.get("error")


def after_check(host, config, state_dir, at):
    """The check's turn. A repo not read well this check keeps what was settled. What is settled is written before
    the notifications: a turn is never told twice, after a restart neither. Never raises: a failure is one record in
    the Errors panel, and the next check tries again."""
    try:
        cards = files.read_tables(os.path.join(state_dir, CARDS)).get("repos") or {}
        path = os.path.join(state_dir, FILE)
        before, kept, notes = files.read_tables(path), {}, []
        for repo in config.get("repos") or []:
            name, found = repo["name"], cards.get(repo["name"])
            if not read_well(found):
                if name in before:
                    kept[name] = before[name]
                continue
            note, kept[name] = turns.turn(name, found.get("mainCi"), before.get(name), at, main_url(found))
            if note:
                notes.append((name, note))
        files.write_json(path, kept)
        for name, note in notes:
            host.notify(config, note["text"], url=note["url"], group=group(name), subtitle=note["subtitle"],
                        state_dir=state_dir)
        host.recovered(SOURCE, FAILED, state_dir=state_dir, prefix=True)
    except Exception as failure:                          # a full disk: tried again at the next check
        host.report(SOURCE, "error", f"{FAILED}: {log.one_line(failure, 200)}", state_dir=state_dir, recovers=True)


def register(host):
    """Tells main's turns after each check of the watcher (check)."""
    host.on("check", lambda config, state_dir, at: after_check(host, config, state_dir, at))
