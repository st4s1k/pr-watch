#!/usr/bin/python3
"""tools-flight.py <stage> [--item TITLE] [--note WORDS] [--branch NAME] [--to FILE]: what a tools build is doing now,
for the dev board's Dev tools fold (its In flight). Whoever builds a tools item (work.md) runs it as each stage begins:

  build   the item is being built            check   its tests, the type check, the plugin check
  merge   it waits to be merged into the live folder (--note says on what: "waits for the layout switch")
  live    merged; it goes live at /reload-plugins (the board) or the runner's next restart
  done    it is live

--item names a new item by its title, or the start of it: its full title, size and kind come from work.md's queue.
Without --item the stage moves on for the item already there. Writes state/tools-flight.json (--to another file) whole:
a temp file beside it, then a rename. Each stage keeps when it began (at), so the board says how long each took."""
import datetime
import json
import os
import re
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paths  # noqa: E402

STAGES = ("build", "check", "merge", "live", "done")
ITEM = re.compile(r"^\d+\. \*\*(.+?)\*\* \*\((\w+) · (\w+)\)\*", re.M)


def arg(name, default=""):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv[:-1] else default


def find(start, work=os.path.join(paths.ROOT, "work.md")):
    """(title, size, kind) of the work.md item whose title starts so; (start, "", "") when none does."""
    try:
        text = open(work).read()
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
    if len(sys.argv) < 2 or sys.argv[1] not in STAGES:
        sys.exit(__doc__.strip().splitlines()[0])
    stage, path = sys.argv[1], arg("--to", paths.state("tools-flight.json"))
    try:
        old = json.load(open(path))
    except (OSError, ValueError):
        old = {}
    item = arg("--item")
    if item:
        title, size, kind = find(item)
        old = {} if title.rstrip(".") != old.get("item", "").rstrip(".") else old
        old.update(item=title, size=size or old.get("size", ""), kind=kind or old.get("kind", ""))
    if not old.get("item"):
        sys.exit("no item in flight: name it with --item")
    when = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    at = dict(old.get("at") or {})
    if old.get("stage") != stage:
        at[stage] = when
    else:
        at.setdefault(stage, old.get("since") or when)    # the same stage again: a new note, the same start
    record = {**old, "stage": stage, "since": at[stage], "note": arg("--note"),
              "branch": arg("--branch", old.get("branch", "")), "at": at}
    write(path, record)
    print(f"{record['item']} · {stage}" + (f" · {record['note']}" if record["note"] else ""))


if __name__ == "__main__":
    main()
