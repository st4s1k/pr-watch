#!/usr/bin/python3
"""Which story a ticket key is part of, found with no Claude session: a subtask's parent, else the key itself. First
the tickets folder (tickets_dir), where the jira-ticket skill files each export in its story's folder
(<service>/<EPIC>/<ROOT>/<KEY>.xml: the folder that holds a key's export is named after its story); else, with a Jira
site set, the skill's jira-root.sh (Jira's own export, two small requests) in a process of its own, no story known
meanwhile; with no Jira login, or no answer, the key itself, asked again at the next check. Kept per key in
<state_dir>/ticketroots.json: {key: {"story", "from": "folder" or "jira"}, or {"asked": when, "why": what failed}}.

Why: the maintainer, on one dev session per ticket (bin/ticketsession.py): "can you determine the ticket automatically
without token usage from the subtask in the PR title?"

    ticketroot.py ask <KEY>    asks Jira for the key's story and keeps it
"""
import os
import re
import subprocess
import sys
import time
from datetime import timedelta

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import clock, commands, log  # noqa: E402
from cards.api import ticketkey  # noqa: E402
from core import checkround, files, home  # noqa: E402

FILE = "ticketroots.json"                              # in the state folder
DEPTH = 5                                              # _external/<service>/<EPIC>/<ROOT>/<KEY>.xml
ASK_LIMIT = 90                                         # s jira-root.sh may take
ROOT_SCRIPT = os.path.join(os.path.dirname(HERE), "skills", "jira-ticket", "jira-root.sh")
ANSWER = re.compile(r"->\s*(\S+)")                     # jira-root.sh: "<KEY> <type> -> <ROOT> (parent …)"
LOOK_AGAIN = 60                                        # s the tickets folder's walk is kept
walked = {}                                            # {folder: (when, stories())}


def path(config):
    return os.path.join(config["state_dir"], FILE)


def read(config):
    return files.read_tables(path(config))


def keep(config, key, value):
    with files.locked(path(config)):
        data = read(config)
        data[key] = value
        files.write_json(path(config), data)


def tree(base):
    """(folder, its file names) of the tickets folder `base`, DEPTH deep, hidden folders skipped."""
    for at, folders, names in os.walk(base) if base else ():
        deep = os.path.relpath(at, base).count(os.sep) + (at != base)
        folders[:] = [one for one in folders if not one.startswith(".")] if deep < DEPTH else []
        yield at, names


def kept_walk(kept, folder, build):
    """build(base) of the tickets folder, one walk kept LOOK_AGAIN s per folder in `kept` ({base: (when, result)}):
    each card read asks for each session's branch key and name."""
    base = os.path.expanduser(folder or "")
    hit = kept.get(base)
    if hit and time.monotonic() < hit[0] + LOOK_AGAIN:
        return hit[1]
    kept[base] = (time.monotonic(), build(base))
    return kept[base][1]


def stories(base):
    """{key: its story} of every export in the tickets folder `base`: the folder holding a key's export, when that
    folder is named after a key, else the key itself."""
    found = {}
    for at, names in tree(base):
        story = os.path.basename(at)
        for name in names:
            key = name[:-4] if name.endswith(".xml") else ""
            if ticketkey.KEY.fullmatch(key):
                found.setdefault(key, story if ticketkey.KEY.fullmatch(story) else key)
    return found


def index(folder):
    """stories() of the tickets folder, kept_walk()'s."""
    return kept_walk(walked, folder, stories)


def in_folder(folder, key):
    """The story of `key` by the tickets folder (index()), or None when no folder holds its export."""
    return index(folder).get(key)


def known(config, key):
    """The story `key` is part of when Jira's kept answer or the tickets folder says, else None; Jira is never asked
    (a session's name: "API-12" may be no key at all)."""
    return (read(config).get(key) or {}).get("story") or in_folder(config.get("tickets_dir"), key)


def due(config, kept):
    """True when a key found nowhere may be asked again: never asked, or asked before the last check started
    (core/checkround.py)."""
    return not kept.get("asked") or checkround.due(config["state_dir"], kept["asked"])


def pending(kept, now):
    """True while Jira is asked for the key: no answer and no failure yet, within twice its run's limit."""
    try:
        return bool(kept.get("asked")) and "why" not in kept \
            and now < clock.parse_stamp(kept["asked"]) + timedelta(seconds=2 * ASK_LIMIT)
    except (TypeError, ValueError):
        return False


def story(config, key, now=None, ask=None):
    """The story `key` is part of: None while Jira is asked (a session chosen meanwhile would be the subtask's), the
    key itself when nothing says (no Jira site or login, no answer). The tickets folder first, at each call (an export
    may come in later). ask(config, key): asks Jira in the background (spawn() when not given), once per check."""
    kept, now = read(config).get(key) or {}, now or clock.clock()
    if kept.get("story"):
        return kept["story"]
    found = in_folder(config.get("tickets_dir"), key)
    if found:
        keep(config, key, {"story": found, "from": "folder"})
        return found
    if pending(kept, now):
        return None
    if not config.get("jira_site") or not due(config, kept):
        return key
    with files.locked(path(config)):                    # one ask per key, also when two reads find it at once
        data = read(config)
        now_kept = data.get(key) or {}
        if now_kept.get("story") or pending(now_kept, now) or not due(config, now_kept):
            return now_kept.get("story") or (None if pending(now_kept, now) else key)
        data[key] = {"asked": now.strftime(clock.STAMP)}
        files.write_json(path(config), data)
    (ask or spawn)(config, key)
    return None


def answer(done):
    """The story of jira-root.sh's run, or None (no login, no such key, no answer)."""
    found = ANSWER.search(done.stdout or "") if done.returncode == 0 else None
    return found.group(1) if found and ticketkey.KEY.fullmatch(found.group(1)) else None


def asked(config, key, run=None, now=None):
    """Jira asked for the key's story (run(key): jira-root.sh's finished run); its answer kept, else why not."""
    done = (run or (lambda one: commands.outside([ROOT_SCRIPT, one], timeout=ASK_LIMIT, stdin=subprocess.DEVNULL)))(key)
    found = answer(done)
    keep(config, key, {"story": found, "from": "jira"} if found else
         {"asked": (now or clock.clock()).strftime(clock.STAMP),
          "why": log.one_line(done.stderr or f"exit {done.returncode}", 200)})
    return found


def spawn(config, key):
    """asked() in a process of its own: a card read never waits for Jira."""
    subprocess.Popen([sys.executable, "-B", os.path.abspath(__file__), "ask", key], cwd=HERE, stdin=subprocess.DEVNULL,
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)


def main():
    args = sys.argv[1:]
    if len(args) != 2 or args[0] != "ask" or not ticketkey.KEY.fullmatch(args[1]):
        sys.exit(__doc__)
    asked({"state_dir": home.state_dir()}, args[1])                # keep() reads only the state folder


if __name__ == "__main__":
    main()
