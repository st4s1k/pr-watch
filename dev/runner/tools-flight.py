#!/usr/bin/python3
"""tools-flight.py <stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner] [--if STAGE]
[--failed WHAT] [--to FILE]: what a tools build is doing now, for the dev board's Dev tools fold (its In flight). Whoever builds a tools
item (work.md: the tools runner, runner/tools-runner.sh, or someone by hand) runs it as each stage begins:

  build   the item is being built            check   its tests, the type check, the plugin check
  merge   it goes onto main and is pushed (--note says on what it waits: "waits for the layout switch")
  live    on main; it waits for the clone to take it, or for the runners' restart (--note says what waits)
  done    it is live (the board reloads by itself when its files change)
  clear   nothing is in flight any more (the item was parked): the record goes

--item names a new item by its title, or the start of it: its full title, size and kind come from work.md's queue.
Without --item the stage moves on for the item already there. --by says who builds it, the board's "work.md, built by
the tools runner" or "built by hand" (a new item: runner unless named; then kept). --if: only when the item is at that
stage now (the tools runner's "done" once its restart is over). --link: a web page for the stage, as the note, kept
only by the call that names it (a cloud session's, while it builds the item: runner/ts/cloud.ts). --failed: the check failed on WHAT ("tests", "type check") and a fix session is on it; the record keeps the
failure's time (failed.at) for the board, and only the call that names it (the next check call, or another stage, drops
it). Writes
state/tools-flight.json (--to another file) whole: a temp file beside it, then a rename. Each stage keeps when it began (at), so the board says how long each took."""
import datetime
import json
import os
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402

STAGES = ("build", "check", "merge", "live", "done")
ITEM = re.compile(r"^\d+\. \*\*(.+?)\*\* \*\((\w+) · (\w+)\)\*", re.M)


def arg(name, default=""):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv[:-1] else default


def find(start, work=os.path.join(paths.ROOT, "work.md")):
    """(title, size, kind) of the work.md item whose title starts so (work.md on origin/main, else the file here);
    (start, "", "") when none does."""
    shown = subprocess.run(["git", "-C", os.path.dirname(work), "show", "origin/main:./work.md"], capture_output=True,
                           text=True)
    try:
        text = shown.stdout if shown.returncode == 0 else open(work).read()
    except OSError:
        text = ""
    found = [m for m in ITEM.findall(text) if m[0].startswith(start.rstrip("."))]
    return found[0] if found else (start, "", "")


def write(path, record):
    folder = os.path.dirname(path)
    os.makedirs(folder, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=folder, prefix=".tools-flight.", suffix=".tmp")
    with os.fdopen(fd, "w") as f:
        json.dump(record, f, indent=1)
        f.write("\n")
    os.replace(tmp, path)


def main():
    if len(sys.argv) < 2 or sys.argv[1] not in STAGES + ("clear",):
        sys.exit(__doc__.strip().splitlines()[0])
    stage, path = sys.argv[1], arg("--to", paths.state("tools-flight.json"))
    if stage == "clear":
        if os.path.exists(path):
            os.remove(path)
        return
    try:
        old = json.load(open(path))
    except (OSError, ValueError):
        old = {}
    if arg("--if") and old.get("stage") != arg("--if"):
        return
    item = arg("--item")
    if item:
        title, size, kind = find(item)
        old = {} if title.rstrip(".") != old.get("item", "").rstrip(".") else old
        old.update(item=title, size=size or old.get("size", ""), kind=kind or old.get("kind", ""), by=old.get("by", "runner"))
    if not old.get("item"):
        sys.exit("no item in flight: name it with --item")
    when = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    at = dict(old.get("at") or {})
    if old.get("stage") != stage:
        at[stage] = when
    else:
        at.setdefault(stage, old.get("since") or when)    # the same stage again: a new note, the same start
    failed = {"what": arg("--failed"), "at": when} if arg("--failed") else None
    record = {**old, "stage": stage, "since": at[stage], "note": arg("--note"), "link": arg("--link"),
              "branch": arg("--branch", old.get("branch", "")), "by": arg("--by", old.get("by", "runner")), "at": at}
    record.pop("failed", None)
    if failed:
        record["failed"] = failed
    write(path, record)
    print(f"{record['item']} · {stage}" + (f" · {record['note']}" if record["note"] else ""))


if __name__ == "__main__":
    main()
