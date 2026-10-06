"""progresslists.py: what progress.py reads besides the runners' flight: the releases and their subjects, the Queue
and the Bugs as each runner works them, the sessions and what each costs, usage against the gate, and the pause."""
import datetime
import glob
import json
import os
import re

from progressbase import BOARD, GATE, JSON, REPO, S, T, WORK, load, now, paths, run, stamp, title, when

USAGE = os.path.join(S, ".progress-usage")          # --json: usage.py's line, kept 30 s
RELEASED = os.path.join(S, ".progress-releases.json")  # each release's subjects, by its tag's commit: they never change
COSTS = os.path.join(S, ".progress-costs.json")      # --json: each runner session's own cost, by its log's size
USAGE_PY = os.path.join(paths.USAGE, "usage.py")     # the week, the 5 h window and each reply's units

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
        tmp = f"{RELEASED}.{os.getpid()}.tmp"          # the board's read and /progress may write at once
        with open(tmp, "w") as f:
            json.dump({k: v for k, v in _released.items() if k != "@tags"}, f)
        os.replace(tmp, RELEASED)
    return _released[sha]


def titles(tag):
    return [title(s) for s in release_subjects(tag) if not s.startswith(("Release ", "WORK.md:", "Skills: edits"))]


def releases(lines):
    return [{"tag": l.split("released ")[1].strip(), "time": l[11:16], "when": when(stamp(l)),
             "titles": titles(l.split("released ")[1].strip())} for l in lines]


def held():
    """The runners' pause (run-queue.sh ready): by the maintainer (PAUSED, the dev board's Pause; it waits for Resume)
    or by the health check (health.json: GitHub, Claude's servers or Claude's login not answering; it goes on by itself
    once green). {"by": "you" | "network", "since": "HH:MM", "waiting_for": [what does not answer]}, or None. A
    health.json older than 5 min (the health loop off) says nothing."""
    try:
        h = json.load(open(paths.HEALTH))
        fresh = (now - datetime.datetime.fromisoformat(h["at"])).total_seconds() < 300
    except (OSError, ValueError, KeyError):
        h, fresh = {}, False
    red = h.get("failing") or [] if fresh and not h.get("green") else []
    try:
        since = open(paths.PAUSED).read().strip()[11:16]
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
        out = run("/usr/bin/python3", USAGE_PY).splitlines()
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
    logs = glob.glob(f"{root}/*/{sid}.jsonl") + glob.glob(f"{root}/*/{sid}/**/*.jsonl", recursive=True)
    try:
        kept = json.load(open(COSTS))
    except (OSError, ValueError):
        kept = {}
    fresh, total, units = {}, 0.0, None
    for path in logs:
        st = os.stat(path)
        key = f"{st.st_size}:{int(st.st_mtime)}"
        if kept.get(path, [None])[0] != key:
            units = units or load(USAGE_PY)
            kept[path] = [key, sum(u for _, u, _ in units.replies(path))]
        fresh[path] = kept[path]
        total += kept[path][1]
    others = {p: v for p, v in kept.items() if p not in fresh and os.path.exists(p)}
    tmp = f"{COSTS}.{os.getpid()}.tmp"                 # the board's read and /progress may write at once
    with open(tmp, "w") as out:
        json.dump({**dict(list(others.items())[-20:]), **fresh}, out)
    os.replace(tmp, COSTS)
    return round(total / 1e6, 2)


def answer_of(pid):
    """The answer file of the runner session <pid>: run-queue.sh keeps the session's pid in <answer>.pid while it runs."""
    for f in glob.glob(os.path.join(T, "sessions", "*.pid")):
        try:
            if open(f).read().strip() == str(pid):
                return f[:-4]
        except OSError:
            continue
    return None


def steps(answer, n=12):
    """A runner session's last <n> steps, as live.py writes them beside its answer (<answer>.live). The dev board's
    Watch."""
    if not answer:
        return []
    path = answer + ".live" if os.path.exists(answer + ".live") else paths.LIVE_LOG   # a session live.py began without it
    try:
        with open(path, errors="replace") as live:
            return [l.rstrip("\n") for l in live.readlines()[-n:]]
    except OSError:
        return []


def how(answer):
    """What a runner session runs on, as run-queue.sh wrote it beside its answer (<answer>.how): "opus · xhigh ·
    workflows off"; empty for a session started before it did."""
    try:
        with open(answer + ".how") as f:
            return f.readline().strip()               # its second line: the lane (board/defaultmodel.py)
    except (OSError, TypeError):
        return ""


def sessions(table, tree, tools_tree=frozenset()):
    """The runners' own claude -p sessions (each next to its live.py, which names it; "lane": bugs for the bug
    runner's, tools for the tools runner's, errors for the errors loop's triage) and the other Claude Code sessions in
    pr-watch's development folders (claude agents --json; the rest, the installed PR Watch's reviews among them, only
    counted)."""
    labels = {}
    for pid, ppid, _, command in table:
        m = re.search(r"live\.py (\S+) (\S+)$", command)
        if m:
            labels[ppid] = m.group(2)
    lane = lambda pid, label: "bugs" if pid in tree else "tools" if pid in tools_tree else "errors" if label == "triage" else ""
    own = [{"label": labels[ppid], "pid": pid, "minutes": s // 60, "cost": cost(pid), "lane": lane(pid, labels[ppid]),
            "steps": steps(answer), "how": how(answer)}
           for pid, ppid, s, command in table if command.startswith("claude -p ") and ppid in labels
           for answer in [answer_of(pid)]]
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


def groom():
    """The weekly groom (run-queue.sh groom_week, runner/groom.py: state/groom.json): when it looked, how many items it
    dropped, and what it asks the maintainer about; None before its first look."""
    try:
        with open(paths.state("groom.json")) as f:
            r = json.load(f)
        at = datetime.datetime.fromisoformat(r["at"])
    except (OSError, ValueError, KeyError, TypeError):
        return None
    return {"when": when(at), "dropped": len(r.get("dropped") or []),
            "asks": [{k: a.get(k, "") for k in ("list", "title", "why")} for a in r.get("asks") or []]}


def queue(building_item, building_bug=None):
    """The feature runner's Queue and the bug runner's Bugs, each as its runner works it (lane_list), the item each
    builds first and marked; what waits for the maintainer (main's); the last flaky tests; the weekly groom."""
    W = os.path.expanduser("~/Workspace")
    items = lane_list("Queue", os.path.join(W, "pr-watch-dev"), os.path.join(T, "inbox"), building_item)
    bugs = lane_list("Bugs", os.path.join(W, "pr-watch-bugs"), os.path.join(T, "inbox", "bugs"), building_bug)
    text = open(WORK).read() if WORK else run("git", "-C", REPO, "show", "origin/main:WORK.md")
    section = lambda head: text.split(f"\n## {head}", 1)[1].split("\n## ", 1)[0] if f"\n## {head}" in text else ""
    waiting = section("Waiting for the maintainer").split("\n", 1)[-1]
    parked = [re.sub(r"\*\*(.+?)\*\*.*", r"\1", l.split(" ", 1)[1]) for l in waiting.splitlines()
              if re.match(r"(- |\d+\. )\*\*", l)]
    try:
        flaky = [l.split(None, 3) for l in open(paths.FLAKY).read().splitlines() if l.strip()][-5:]
    except OSError:
        flaky = []
    return {"next": items, "count": len(items), "parked": parked, "bugs": bugs, "groom": groom(),  # all of it: the board scrolls
            "flaky": [{"time": f"{f[0]} {f[1]}", "commit": f[2], "test": f[3]} for f in flaky if len(f) == 4]}
