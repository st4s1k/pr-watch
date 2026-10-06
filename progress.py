#!/usr/bin/python3
"""progress.py [--since ISO|--all] [--peek] [--json] [--tests-job PATH]: the queue runner's progress in a few plain lines,
ready to pass on.

Released (since the last call, or --since), the item in flight (built, its parse check, push and release), being built
(its last note), the tests job (the full suite on each release, beside the builds: running, passed, or failed with the
tests it queued as bug items), the inbox, usage, and whether the runner runs; a stopped runner says on what and why.
Keeps the time of the last call in .progress-seen; --peek leaves it as it was. No tokens: answer "how's the progress?"
with its output. --tests-job reads another tests-job.json (a check of each state).

--json: everything the dev board mod (devboard/) draws, as one object: runner, watchdog, build, flight, tests job,
sessions, queue, releases, usage and the log's last lines. The mod only draws it; it fetches main at most once a
minute."""
import datetime
import functools
import glob
import importlib.util
import json
import os
import re
import statistics
import subprocess
import sys

T = os.path.dirname(os.path.abspath(__file__))
W = os.path.expanduser("~/Workspace")
REPO, TEST, REL = f"{W}/pr-watch", f"{W}/pr-watch-test", f"{W}/pr-watch-release"
SEEN = os.path.join(T, ".progress-seen")
FETCHED = os.path.join(T, ".progress-fetched")       # --json: the last fetch of main (the pane reads every 5 s)
USAGE = os.path.join(T, ".progress-usage")          # --json: usage.py's line, kept 30 s
RELEASED = os.path.join(T, ".progress-releases.json")  # each release's subjects, by its tag's commit: they never change
COSTS = os.path.join(T, ".progress-costs.json")      # --json: each runner session's own cost, by its log's size
run = functools.lru_cache(maxsize=None)(lambda *c: subprocess.run(c, capture_output=True, text=True).stdout.strip())   # once a read: one answer
now = datetime.datetime.now()
JSON = "--json" in sys.argv
STOP = re.compile(r"stopping|left for the maintainer|stopped \(STOP|the queue is empty|no progress on")
BUGS = "[bugs] "                                     # the bug runner's lines in queue.log start with it (LANE=bugs)
SETTLED = re.compile(r"ALL CHECKS PASSED|  \w{7} parses|  pushed \w+ to main|  released v|  parked ")   # failures before it are past


def load(path):
    spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3].replace("-", "_"), path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


BOARD = load(os.path.join(T, "boardstate.py")) if JSON else None   # the dev board's other readers (read only)
TJ = load(os.path.join(T, "testsjob.py"))                           # the tests job: its state file and its log lines
arg = lambda name, default: sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default
TESTS_JOB = arg("--tests-job", os.path.join(T, "tests-job.json"))
LOG = arg("--log", os.path.join(T, "queue.log"))      # --log, --work: another queue.log and WORK.md (a check of states)
WORK = arg("--work", "")
GATE = arg("--gate", os.path.join(T, "gate.json"))   # --gate: another gate.json (the board's box writes the live one)


def since():
    if "--all" in sys.argv:
        return now - datetime.timedelta(hours=12)
    if "--since" in sys.argv:
        return datetime.datetime.fromisoformat(sys.argv[sys.argv.index("--since") + 1])
    try:
        return datetime.datetime.fromisoformat(open(SEEN).read().strip())
    except (OSError, ValueError):
        return now - datetime.timedelta(hours=2)


@functools.lru_cache(maxsize=None)                    # the same lines are read many times a read
def stamp(l):
    return datetime.datetime.strptime(l[:16], "%Y-%m-%d %H:%M") if re.match(r"\d{4}-\d\d-\d\d \d\d:\d\d", l) else None


def when(at):                                         # pr-watch's rule: 14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41
    days = (now.date() - at.date()).days
    if days == 0:
        return f"{at:%H:%M}"
    if days == 1:
        return f"yesterday {at:%H:%M}"
    if days < 7:
        return f"{at:%a %H:%M}"
    return f"{at.day} {at:%b}".replace("Sep", "Sept") + f" {at:%H:%M}"


def title(subject):                                   # a commit subject is its title, then the whole story
    return subject.split(". ", 1)[0].rstrip(".")


def secs(etime):                                      # ps etime: [[dd-]hh:]mm:ss
    days, _, rest = etime.strip().rpartition("-")
    parts = [int(p) for p in rest.split(":")]
    while len(parts) < 3:
        parts.insert(0, 0)
    return (int(days) if days else 0) * 86400 + parts[0] * 3600 + parts[1] * 60 + parts[2]


def ps():
    """[(pid, ppid, seconds running, command)] of every process."""
    found = []
    for l in run("ps", "-ax", "-o", "pid=,ppid=,etime=,command=").splitlines():
        pid, ppid, etime, command = l.split(None, 3)
        found.append((pid, ppid, secs(etime), command))
    return found


def procs(pattern, where=None, table=None):
    """[(seconds running, command, pid)] of the processes matching <pattern>; with <where>, only those working in that
    folder (the tests job's suite runs in ../pr-watch-test; a build session's own test runs in ../pr-watch-dev are not it)."""
    return [(s, command, pid) for pid, _, s, command in (table or ps())
            if re.search(pattern, command) and (where is None or cwd(pid) == os.path.realpath(where))]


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
    """(the feature runner's lines, the bug runner's lines): the tests job's left out, the bug runner's "[bugs] " taken
    off, so one reader serves both."""
    items, bugs = [], []
    for i, l in enumerate(log):
        if i in job:
            continue
        if l[17:].startswith(BUGS) and stamp(l):
            bugs.append(l[:17] + l[17 + len(BUGS):])
        else:
            items.append(l)
    return items, bugs


def bug_tree(table):
    """The processes the bug runner started (its tmux session pr-watch-bugs and all under it): its loop, its build
    and fix sessions, its push and release. Both runners run the same script with the same arguments."""
    roots = set(run("tmux", "list-panes", "-t", "pr-watch-bugs", "-F", "#{pane_pid}").split())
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


def cwd(pid):
    out = run("lsof", "-a", "-p", pid, "-d", "cwd", "-Fn")
    return next((os.path.realpath(l[1:]) for l in out.splitlines() if l.startswith("n")), None)


def fetch():
    if JSON:
        try:
            if now.timestamp() - os.stat(FETCHED).st_mtime < 60:
                return
        except OSError:
            pass
        open(FETCHED, "w").close()
        try:
            subprocess.run(["git", "-C", REPO, "fetch", "-q", "--tags"], capture_output=True, timeout=20)
        except subprocess.TimeoutExpired:
            pass
        return
    run("git", "-C", REPO, "fetch", "-q", "--tags")


_released = None


def release_subjects(tag):
    """The commit subjects of a release (from the tag before it), read from git once per tag's commit and kept in
    .progress-releases.json: a released tag never changes (2026-10-06: two git calls per release on every read, 40 of
    a read's 58 commands)."""
    global _released
    if _released is None:
        try:
            _released = json.load(open(RELEASED))
        except (OSError, ValueError):
            _released = {}
        _released["@tags"] = dict(l.split(" ", 1) for l in run(
            "git", "-C", REPO, "for-each-ref", "refs/tags", "--format=%(refname:short) %(objectname)").splitlines() if " " in l)
    sha = _released["@tags"].get(tag)
    if not sha:
        return []
    if sha not in _released:
        prev = run("git", "-C", REPO, "describe", "--tags", "--abbrev=0", f"{tag}^")
        _released[sha] = run("git", "-C", REPO, "log", "--format=%s", f"{prev}..{tag}").splitlines()
        tmp = RELEASED + ".tmp"
        with open(tmp, "w") as f:
            json.dump({k: v for k, v in _released.items() if k != "@tags"}, f)
        os.replace(tmp, RELEASED)
    return _released[sha]


def titles(tag):
    return [title(s) for s in release_subjects(tag) if not s.startswith(("Release ", "WORK.md:", "Skills: edits"))]


def releases(lines):
    return [{"tag": l.split("released ")[1].strip(), "time": l[11:16], "when": when(stamp(l)),
             "titles": titles(l.split("released ")[1].strip())} for l in lines]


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
        notes = [l for l in open(os.path.join(T, "live.log")).read().splitlines() if " note " in l[:12]]
        note = notes[-1][12:].strip() if notes else ""
    own = next((s for s in sessions if s["pid"] == found[0][2]), {})
    return {"item": starts[-1].split("start: ", 1)[1].split(" (while")[0], "minutes": found[0][0] // 60,
            "seconds": found[0][0], "note": note or "", "label": own.get("label", ""), "cost": own.get("cost")}


def build_minutes(log):
    """The middle length of the last 10 builds, in minutes: each start to its build session's READY."""
    took, began = [], None
    for l in log:
        if " start: " in l and stamp(l):
            began = stamp(l)
        elif "build session: " in l and stamp(l) and began:
            if "build session: READY" in l:
                took.append((stamp(l) - began).total_seconds() / 60)
            began = None
    return round(statistics.median(took[-10:])) if took else None


def size_kind(item, sha="", folder="pr-watch-dev"):
    """The item's size and kind, from the WORK.md its commit was built on, else the build's own folder (read only),
    else main's."""
    try:
        built_on = open(f"{W}/{folder}/WORK.md").read()
    except OSError:
        built_on = ""
    for text in (run("git", "-C", REPO, "show", f"{sha}~1:WORK.md") if sha else "", built_on,   # the build takes it out
                 run("git", "-C", REPO, "show", "origin/main:WORK.md")):
        m = re.search(r"\*\*" + re.escape(item.rstrip(".")) + r"\.?\*\* \*\((\w+) · (\w+)\)\*", text)
        if m:
            return m.group(1), m.group(2)
    return "", ""


CHECKED = re.compile(r"  (\w{7}) (?:parses|does not parse)|  (?:suite|quick checks) (\w{7})")   # an item's check


def shipping(log, tested, release_now):
    """The item handed to its check last: the check (that its scripts parse; before 2026-10-06 the full suite), push
    and release, each waits, running, done or failed. <log>: the items' lines only (the tests job's left out)."""
    sha, at = tested, None
    if not sha:
        for i in range(len(log) - 1, -1, -1):
            m = CHECKED.search(log[i])
            if m:
                sha, at = m.group(1) or m.group(2), i
                break
    if not sha:
        return None
    if at is None:
        at = next((i for i, l in enumerate(log) if re.search(rf"  (?:suite|quick checks) {sha}", l)), len(log))
    after = log[at:]
    has = lambda pattern: any(re.search(pattern, l) for l in after)
    state = {"commit": sha, "title": title(run("git", "-C", REPO, "log", "-1", "--format=%s", sha)),
             "check": "running" if tested else "waits", "push": "waits", "release": "waits", "version": "",
             "checked": log[at][17:].strip() if at < len(log) else "", "checked_at": log[at][11:16] if at < len(log) else ""}
    if not tested:
        if has(rf"  ({sha} parses|suite {sha}: ALL CHECKS PASSED|quick checks {sha}: ALL CHECKS PASSED|quick checks {sha} \(text)|  flaky: |  rerun passed"):
            state["check"] = "done"
        elif has(rf"  ({sha} does not parse|suite {sha}|quick checks {sha})"):
            state["check"] = "failed"
    if has(r"  pushed (?!the queue)\w+ to main"):
        state["push"], state["check"] = "done", "done"
    elif has(r"  push failed \(GitHub"):
        state["push"] = "running"
    elif has(r"main moved under|  park: the push failed"):
        state["push"] = "failed"
    m = next((m for l in after for m in [re.search(r"  released (v\S+)|  release (v\S+) failed", l)] if m), None)
    if m:
        state["release"], state["version"] = ("done", m.group(1)) if m.group(1) else ("failed", m.group(2))
    elif state["push"] == "done" and release_now:
        state["release"], state["version"] = "running", release_now["version"]
    pushed = next((m.group(1) for l in after for m in [re.search(r"  pushed (?!the queue)(\w+) to main", l)] if m), None)
    if pushed and state["release"] in ("failed", "waits"):    # the other runner's release took it, or nothing to release
        tag = next((t for t in run("git", "-C", REPO, "tag", "--contains", pushed, "--sort=v:refname").split()
                    if re.fullmatch(r"v\d+\.\d+\.\d+", t)), "")   # (a test-only fix writes no changelog section)
        if tag:
            state["release"], state["version"] = "done", tag
        elif has(r"  nothing to release"):
            state["release"], state["later"] = "waits", True
    if has(r"  parked \""):
        state["parked"] = True
    return state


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


def paused(log):
    """The usage gate's pause: when the week is on pace again and when the runner looks next."""
    if not log or "paused by the usage gate" not in log[-1]:
        return None
    note = next((l for l in reversed(log[:-1]) if l.startswith("Build paused:")), "")
    m = re.search(r"On pace again about (\w+ \d\d:\d\d)", note)
    return {"until": m.group(1) if m else "", "next_look": f"{stamp(log[-1]) + datetime.timedelta(minutes=30):%H:%M}"}


def held():
    """The runners' pause (run-queue.sh ready): by the maintainer (PAUSED, the dev board's Pause; it waits for Resume)
    or by the health check (health.json: GitHub, Claude's servers or Claude's login not answering; it goes on by itself
    once green). {"by": "you" | "network", "since": "HH:MM", "waiting_for": [what does not answer]}, or None. A
    health.json older than 5 min (the health loop off) says nothing."""
    try:
        h = json.load(open(os.path.join(T, "health.json")))
        fresh = (now - datetime.datetime.fromisoformat(h["at"])).total_seconds() < 300
    except (OSError, ValueError, KeyError):
        h, fresh = {}, False
    red = h.get("failing") or [] if fresh and not h.get("green") else []
    try:
        since = open(os.path.join(T, "PAUSED")).read().strip()[11:16]
        return {"by": "you", "since": since or f"{now:%H:%M}", "waiting_for": red}
    except OSError:
        pass
    return {"by": "network", "since": (h.get("red_since") or "")[11:16], "waiting_for": red} if red else None


def usage():
    line = ""
    if JSON:                                          # the pane reads every 5 s; usage.py's numbers move slower
        try:
            if now.timestamp() - os.stat(USAGE).st_mtime < 30:
                line = open(USAGE).read()
        except OSError:
            pass
    if not line:
        out = run("/usr/bin/python3", os.path.join(T, "usage.py")).splitlines()
        line = out[1] if len(out) > 1 else ""
        if JSON and line:
            open(USAGE, "w").write(line)
    m = re.search(r"(\d+) % of this 5 h window(?: \(([^)]*)\))?.*?(\d+) % of the week(?: \(resets ([^)]*)\))?", line)
    if not m:
        return None
    calendar = re.search(r"calendar (\d+) %, (on pace|\d+ (?:points|%) (?:ahead|behind))", line)
    try:
        with open(GATE) as f:
            rule = json.load(f)
        points, on = rule["points"], rule.get("on") is not False
    except (OSError, ValueError, KeyError):
        points, on = 15, True
    return {"window": int(m.group(1)), "window_resets": (m.group(2) or "").replace("resets ", ""), "week": int(m.group(3)),
            "week_resets": m.group(4) or "", "calendar": int(calendar.group(1)) if calendar else None,
            "pace": calendar.group(2) if calendar else "", "gate_points": points, "gate_on": on,
            "gate_open_from_used": 100 - points,           # usage.py: the gate is off once the week reaches 100 - points
            "estimated": "≈" in line}


def cost(pid):
    """A runner session's own cost so far, in M units, from its own logs (usage.py's units), kept by their size."""
    try:
        sid = json.load(open(os.path.expanduser(f"~/.claude/sessions/{pid}.json")))["sessionId"]
    except (OSError, ValueError, KeyError):
        return None
    root = os.path.expanduser("~/.claude/projects")
    paths = glob.glob(f"{root}/*/{sid}.jsonl") + glob.glob(f"{root}/*/{sid}/**/*.jsonl", recursive=True)
    try:
        kept = json.load(open(COSTS))
    except (OSError, ValueError):
        kept = {}
    fresh, total, units = {}, 0.0, None
    for path in paths:
        st = os.stat(path)
        key = f"{st.st_size}:{int(st.st_mtime)}"
        if kept.get(path, [None])[0] != key:
            units = units or load(os.path.join(T, "usage.py"))
            kept[path] = [key, sum(u for _, u, _ in units.replies(path))]
        fresh[path] = kept[path]
        total += kept[path][1]
    others = {p: v for p, v in kept.items() if p not in fresh and os.path.exists(p)}
    with open(COSTS + ".tmp", "w") as out:
        json.dump({**dict(list(others.items())[-20:]), **fresh}, out)
    os.replace(COSTS + ".tmp", COSTS)
    return round(total / 1e6, 2)


def steps(pid, n=12):
    """A runner session's last <n> steps, as live.py writes them beside its answer (<answer>.live): run-queue.sh keeps
    the session's pid in <answer>.pid while it runs. The dev board's Watch."""
    for f in glob.glob(os.path.join(T, "sessions", "*.pid")):
        try:
            if open(f).read().strip() != str(pid):
                continue
            path = f[:-4] + ".live" if os.path.exists(f[:-4] + ".live") else os.path.join(T, "live.log")   # a session
            with open(path, errors="replace") as live:                                     # live.py began without it
                return [l.rstrip("\n") for l in live.readlines()[-n:]]
        except OSError:
            continue
    return []


def sessions(table, tree):
    """The runners' own claude -p sessions (each next to its live.py, which names it; "lane": bugs for the bug
    runner's) and the other Claude Code sessions in pr-watch's development folders (claude agents --json; the rest,
    the installed PR Watch's reviews among them, only counted)."""
    labels = {}
    for pid, ppid, _, command in table:
        m = re.search(r"live\.py (\S+) (\S+)$", command)
        if m:
            labels[ppid] = m.group(2)
    own = [{"label": labels[ppid], "pid": pid, "minutes": s // 60, "cost": cost(pid), "lane": "bugs" if pid in tree else "",
            "steps": steps(pid)} for pid, ppid, s, command in table if command.startswith("claude -p ") and ppid in labels]
    mine = {s["pid"] for s in own}
    try:
        agents = json.loads(run("claude", "agents", "--json") or "[]")
    except ValueError:
        agents = []
    home = os.path.expanduser("~")
    rest = [a for a in agents if str(a.get("pid", "")) not in mine]
    other = [{"name": a.get("name", ""), "folder": (a.get("cwd") or "").replace(home, "~"), "kind": a.get("kind", ""),
              "state": a.get("status") or a.get("state") or "", "pid": str(a.get("pid", "")),
              "minutes": int((now.timestamp() * 1000 - a.get("startedAt", now.timestamp() * 1000)) // 60000)}
             for a in rest if BOARD.related(a.get("cwd"))]
    return own, other, len(rest) - len(other)


ITEM = re.compile(r"^(?:\d+\. )?\*\*(.+?)\*\* \*\((\w+) · (\w+)\)\*", re.M)


def lane_list(head, folder, inbox, building):
    """A runner's list as it works it (the maintainer: the item being built "not highlighted" while Next up read main,
    which lags behind both runners): the item it builds first, marked, then its build folder's WORK.md list (the
    base it builds on) without that item, with its inbox's removals and items applied in place. Main's when there is
    no build folder; WORK.md given by --work: that file's, as before."""
    texts = [open(WORK).read()] if WORK else [run("git", "-C", folder, "show", "HEAD:WORK.md"),
                                               run("git", "-C", REPO, "show", "origin/main:WORK.md")]
    text = next((t for t in texts if f"\n## {head}" in t), texts[0])
    body = text.split(f"\n## {head}", 1)[1].split("\n## ", 1)[0] if f"\n## {head}" in text else ""
    same = lambda a, b: bool(a and b) and a.rstrip(".") == b.rstrip(".")
    found = [{"title": t.rstrip("."), "size": z, "kind": k} for t, z, k in re.findall(r"^\d+\. \*\*(.+?)\*\* \*\((\w+) · (\w+)\)\*", body, re.M)]
    if not WORK:
        for f in sorted(glob.glob(os.path.join(inbox, "remove-*.txt"))):
            start = (open(f).read().splitlines() or [""])[0].strip().rstrip(".")
            found = [i for i in found if not (start and i["title"].startswith(start))]
        for f in sorted(glob.glob(os.path.join(inbox, "*.item"))):
            m = ITEM.search(open(f).read())
            if m:
                pos = int(os.path.basename(f).split("-", 1)[0])
                found.insert(pos - 1, {"title": m.group(1).rstrip("."), "size": m.group(2), "kind": m.group(3)})
    now = None
    if building:
        tag = next((i for i in found if same(i["title"], building)), None)
        if not tag:                                       # taken out of the list by its own build: its tag from elsewhere
            for t in texts + [run("git", "-C", folder, "show", "HEAD~1:WORK.md")]:
                m = re.search(r"\*\*" + re.escape(building.rstrip(".")) + r"\.?\*\* \*\((\w+) · (\w+)\)\*", t)
                if m:
                    tag = {"size": m.group(1), "kind": m.group(2)}
                    break
        now = {"title": building.rstrip("."), "size": (tag or {}).get("size", ""), "kind": (tag or {}).get("kind", "")}
        found = [i for i in found if not same(i["title"], building)]
    out = ([now] if now else []) + found
    return [dict(i, n=n, building=bool(now) and n == 1) for n, i in enumerate(out, 1)]


def queue(building_item, building_bug=None):
    """The feature runner's Queue and the bug runner's Bugs, each as its runner works it (lane_list), the item each
    builds first and marked; what waits for the maintainer (main's); the last flaky tests."""
    W = os.path.expanduser("~/Workspace")
    items = lane_list("Queue", os.path.join(W, "pr-watch-dev"), os.path.join(T, "inbox"), building_item)
    bugs = lane_list("Bugs", os.path.join(W, "pr-watch-bugs"), os.path.join(T, "inbox", "bugs"), building_bug)
    text = open(WORK).read() if WORK else run("git", "-C", REPO, "show", "origin/main:WORK.md")
    section = lambda head: text.split(f"\n## {head}", 1)[1].split("\n## ", 1)[0] if f"\n## {head}" in text else ""
    waiting = section("Waiting for the maintainer").split("\n", 1)[-1]
    parked = [re.sub(r"\*\*(.+?)\*\*.*", r"\1", l.split(" ", 1)[1]) for l in waiting.splitlines()
              if re.match(r"(- |\d+\. )\*\*", l)]
    try:
        flaky = [l.split(None, 3) for l in open(os.path.join(T, "flaky.log")).read().splitlines() if l.strip()][-5:]
    except OSError:
        flaky = []
    return {"next": items, "count": len(items), "parked": parked, "bugs": bugs,  # all of it: the board scrolls
            "flaky": [{"time": f"{f[0]} {f[1]}", "commit": f[2], "test": f[3]} for f in flaky if len(f) == 4]}


def medians(log):
    """The middle length, in minutes, of the last 10 pushes (check passed to pushed; before 2026-10-06, the suite) and
    releases (pushed to released); the tests run in the last suite. <log>: the items' lines only."""
    push, release, passed, pushed = [], [], None, None
    for l in log:
        if not stamp(l):
            continue
        if re.search(r"  (suite \w+: ALL CHECKS PASSED|quick checks \w+|flaky: |\w{7} parses)", l):
            passed = stamp(l)
        elif re.search(r"  pushed (?!the queue)\w+ to main", l):
            if passed:
                push.append((stamp(l) - passed).total_seconds() / 60)
            passed, pushed = None, stamp(l)
        elif "  released v" in l and pushed:
            release.append((stamp(l) - pushed).total_seconds() / 60)
            pushed = None
    middle = lambda xs, least: max(least, round(statistics.median(xs[-10:]))) if xs else least
    tests = re.findall(r"Ran (\d+) tests", "\n".join(log))
    return middle(push, 1), middle(release, 3), int(tests[-1]) if tests else None


def next_version(sha):
    """The release the runner cuts after pushing <sha>: minor when its CHANGELOG's Unreleased has an Added, else patch."""
    last = next((t for t in run("git", "-C", REPO, "tag", "--sort=-v:refname").splitlines()
                 if re.match(r"^v\d+\.\d+\.\d+$", t)), "")
    if not last:
        return "", ""
    major, minor, patch = (int(x) for x in last[1:].split("."))
    log = run("git", "-C", REPO, "show", f"{sha}:CHANGELOG.md")
    unreleased = log.split("## Unreleased", 1)[1].split("\n## ", 1)[0] if "## Unreleased" in log else ""
    if "**Added**" in unreleased:
        return "minor", f"v{major}.{minor + 1}.0"
    return "patch", f"v{major}.{minor}.{patch + 1}"


def check_stage(t, rerun, s, fixing):
    """The Check stage of an item handed to its check: that its scripts parse (seconds); an item checked before
    2026-10-06 shows its full suite, as it ran then."""
    if t:
        exp = round((t["expected"] or 35 * 60) / 60)
        failed = len(t["failed"])
        return {"name": "Check", "state": "running", "value": str(t["minutes"]), "unit": f"of ~{exp} min",
                "fraction": min(0.95, t["seconds"] / (exp * 60)) if exp else 0, "failed": failed,
                "detail": "the full suite" + (f" · ends {t['ends']}" if t["ends"] else "") + (f" · {failed} failed" if failed else ""),
                "weight": max(exp, t["minutes"])}
    if rerun:
        return {"name": "Check", "state": "running", "value": str(rerun["minutes"]), "unit": "min", "fraction": 0.5,
                "detail": f"rerunning {rerun['what']} alone", "weight": 35}
    line = (s or {}).get("checked", "")
    suite = re.search(r"suite \w{7}: ALL CHECKS PASSED.*· (\d+) min$", line)
    if (s or {}).get("check") == "done":
        if suite:                                    # an item's full suite, before the tests job
            return {"name": "Check", "state": "done", "value": suite.group(1), "unit": "min",
                    "detail": f"suite passed {s['checked_at']}", "weight": int(suite.group(1))}
        return {"name": "Check", "state": "done", "value": s["checked_at"] or "✓", "unit": "",
                "detail": "scripts parse" if "parses" in line else "checks passed", "weight": 1}
    bad = re.search(r"does not parse: ?(.*)", line)
    what = ("does not parse: " + " ".join(os.path.basename(f) for f in bad.group(1).split())) if bad else "failed"
    return {"name": "Check", "state": "failed", "value": "✕", "unit": "",
            "detail": what + (" · a fix session works on it" if fixing else ""), "weight": 1}


def flight(log, d):
    """The item furthest along, as four stages (build, check, push, release), each waits, running, done or failed,
    with its number, its words and its weight on the journey bar; and the build after it (running, built or held).
    The check is that the item's scripts parse; the full suite runs in the tests job, on each release. <log>: the
    items' lines only."""
    t, b, s, rerun, rel = d["testing"], d["building"], d.get("ship"), d["rerunning"], d.get("releasing")
    push_min, release_min, _ = medians(log)
    shipping = bool(t or rerun or (s and not s.get("parked") and not all(s[k] == "done" for k in ("check", "push", "release"))))
    if not (shipping or b):
        return None
    hm = lambda at: f"{at:%H:%M}"
    if shipping:
        sha = (t or s)["commit"][:7]
        at = max((i for i, l in enumerate(log) if CHECKED.search(l) and sha in l), default=len(log) - 1)
        ready = max((i for i in range(min(at, len(log) - 1) + 1) if "build session: READY" in log[i]), default=None)
        began = max((i for i in range(ready or 0) if " start: " in log[i]), default=None) if ready is not None else None
        item = log[began].split("start: ", 1)[1].split(" (while")[0] if began is not None else (s or t)["title"]
        cost = re.search(r"· ([\d.]+) M units since \S+ \((\d+) replies\)", log[ready]) if ready is not None else None
        built = round((stamp(log[ready]) - stamp(log[began])).total_seconds() / 60) if began is not None else None
        stages = [{"name": "Build", "state": "done", "value": str(built) if built is not None else "✓", "unit": "min" if built is not None else "",
                   "detail": f"{hm(stamp(log[began]))} – {hm(stamp(log[ready]))} · ready" if began is not None else "ready",
                   "weight": built or d.get("build_minutes") or 30}]
        fixing = any(r["label"] == "fix" and r.get("lane", "") == d.get("lane", "")
                     for r in (d.get("sessions") or {}).get("runner", []))
        stages.append(check_stage(t, rerun, s, fixing))
        kind, version = next_version(sha)
        p, r = (s or {}).get("push", "waits"), (s or {}).get("release", "waits")
        pushed = next((l for l in reversed(log) if re.search(r"  pushed (?!the queue)\w+ to main", l)), "") if p == "done" else ""
        stages.append({"name": "Push", "state": p, "value": pushed[11:16] if pushed else "–", "unit": "",
                       "detail": {"waits": "after the check", "running": "GitHub not reachable · retrying",
                                  "done": "to main", "failed": "main moved: by hand"}[p], "weight": push_min})
        if r == "running" and rel:
            stages.append({"name": "Release", "state": "running", "value": str(rel["minutes"]), "unit": f"of ~{release_min} min",
                           "fraction": min(0.95, rel["seconds"] / (release_min * 60)),
                           "detail": f"{rel['version']} · being cut", "weight": max(release_min, rel["minutes"])})
        else:
            stages.append({"name": "Release", "state": r, "value": (s or {}).get("version") or "–", "unit": "",
                           "detail": "with the next release" if (s or {}).get("later") else
                           {"waits": f"next {kind}, {version}" if version else "after the push", "running": "being cut",
                            "done": "released", "failed": "see the release log"}[r], "weight": release_min})
        eta = ""
        if r == "running" and rel:
            eta = hm(now + datetime.timedelta(minutes=max(0, release_min - rel["minutes"])))
        elif r == "waits" and t and t["ends"]:
            at_ = datetime.datetime.combine(now.date(), datetime.time(*map(int, t["ends"].split(":"))))
            eta = hm(at_ + datetime.timedelta(minutes=push_min + release_min))
        elif r == "waits" and stages[1]["state"] == "done":
            eta = hm(now + datetime.timedelta(minutes=(push_min if p != "done" else 0) + release_min))
        subject = {"item": item.rstrip("."), "commit": sha, "units": float(cost.group(1)) if cost else None,
                   "replies": int(cost.group(2)) if cost else None, "release_eta": eta}
    else:
        exp = b.get("expected") or 30
        stages = [{"name": "Build", "state": "running", "value": str(b["minutes"]), "unit": f"of ~{exp} min",
                   "fraction": min(0.95, b["seconds"] / (exp * 60)),
                   "detail": f"ready ~{now + datetime.timedelta(minutes=max(0, exp - b['minutes'])):%H:%M}",
                   "weight": max(exp, b["minutes"])},
                  {"name": "Check", "state": "waits", "value": "–", "unit": "", "detail": "seconds after the build", "weight": 1},
                  {"name": "Push", "state": "waits", "value": "–", "unit": "", "detail": "after the check", "weight": push_min},
                  {"name": "Release", "state": "waits", "value": "–", "unit": "", "detail": "after the push", "weight": release_min}]
        eta = f"{now + datetime.timedelta(minutes=max(0, exp - b['minutes']) + push_min + release_min):%H:%M}"
        subject = {"item": b["item"].rstrip("."), "commit": "", "units": b.get("cost"), "replies": None, "release_eta": eta}
    size, kind_ = size_kind(subject["item"], subject["commit"], d.get("folder", "pr-watch-dev"))
    after = None
    if shipping and b:
        after = {"state": "building", "item": b["item"].rstrip("."), "minutes": b["minutes"], "expected": b.get("expected")}
    elif shipping and d.get("waiting"):
        after = {"state": "built", "item": d["waiting"].rstrip(".")}
    elif d["runner"].get("stopping") or not d["runner"]["running"]:
        queued = (d.get("queue") or {}).get("next") or []
        if queued:
            after = {"state": "held", "item": queued[0]["title"]}
    return {**subject, "size": size, "kind": kind_, "stages": stages, "next": after}


def built_waiting(lines, building_now, tested=""):
    """The item built and not pushed yet (its READY after the last push), while nothing builds."""
    last_push = max((i for i, l in enumerate(lines) if "pushed " in l), default=-1)
    ready = [l for l in lines[last_push + 1:] if "build session: READY" in l and l.split("READY ")[1][:7] != tested]
    return ready[-1].split("READY ")[1].split(" ", 1)[1].split(" · ")[0] if ready and not building_now else None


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
    stop = None if alive else stopped(lines)
    if not alive:
        state = "stopped" if stop else "off"
    elif os.path.exists(os.path.join(T, "STOP-bugs")):
        state = "stopping"
    elif paused(lines):
        state = "paused"
    else:
        state = "building" if b else "shipping" if shipping_now else "waiting" if (
            "no bugs queued" in last or os.path.exists(os.path.join(T, ".bugs-idle"))) else "running"
    return {"runner": {"running": alive, "state": state, "last": last[11:], "stopped": stop, "paused": paused(lines),
                       "stopping": state == "stopping"},
            "building": b, "ship": ship, "releasing": rel, "waiting": built_waiting(lines, b),
            "inbox": [open(f).read().split("**")[1] for f in sorted(glob.glob(os.path.join(T, "inbox", "bugs", "*.item")))]}


def main():
    start = since()
    log = open(LOG).read().splitlines()
    _, job = TJ.parse(log)
    items, bug_lines = lanes(log, job)                # the feature runner's lines and the bug runner's, apart
    table = ps()
    tree = bug_tree(table)
    fetch()
    data = {"now": f"{now:%H:%M}"}
    data["released"] = releases([l for l in log if " released v" in l and stamp(l) and stamp(l) > start])
    data["settled"] = [l[16:].strip() for l in items if stamp(l) and stamp(l) > start and re.search(r"  (parked \"|flaky: )", l)]
    durations = [float(m.group(1)) for m in re.finditer(r"Ran \d+ tests in ([\d.]+)s", "\n".join(items))][-3:]
    mine, jobs = suites(table)
    data["testing"] = testing(mine, durations)
    data["rerunning"] = rerunning(mine)
    data["releasing"] = releasing(table, tree)
    own, other, elsewhere = sessions(table, tree) if JSON else ([], [], 0)
    data["building"] = building(items, table, own, tree)
    tested = run("git", "-C", TEST, "rev-parse", "HEAD")[:7] if data["testing"] else ""
    data["waiting"] = built_waiting(items, data["building"], tested)
    data["inbox"] = [open(f).read().split("**")[1] for f in sorted(glob.glob(os.path.join(T, "inbox", "*.item")))]
    last = items[-1] if items else ""
    running = bool([p for p in procs(r"run-queue.sh (loop|push|ship|fix)", table=table)   # a hand restart (push or ship
                    if p[2] not in tree])                                                 # first, then start) runs too
    mark = os.path.join(T, ".restarting")               # run-queue.sh restart: stops after its item, starts at once
    restarting = os.path.exists(mark) and now.timestamp() - os.path.getmtime(mark) < 3 * 3600
    data["runner"] = {"running": running or restarting, "last": last[11:], "paused": paused(items), "restarting": restarting,
                      "stopped": None if running or restarting else stopped(items)}
    data["failing"] = failing(items)
    data["tests_job"] = tests_job(log, table, jobs)
    tries = []
    try:
        tries = [int(t) for t in open(os.path.join(T, ".watchdog-tries")).read().split() if t.isdigit()]
    except OSError:
        pass
    said_by = [l for l in log if " watchdog: " in l]
    data["watchdog"] = {"running": bool(procs(r"run-queue.sh watch", table=table)),
                        "doctors": sum(1 for t in tries if t > now.timestamp() - 43200), "doctors_max": 3,
                        "last": f"{said_by[-1][11:16]} {said_by[-1].split('watchdog: ', 1)[1]}" if said_by else "",
                        "since": [f"{l[11:].split('watchdog: ', 1)[1]} ({l[11:16]})" for l in said_by
                                  if stamp(l) and stamp(l) > start]}
    data["usage"] = usage()
    data["pause"] = held()
    data["runner"]["stopping"] = running and os.path.exists(os.path.join(T, "STOP")) and not restarting
    data["bugs"] = bug_runner(bug_lines, table, tree, own, items)
    data["queue"] = queue(data["building"]["item"] if data["building"] else None,
                          data["bugs"]["building"]["item"] if data["bugs"]["building"] else None)
    data["bugs"]["queue"] = {"next": data["queue"].pop("bugs"), "count": 0}
    data["bugs"]["queue"]["count"] = len(data["bugs"]["queue"]["next"])
    if JSON:
        data["sessions"] = {"runner": own, "other": other, "elsewhere": elsewhere}
        data["releases"] = releases([l for l in log if " released v" in l and stamp(l)][-10:])[::-1]   # the board scrolls them
        data["log"] = [f"{when(stamp(l))} {l[17:240]}" for l in log if stamp(l)][-30:][::-1]
    if data["building"]:
        data["building"]["expected"] = build_minutes(items)
        data["building"]["size"], data["building"]["kind"] = size_kind(data["building"]["item"])
    data["suite_minutes"] = TJ.suite_minutes(log)
    data["ship"] = shipping(items, data["testing"]["commit"] if data["testing"] else "", data["releasing"])
    data["flight"] = flight(items, data)
    bugs = data["bugs"]
    bugs["flight"] = flight(bug_lines, {**bugs, "testing": None, "rerunning": None, "queue": bugs["queue"],
                                        "sessions": data.get("sessions"), "lane": "bugs", "folder": "pr-watch-bugs"})
    bugs.pop("releasing")
    if JSON:
        paid = BOARD.costs(items, REPO)               # what builds cost: the usual one, and what each release shipped
        paid_bugs = BOARD.costs(bug_lines, REPO)      # each runner's own: a fix session follows its own lane's check
        data["usual_build"] = paid["usual"]
        bugs["usual_build"] = paid_bugs["usual"] or paid["usual"]
        by_subject = {**paid["by_subject"], **paid_bugs["by_subject"]}
        for r in data["releases"]:
            spent = [by_subject.get(s) for s in release_subjects(r["tag"])]
            r["cost"] = round(sum(c for c in spent if c), 2) if any(spent) else None
        data["stuck"] = BOARD.stuck(data, now)
        print(json.dumps(data))
    else:
        print("\n".join(text(data, start)))
    if "--peek" not in sys.argv:
        open(SEEN, "w").write(now.isoformat(timespec="minutes"))


def gate_words(u):
    """What the gate does this week, as the board says it: off (gate.json "on": false), no pause (its pause point,
    calendar + points, at or past where it turns off, 100 - points), or where builds pause and where it turns off."""
    points, off = u["gate_points"], u["gate_open_from_used"]
    if not u.get("gate_on", True):
        return f"gate off: builds never pause ({points:g} when on)"
    if u["calendar"] is not None and u["calendar"] + points >= off:
        return f"no pause this week: the gate is off from {off:g} %"
    return f"builds pause at {points:g} % ahead, off from {off:g} % of the week"


def ship_words(x):
    """One stage after the build, in a few words: "scripts parse", "pushed 00:31", "release: v1.76.3 · being cut"."""
    name = x["name"].lower()
    if x["state"] == "done":
        return {"check": x["detail"], "push": f"pushed {x['value']}", "release": f"released {x['value']}"}[name]
    if x["state"] == "running":
        return f"{name}: {x['detail']}, {x['value']} {x['unit']}".rstrip()
    if x["state"] == "failed":
        return f"{name} failed: {x['detail']}"
    return f"{name} {x['detail']}"


def bug_words(b):
    """The bug runner in one plain line."""
    r, f, n = b["runner"], b["flight"], b["queue"]["count"]
    listed = (f"{n} bug{'s' if n != 1 else ''} in its list" if n else "no bug in its list") \
        + (f", {len(b['inbox'])} in inbox/bugs" if b["inbox"] else "")
    if r["state"] == "off":
        return f"Bug runner: not running (run-queue.sh start starts it); {listed}."
    if r["state"] == "stopped":
        s = r["stopped"]
        return f"Bug runner: stopped at {s['time']}{' on ' + s['item'].rstrip('.') if s['item'] else ''}: {s['why']}; {listed}."
    if r["state"] == "waiting":
        return "Bug runner: waiting for a bug (it looks at main every 5 min)" + (f"; {len(b['inbox'])} in inbox/bugs" if b["inbox"] else "") + "."
    doing = ""
    if b["building"]:
        doing = f"building {b['building']['item'].rstrip('.')} ({b['building']['minutes']} min in)"
    if f and f["commit"]:
        doing = (doing + "; " if doing else "") + f"shipping {f['item']} ({f['commit']}): " + ", ".join(ship_words(x) for x in f["stages"][1:])
    state = {"paused": "paused by the usage gate", "stopping": "stops after this bug"}.get(r["state"], "")
    return "Bug runner: " + "; ".join(x for x in (state, doing, listed) if x) + "."


def text(d, start):
    lines = [f"Released {r['tag']} ({r['time']}): " + "; ".join(r["titles"]) for r in d["released"]]
    if not d["released"]:
        lines.append(f"Nothing released since {start:%H:%M}.")
    lines += [("Parked (waits for you in WORK.md): " if "parked" in l else "Shipped past a flaky test: ") + l
              for l in d["settled"]]                  # what the runner settled by itself: say it, it waits for you
    f = d.get("flight")
    if f and f["commit"]:                             # handed to its check: the check, the push and the release
        lines.append(f"Being shipped: {f['item']} ({f['commit']}): " + ", ".join(ship_words(x) for x in f["stages"][1:])
                     + (f"; release about {f['release_eta']}" if f["release_eta"] else "") + ".")
    if d["building"]:
        b = d["building"]
        lines.append(f"Being built: {b['item']} ({b['minutes']} min in){': ' + b['note'][:140] if b['note'] else ''}")
    if d["waiting"]:
        lines.append("Built, next to ship: " + d["waiting"])
    if d["tests_job"]:
        lines.append(TJ.words(d["tests_job"]))
    lines.append(bug_words(d["bugs"]))
    if d["inbox"]:
        lines.append("Inbox (joins the queue at the next build): " + "; ".join(d["inbox"]))
    p = d["pause"]
    if p:
        lines.append((f"Paused by you since {p['since']}: no Claude session starts until Resume" if p["by"] == "you" else
                      f"Paused since {p['since']}: no network, it goes on by itself when the health check is green")
                     + (f" (not answering: {', '.join(p['waiting_for'])})" if p["waiting_for"] else "") + ".")
    r = d["runner"]
    if not r["running"]:
        lines.append(f"The runner is NOT running. Last line: {r['last']}")
        s = r["stopped"]
        if s:
            lines.append(f"Stopped on: {s['item'] or 'no item'} ({s['time']}): {s['why']}"
                         + (f". Its session's last words: {s['said']}" if s["said"] else ""))
    elif re.search(r"paused by the usage gate|stopping|queue is empty", r["last"]):
        lines.append(f"Runner: {r['last']}")
    lines += [f"Failed: {f['test']}: {f['error']}" for f in d["failing"]]
    lines += [f"Watchdog: {l}" for l in d["watchdog"]["since"]]
    if not d["watchdog"]["running"]:
        lines.append("The watchdog is not running (run-queue.sh start starts it).")
    u = d["usage"]
    if u:
        rule = gate_words(u)
        against = (f", {u['pace']} of the calendar ({u['calendar']}%; {rule})"
                   if u["calendar"] is not None else "").replace("on pace of the calendar", "on pace with the calendar")
        lines.append(f"Usage: {u['week']}% of the week{against}.")   # the week only: the 5-hour windows never run out (2026-10-04)
    return lines


if __name__ == "__main__":
    main()
