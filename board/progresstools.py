"""progresstools.py: the dev tools' own queue and the item in flight, for the dev board's Dev tools fold (its In flight
and Queue). The queue is work.md's "## Queue (in order)" at the tools root, built by hand, never through PR Watch's queue
(the maintainer, 2026-10-07: "so it's like a queue, let's add a card for it and an in flight at the bottom"). What is
built now is state/tools-flight.json, which whoever builds writes at each stage (runner/tools-flight.py): its item,
size, kind, stage (build, check, merge, live, done), since when, a note and the branch it is built on.

The four stages: Build, Check (tests and the type check), Merge (into the live folder), Live (the board: after
/reload-plugins; the runner: after its next restart). Build and Check run; Merge and Live wait for the maintainer."""
import datetime
import json
import os
import re

from progressbase import T, now, paths, run

FLIGHT = paths.state("tools-flight.json")
WORK_MD = os.path.join(T, "work.md")
STAGES = [("build", "Build", 6), ("check", "Check", 2), ("merge", "Merge", 1), ("live", "Live", 1)]   # key, name, weight
ITEM = re.compile(r"^\d+\. \*\*(.+?)\*\* \*\((\w+) · (\w+)\)\*", re.M)
WAITS = {"build": "", "check": "tests and the type check", "merge": "into the live folder",
         "live": "after /reload-plugins or the runner's restart"}
DONE = {"build": "built", "check": "passed", "merge": "merged", "live": "live"}


def read_flight(path=FLIGHT):
    """The record whoever builds wrote, or None (no file, or not one)."""
    try:
        with open(path) as f:
            record = json.load(f)
    except (OSError, ValueError):
        return None
    return record if isinstance(record, dict) and record.get("item") else None


def work_text(branch=""):
    """work.md as the build sees it: the branch it is built on (its own items already moved under Done), else the
    file at the tools root."""
    if branch:
        text = run("git", "-C", T, "show", f"{branch}:work.md")
        if text:
            return text
    try:
        with open(WORK_MD) as f:
            return f.read()
    except OSError:
        return ""


def same(a, b):
    return bool(a and b) and a.rstrip(".") == b.rstrip(".")


def queue(text, flight=None):
    """The queue's items, in order: the item in flight first and marked while it is built or checked; once it waits
    to merge or go live it is no queue item any more, wherever the file still lists it."""
    body = text.split("\n## Queue (in order)", 1)[1].split("\n## ", 1)[0] if "\n## Queue (in order)" in text else ""
    found = [{"title": t.rstrip("."), "size": z, "kind": k} for t, z, k in ITEM.findall(body)]
    item = (flight or {}).get("item", "")
    if item:
        found = [i for i in found if not same(i["title"], item)]
    first = [{"title": item.rstrip("."), "size": flight.get("size", ""), "kind": flight.get("kind", "")}] \
        if item and flight.get("stage") in ("build", "check") else []
    out = first + found
    return {"next": [dict(i, n=n, building=bool(first) and n == 1) for n, i in enumerate(out, 1)], "count": len(out)}


def local(iso):
    """An ISO time as this Mac's own (naive, as progress.py's now); None when it is none."""
    try:
        t = datetime.datetime.fromisoformat(str(iso).replace("Z", "+00:00"))
    except ValueError:
        return None
    return t.astimezone().replace(tzinfo=None) if t.tzinfo else t


def minutes(start, end=None):
    began, ended = local(start), (local(end) if end else None) or now
    return max(0, int((ended - began).total_seconds() // 60)) if began else None


def stages(record):
    """The four stages: done before the one it is in, that one running (Build, Check) or held (Merge, Live: they wait
    for the maintainer), waiting after it; all done once it is live."""
    at = dict(record.get("at") or {})
    stage = record.get("stage", "build")
    at.setdefault(stage, record.get("since", ""))
    keys = [k for k, _, _ in STAGES]
    current = keys.index(stage) if stage in keys else len(keys)
    out = []
    for i, (key, name, weight) in enumerate(STAGES):
        took = minutes(at.get(key), at.get(keys[i + 1]) if i + 1 < len(keys) else None)
        if i < current:
            done = took is not None and key in ("build", "check")
            out.append({"name": name, "state": "done", "value": str(took) if done else "✓", "unit": "min" if done else "",
                        "detail": DONE[key], "weight": weight})
        elif i == current:
            running = key in ("build", "check")
            out.append({"name": name, "state": "running" if running else "held",
                        "value": str(took if took is not None else 0) if running else "–", "unit": "min" if running else "",
                        "detail": record.get("note") or WAITS[key] or "being built", "weight": weight,
                        "fraction": 0.5 if running else 0})
        else:
            out.append({"name": name, "state": "waits", "value": "–", "unit": "", "detail": WAITS[key] or "",
                        "weight": weight})
    return out


def since_words(record):
    """When the stage began, as the board says it: "00:14 · 12 min"."""
    began = local(record.get("since"))
    return f"{began:%H:%M} · {minutes(record['since'])} min" if began else ""


def flight(record):
    """The item in flight in the shape of the runners' (In flight's), with its stage, branch and note."""
    if not record:
        return None
    return {"item": record["item"].rstrip("."), "size": record.get("size", ""), "kind": record.get("kind", ""),
            "commit": "", "stages": stages(record), "next": None, "stage": record.get("stage", "build"),
            "since": since_words(record), "note": record.get("note", ""), "branch": record.get("branch", "")}


def tools():
    """{"queue": {next, count}, "flight": the item in flight or None}: the dev board's Dev tools fold."""
    record = read_flight()
    return {"queue": queue(work_text((record or {}).get("branch", "")), record), "flight": flight(record)}


def words(t):
    """The tools in one plain line, for /progress; empty when nothing is in flight."""
    f = t["flight"]
    if not f:
        return ""
    at = next((x for x in f["stages"] if x["state"] in ("running", "held")), None)
    return f"Tools: {f['item']}" + (f" ({at['name'].lower()}: {at['detail']})" if at else " (live)") + "."
