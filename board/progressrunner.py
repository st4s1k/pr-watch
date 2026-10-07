"""progressrunner.py: the two PR Watch runners as progress.py reads them now: their own lines in queue.log and their
processes, the build session and its last note, the suites and the release being cut, why a runner stopped or pauses,
the tests job, and the bug runner as one block. The tools runner's lines ("[tools] ") are neither's: progresstools.py
reads them."""
import datetime
import glob
import json
import os
import re
import time

from progressbase import REPO, S, T, TEST, TESTS_JOB, TJ, load, now, paths, procs, run, stamp, title
from progressflight import build_minutes, built_waiting, shipping, size_kind

STOP = re.compile(r"stopping|left for the maintainer|stopped \(STOP|the queue is empty|no progress on")
BUGS = "[bugs] "                                     # the bug runner's lines in queue.log start with it (LANE=bugs)
ERRORS = "errors: "                                  # the errors loop's (run-queue.sh errors): neither runner's
TOOLS = "[tools] "                                   # the tools runner's (runner/tools-runner.sh): neither runner's
SETTLED = re.compile(r"ALL CHECKS PASSED|  \w{7} parses|  pushed \w+ to main|  released v|  parked ")   # failures before it are past


def of_job(pid, table):
    """Whether the process <pid> runs under the tests job (run-queue.sh tests), not under an item's own check (the
    runner before 2026-10-06 ran the full suite per item, in the same folder)."""
    parent = {p: (pp, command) for p, pp, _, command in table}
    for _ in range(10):
        pid, _ = parent.get(pid, (None, ""))
        if pid is None or pid in ("0", "1"):
            return False
        if re.search(r"run-queue\.sh tests", parent.get(pid, (None, ""))[1]):
            return True
    return False


def lanes(log, job):
    """(the feature runner's lines, the bug runner's lines): the tests job's, the errors loop's and the tools runner's
    left out, the bug runner's "[bugs] " taken off, so one reader serves both."""
    items, bugs = [], []
    for i, l in enumerate(log):
        if i in job or l[17:].startswith((ERRORS, TOOLS)):
            continue
        if l[17:].startswith(BUGS) and stamp(l):
            bugs.append(l[:17] + l[17 + len(BUGS):])
        else:
            items.append(l)
    return items, bugs


def tagged(log, tag):
    """The lines of the runner whose queue.log lines start <tag>, the tag taken off."""
    return [l[:17] + l[17 + len(tag):] for l in log if l[17:].startswith(tag) and stamp(l)]


def planned(session):
    """That runner is in a planned restart (run-queue.sh restart: its mark .restart-<tmux session>, younger than 3 h):
    no red stop, no amber."""
    mark = os.path.join(S, ".restart-" + session)
    return os.path.exists(mark) and time.time() - os.path.getmtime(mark) < 3 * 3600


def tree_of(table, session):
    """The processes a runner started (its tmux session and all under it): its loop, its build and fix sessions, its
    push and release."""
    roots = set(run("tmux", "list-panes", "-t", session, "-F", "#{pane_pid}").split())
    children = {}
    for pid, ppid, _, _ in table:
        children.setdefault(ppid, []).append(pid)
    found, todo = set(), list(roots)
    while todo:
        pid = todo.pop()
        if pid not in found:
            found.add(pid)
            todo += children.get(pid, [])
    return found


def bug_tree(table):
    """The bug runner's processes (tmux pr-watch-bugs): both PR Watch runners run the same script with the same
    arguments, so only their tmux session tells them apart."""
    return tree_of(table, "pr-watch-bugs")

def note_of(pid):
    """A runner session's last words (its latest text), from its own transcript: both runners write live.log at once."""
    try:
        sid = json.load(open(os.path.expanduser(f"~/.claude/sessions/{pid}.json")))["sessionId"]
        path = glob.glob(os.path.expanduser(f"~/.claude/projects/*/{sid}.jsonl"))[0]
        with open(path, "rb") as f:
            f.seek(0, 2)
            f.seek(max(0, f.tell() - 400000))
            tail = f.read().decode("utf-8", "replace").splitlines()
    except (OSError, ValueError, KeyError, IndexError):
        return None
    for raw in reversed(tail):
        try:
            event = json.loads(raw)
        except ValueError:
            continue
        texts = [b["text"] for b in ((event.get("message") or {}).get("content") or []) if isinstance(b, dict)
                 and b.get("type") == "text" and b.get("text", "").strip()] if event.get("type") == "assistant" else []
        if texts:
            return " ".join(texts[-1].split())
    return ""


def suites(table):
    """The suite runs in ../pr-watch-test: (an item's, the tests job's), each [(seconds, command, pid)]."""
    found = procs(r"/bin/bash tests/run\.sh", TEST, table)
    return [p for p in found if not of_job(p[2], table)], [p for p in found if of_job(p[2], table)]


def suite_failures(sha):
    """The tests failed so far in the full suite of <sha>: [{test, error}], from its log as it is written."""
    try:
        with open(os.path.join(T, "sessions", f"suite-{sha[:7]}.log"), errors="replace") as log:
            return [{"test": f"{k.replace('tests.', '')}.{t}", "error": e[:200]}
                    for _, t, k, e in load(os.path.join(T, "runner", "failed-tests.py")).failures(log.read().splitlines())]
    except OSError:
        return []


def testing(mine, durations):
    """An item's own full suite (the runner before 2026-10-06); the tests job's is in tests_job()."""
    full = [p for p in mine if re.search(r"tests/run\.sh\s*$", p[1])]
    if not full:
        return None
    sha = run("git", "-C", TEST, "rev-parse", "--short", "HEAD")
    took = full[0][0]
    ends = ""
    if durations:
        end = now + datetime.timedelta(seconds=max(0, sum(durations) / len(durations) - took) + 90)
        ends = f"{end:%H:%M}"
    return {"commit": sha, "title": title(run("git", "-C", TEST, "log", "-1", "--format=%s")), "minutes": took // 60,
            "seconds": took, "expected": round(sum(durations) / len(durations)) + 90 if durations else None,
            "ends": ends, "failed": suite_failures(sha)}


def rerunning(mine):
    rerun = [p for p in mine if re.search(r"tests/run\.sh( test_[\w.]+)+$", p[1])]   # a class, or the failed tests by name
    if not rerun:
        return None
    names = rerun[0][1].split("run.sh ")[1].split()
    what = f"{len(names)} tests" if all(n.count(".") == 2 for n in names) else " ".join(names)   # by name, or classes
    return {"what": what, "minutes": rerun[0][0] // 60}


def releasing(table, tree, bugs=False):
    """bin/release.sh cutting a release now for that runner (the two take turns): {version, minutes, seconds}."""
    found = [p for p in procs(r"bin/release\.sh v\d", None, table) if (p[2] in tree) == bugs]
    if not found:
        return None
    m = re.search(r"release\.sh (v\S+)", found[0][1])
    return {"version": m.group(1), "minutes": found[0][0] // 60, "seconds": found[0][0]}


def tests_job(log, table, jobs):
    """The tests job (testsjob.block): its state file, its lines in the log, its process and the suite it runs now."""
    try:
        state = json.load(open(TESTS_JOB))
    except (OSError, ValueError):
        state = None
    live = {}
    if jobs:
        full = [p for p in jobs if re.search(r"tests/run\.sh\s*$", p[1])]
        if full:
            live["failed"] = len(suite_failures(run("git", "-C", TEST, "rev-parse", "--short", "HEAD")))
        else:
            live["rerunning"] = len(jobs[0][1].split("run.sh ", 1)[-1].split())
    latest = next((t for t in run("git", "-C", REPO, "tag", "--sort=-v:refname").splitlines()
                   if re.match(r"^v\d+\.\d+\.\d+$", t)), "")
    alive = bool(procs(r"run-queue\.sh tests", table=table))
    return TJ.block(state, log, now, alive, live, latest)


def building(log, table, sessions, tree, bugs=False):
    """The build session of that runner (the feature runner's, or with <bugs> the bug runner's) and its last note."""
    every = procs(r"claude -p You are a fresh pr-watch", table=table)
    found = [p for p in every if (p[2] in tree) == bugs]
    starts = [l for l in log if " start: " in l]
    if not (found and starts):
        return None
    note = note_of(found[0][2])
    if note is None and len(every) == 1:              # no transcript: live.log, when only one session writes it
        notes = [l for l in open(paths.LIVE_LOG).read().splitlines() if " note " in l[:12]]
        note = notes[-1][12:].strip() if notes else ""
    own = next((s for s in sessions if s["pid"] == found[0][2]), {})
    return {"item": starts[-1].split("start: ", 1)[1].split(" (while")[0], "minutes": found[0][0] // 60,
            "seconds": found[0][0], "note": note or "", "label": own.get("label", ""), "cost": own.get("cost")}


def said(path):
    """The last words of a session that ended with no result line (its answer file, else its errors)."""
    for name in (path, path + ".err"):
        try:
            words = [l.strip() for l in open(name, errors="replace").read().splitlines() if l.strip()]
        except OSError:
            continue
        if words:
            return words[-1][:200]
    return ""


def stopped(log):
    """What the runner stopped on, why, and what its last session said."""
    at = max((i for i, l in enumerate(log) if stamp(l) and STOP.search(l[16:])), default=-1)
    if at < 0:
        return None
    start = max((i for i, l in enumerate(log[:at]) if " start: " in l), default=-1)
    item = log[start].split("start: ", 1)[1].split(" (while")[0] if start >= 0 else ""
    why = next((l[16:].strip().split("stopping: ", 1)[-1] for l in reversed(log[start + 1:at + 1])
                if re.search(r" stopping|no progress on|the queue is empty|stopped \(STOP", l[16:])), log[at][16:].strip())
    last = next((m.group(1) for l in reversed(log[start + 1:]) for m in [re.search(r"session: no result line \(see (\S+)\)", l)]
                 if m), None)
    return {"item": item, "why": why, "said": said(last) if last else "", "time": log[at][11:16]}


def failing(log):
    """Each test that failed after the last suite that passed, a push or a park: [{test, error}], the latest kept."""
    after = max((i for i, l in enumerate(log) if SETTLED.search(l)), default=-1)
    found = {}
    for l in log[after + 1:]:
        m = re.match(r"\s+(FAIL|ERROR) ([\w.]+): (.*)", l[16:])
        if stamp(l) and m:
            found[m.group(2)] = m.group(3)[:200]
    return [{"test": t, "error": e} for t, e in found.items()]


NOT_APPLIED = re.compile(r"(\[bugs\] )?  ((not (queued|dropped)|inbox not applied): .+)")


def not_applied(log):
    """What either runner could not put from its inbox in WORK.md in the last day (run-queue.sh apply_inbox: "not
    queued: <file>: <why>", "not dropped: ...", "inbox not applied: ..."): [{time, lane, text}], oldest first. An
    apply that fails again says so at each look: only its first line counts, so it is told once."""
    since = now - datetime.timedelta(hours=24)
    found = [(l, NOT_APPLIED.fullmatch(l[17:])) for l in log if stamp(l) and stamp(l) > since]
    out = []
    for l, m in found:
        n = {"time": l[:16], "lane": "bugs" if m.group(1) else "", "text": m.group(2)} if m else None
        again = n and n["text"].startswith("inbox not applied") and [o for o in out if o["text"] == n["text"]
                                                                       and o["lane"] == n["lane"]]
        if n and not again:
            out.append(n)
    return out


def paused(log):
    """The usage gate's pause: when the week is on pace again and when the runner looks next."""
    if not log or "paused by the usage gate" not in log[-1]:
        return None
    note = next((l for l in reversed(log[:-1]) if l.startswith("Build paused:")), "")
    m = re.search(r"On pace again about (\w+ \d\d:\d\d)", note)
    return {"until": m.group(1) if m else "", "next_look": f"{stamp(log[-1]) + datetime.timedelta(minutes=30):%H:%M}"}


def bug_runner(lines, table, tree, own, items):
    """The bug runner (tmux pr-watch-bugs, LANE=bugs: WORK.md's Bugs list, beside the feature runner): its state
    (building, shipping, waiting for a bug, paused, stopping, stopped, or off: never started), its build and what it
    ships. <lines>: its own queue.log lines, "[bugs] " taken off."""
    alive = bool([p for p in procs(r"run-queue\.sh loop", table=table) if p[2] in tree])
    b = building(lines, table, own, tree, bugs=True)
    if b:
        b["expected"] = build_minutes(lines) or build_minutes(items)
        b["size"], b["kind"] = size_kind(b["item"], "", "pr-watch-bugs")
    rel = releasing(table, tree, bugs=True)
    ship = shipping(lines, "", rel)
    shipping_now = bool(ship and not ship.get("parked") and not all(ship[k] == "done" for k in ("check", "push", "release")))
    last = lines[-1] if lines else ""
    restarting = planned("pr-watch-bugs")                 # a planned restart (run-queue.sh restart): no red stop, no amber
    stop = None if alive or restarting else stopped(lines)
    if restarting and (not alive or os.path.exists(paths.STOP_BUGS)):
        state = "restarting"
    elif not alive:
        state = "stopped" if stop else "off"
    elif os.path.exists(paths.STOP_BUGS):
        state = "stopping"
    elif paused(lines):
        state = "paused"
    else:
        state = "building" if b else "shipping" if shipping_now else "waiting" if (
            "no bugs queued" in last or os.path.exists(os.path.join(S, ".bugs-idle"))) else "running"
    return {"runner": {"running": alive, "state": state, "last": last[11:], "stopped": stop, "paused": paused(lines),
                       "stopping": state == "stopping"},
            "building": b, "ship": ship, "releasing": rel, "waiting": built_waiting(lines, b),
            "inbox": [open(f).read().split("**")[1] for f in sorted(glob.glob(os.path.join(T, "inbox", "bugs", "*.item")))]}
