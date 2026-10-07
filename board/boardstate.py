"""boardstate.py: what the dev board reads besides the runner's own log, for progress.py --json. Read only.

  stuck(d, now)       what waits on nobody in the development flow: a runner stopped, a failed test, the watchdog out
                      of doctors or off
  related(cwd)        a session folder of pr-watch's development (the repo, its pr-watch-* worktrees and tools)
  costs(log, repo)    what each item cost (its build and fix sessions, by commit subject) and the usual build

The installed PR Watch's own sessions (reviews, private reviews, channels, its timer) are not the development flow and
stay off the board (the maintainer, 2026-10-06: "why do we track PR Watch (the app) sessions? it is not related to
the development pipeline").
"""
import os
import re
import statistics
import subprocess

HOME = os.path.expanduser("~")


def run(*c):
    try:
        return subprocess.run(c, capture_output=True, text=True, timeout=20).stdout
    except (OSError, subprocess.TimeoutExpired):
        return ""






def related(cwd):
    """A session's folder is pr-watch's development: the repo, a worktree or tools folder next to it (pr-watch-*).
    Other folders (service repos, the ticket board, the installed PR Watch's state folder) are only counted."""
    cwd = os.path.realpath(cwd or "/")
    work = os.path.realpath(os.path.join(HOME, "Workspace"))
    first = os.path.relpath(cwd, work).split(os.sep)[0] if cwd.startswith(work + os.sep) else ""
    return first == "pr-watch" or first.startswith("pr-watch-")


# ---------- costs ----------

COST = re.compile(r"(build|fix) session: READY ([0-9a-f]{7,40}) .*?· ([\d.]+) M units since \S+ \((\d+) replies\)")


def costs(log, repo):
    """{"usual": the middle of the last 10 builds (M units), "by_subject": {commit subject: M units}}: each build and
    fix session's cost, put on the commit it made; a rebase or a replay keeps the subject, so a released commit
    finds what it cost by its subject. A fix session amends the commit whose check failed just before it (its
    scripts did not parse; before 2026-10-06 its suite failed): when it changed the subject, the build's cost moves
    to the new one. <log>: the items' lines (progress.py leaves the tests job's out)."""
    made, failed = [], None
    for l in log:
        bad = re.search(r"  (?:suite|quick checks) (\w{7})[ :].*(?i:fail)|  (\w{7}) does not parse", l)   # its check failed
        if bad:
            failed = bad.group(1) or bad.group(2)
        m = COST.search(l)
        if m:
            made.append((m.group(1), m.group(2), float(m.group(3)), failed if m.group(1) == "fix" else None))
    made = made[-60:]
    builds = [c for kind, _, c, _ in made if kind == "build"]
    shas = sorted({sha for _, sha, _, _ in made} | {f for *_, f in made if f})
    subjects = {}
    if shas:
        for l in run("git", "-C", repo, "show", "-s", "--format=%h%x09%H%x09%s", *shas).splitlines():
            parts = l.split("\t", 2)
            if len(parts) == 3:
                subjects[parts[0][:7]] = subjects[parts[1]] = parts[2]
    of = lambda sha: subjects.get(sha) or subjects.get(sha[:7])
    by_subject = {}
    for kind, sha, c, amended in made:
        subject = of(sha)
        if not subject:
            continue
        by_subject[subject] = round(by_subject.get(subject, 0) + c, 2)
        before = of(amended) if amended else None
        if before and before != subject and before in by_subject:
            by_subject[subject] = round(by_subject[subject] + by_subject.pop(before), 2)
    return {"usual": round(statistics.median(builds[-10:]), 2) if builds else None, "by_subject": by_subject}


# ---------- what is stuck ----------

def stuck(d, now):
    """[{key, tone, what, since, minutes}]: red first, then amber, oldest first."""
    rows = []
    r = d["runner"]
    if not r["running"] and r.get("stopped"):
        s = r["stopped"]
        rows.append({"key": f"stopped:{s.get('time')}:{s.get('item')}", "tone": "error",
                     "what": f"runner stopped: {s.get('why') or 'see the log'}", "since": s.get("time", ""), "minutes": None})
    for f in (d.get("failing") or []) + ((d.get("testing") or {}).get("failed") or []):
        rows.append({"key": f"failed:{f['test']}", "tone": "error",
                     "what": f"{f['test'].split('.')[-1]} failed: {f['error']}", "since": "", "minutes": None})
    b = (d.get("bugs") or {}).get("runner") or {}
    if b.get("stopped"):                          # the watchdog does not watch the bug runner: a stop waits on nobody
        s = b["stopped"]
        rows.append({"key": f"bugs-stopped:{s.get('time')}:{s.get('item')}", "tone": "error",
                     "what": f"bug runner stopped: {s.get('why') or 'see the log'}", "since": s.get("time", ""), "minutes": None})
    elif b.get("state") == "off" and not d.get("stop") and ((d.get("bugs") or {}).get("queue") or {}).get("count"):
        n = d["bugs"]["queue"]["count"]
        rows.append({"key": "bugs-off", "tone": "warning", "what": f"{n} bug{'s' if n != 1 else ''} wait: the bug runner is not running",
                     "since": "", "minutes": None})
    w = d["watchdog"]
    if w["doctors"] >= w["doctors_max"]:
        rows.append({"key": f"doctors:{now:%Y%m%d}", "tone": "error",
                     "what": f"the watchdog used {w['doctors']} of {w['doctors_max']} doctor sessions in 12 h", "since": "", "minutes": None})
    elif not w["running"] and r["running"] and not d.get("stop"):   # Stop ends the watchdog first: no alarm
        rows.append({"key": "watchdog-off", "tone": "warning", "what": "the watchdog is not running", "since": "", "minutes": None})
    seen, kept = set(), []
    for row in rows:
        if row["key"] not in seen:
            seen.add(row["key"])
            kept.append(row)
    return sorted(kept, key=lambda x: (x["tone"] != "error", -(x["minutes"] or 0)))
