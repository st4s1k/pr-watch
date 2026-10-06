"""progresstools.py: the dev tools' own queue, the item in flight and the tools runner, for the dev board's Dev tools
fold (its In flight and Queue) and its states line. The queue is work.md's "## Queue (in order)" at the tools root,
never through PR Watch's queue (the maintainer, 2026-10-07: "so it's like a queue, let's add a card for it and an in
flight at the bottom"), built by the tools runner (runner/tools-runner.sh, tmux pr-watch-tools-runner) or by hand. What
is built now is state/tools-flight.json, which whoever builds writes at each stage (runner/tools-flight.py): its item,
size, kind, stage (build, check, merge, live, done), since when, a note, the branch it is built on and who builds it.
Items parked wait under work.md's "## Waiting for the maintainer".

The four stages: Build, Check (tests and the type check), Merge (into the live folder), Live (the runners: after their
restart; the board reloads by itself). Build and Check run; Merge and Live are held while they wait."""
import datetime
import json
import os
import re

from progressbase import S, T, now, paths, procs, run
from progressrunner import TOOLS, paused, planned, stopped, tagged

FLIGHT = paths.state("tools-flight.json")
WORK_MD = os.path.join(T, "work.md")
STAGES = [("build", "Build", 6), ("check", "Check", 2), ("merge", "Merge", 1), ("live", "Live", 1)]   # key, name, weight
ITEM = re.compile(r"^\d+\. \*\*(.+?)\*\* \*\((\w+) · (\w+)\)\*", re.M)
WAITS = {"build": "", "check": "tests and the type check", "merge": "into the live folder",
         "live": "after the runners' restart"}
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


def waiting(text):
    """The titles under work.md's "## Waiting for the maintainer": items the tools runner parked."""
    body = text.split("\n## Waiting for the maintainer", 1)[1].split("\n## ", 1)[0] if "\n## Waiting for the maintainer" in text else ""
    return [t.rstrip(".") for t in re.findall(r"^- \*\*(.+?)\*\*", body, re.M)]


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
            "since": since_words(record), "note": record.get("note", ""), "branch": record.get("branch", ""),
            "by": record.get("by", "runner")}


def runner(lines, table, record):
    """The tools runner (tmux pr-watch-tools-runner): its state, building (an item in flight it builds, checks or
    merges), waiting (its queue empty), paused (the usage gate), stopping (STOP-tools), restarting (a planned
    restart), stopped (a stop with a reason, or gone with no word), off (never started, or stopped by STOP-tools), else
    running; and its last line. <lines>: its own queue.log lines, "[tools] " taken off."""
    alive = bool(procs(r"tools-runner\.sh loop", table=table))
    last = lines[-1] if lines else ""
    restarting = planned("pr-watch-tools-runner") and (not alive or os.path.exists(paths.STOP_TOOLS))
    began = max((i for i, l in enumerate(lines) if l[17:].startswith("started:")), default=-1)
    stop = None if alive or restarting or not last else stopped(lines[began + 1:]) or {
        "item": "", "why": "it ended with no word of its own (last: " + last[17:] + ")", "said": "", "time": last[11:16]}
    if stop and stop["why"].startswith("stopped (STOP"):   # stop-tools: the maintainer's, no red
        stop = None
    if restarting:
        state = "restarting"
    elif not alive:
        state = "stopped" if stop else "off"
    elif os.path.exists(paths.STOP_TOOLS):
        state = "stopping"
    elif paused(lines):
        state = "paused"
    elif record and record.get("by", "runner") == "runner" and record.get("stage") in ("build", "check", "merge"):
        state = "building"
    else:
        state = "waiting" if os.path.exists(os.path.join(S, ".tools-idle")) else "running"
    return {"running": alive, "state": state, "last": last[11:], "stopped": stop,
            "item": (record or {}).get("item", "").rstrip(".") if state == "building" else ""}


def tools(log=None, table=None):
    """{"queue": {next, count}, "flight": the item in flight or None, "waiting": the parked titles, "runner": the tools
    runner}: the dev board's Dev tools fold and its states line."""
    record = read_flight()
    text = work_text((record or {}).get("branch", ""))
    return {"queue": queue(text, record), "flight": flight(record), "waiting": waiting(work_text()),
            "runner": runner(tagged(log or [], TOOLS), table or [], record)}


RUNNER_WORDS = {"building": "building", "waiting": "waiting for an item", "paused": "paused by the usage gate",
                "stopping": "stops after this item", "restarting": "restarts after this item", "running": "running",
                "off": "not running (run-queue.sh start starts it)"}


def words(t):
    """The tools in one plain line, for /progress: the tools runner, the item in flight, what waits for you."""
    r, f = t.get("runner") or {}, t["flight"]
    state = r.get("state", "")
    said = (f"stopped at {r['stopped']['time']}: {r['stopped']['why']}" if state == "stopped" and r.get("stopped")
            else RUNNER_WORDS.get(state, state))
    parts = [f"Tools runner: {said}"] if said else []
    if f:
        at = next((x for x in f["stages"] if x["state"] in ("running", "held")), None)
        parts.append(f"{f['item']}" + (f" ({at['name'].lower()}: {at['detail']})" if at else " (live)"))
    if t.get("waiting"):
        parts.append(f"{len(t['waiting'])} parked in work.md (Waiting for the maintainer)")
    return ("; ".join(parts) + ".") if parts else ""
