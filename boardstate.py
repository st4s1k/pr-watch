"""boardstate.py: what the dev board reads besides the runner's own log, for progress.py --json. Read only: it never
writes into PR Watch's folder, never types into a session.

  stuck(...)          what waits on nobody: the runner stopped, a failed test, the watchdog out of doctors, a channel
                      message nobody answered for 5 min, a PR Watch session with input typed and not sent
  pr_watch(...)       PR Watch's own sessions named from its records (a review, a private review, a channel's review
                      side, its timer), each matched to Claude Code's session list so it shows once
  costs(log, repo)    what each item cost (its build and fix sessions, by commit subject) and the usual build
"""
import datetime
import json
import os
import re
import statistics
import subprocess

HOME = os.path.expanduser("~")
NO_ANSWER_MIN = 5                                         # a channel message waits this long before it counts
UNSENT_MIN = 2                                            # typed input untouched this long counts
NOT_QUESTIONS = {"ack", "leave", "close"}
OURS = {"review", "pr-watch"}                             # PR Watch's own side and this dev session: a wait on them is ours


def run(*c):
    try:
        return subprocess.run(c, capture_output=True, text=True, timeout=20).stdout
    except (OSError, subprocess.TimeoutExpired):
        return ""


def state_dir():
    """PR Watch's state folder, as the open-channel skill's config says."""
    out = run("bash", os.path.join(HOME, ".claude/skills/open-channel/config.sh"), "state_dir").strip()
    return out if out and os.path.isdir(out) else ""


def load(path, empty):
    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return empty


def parse_stamp(text):
    return datetime.datetime.fromisoformat(text.replace("Z", "+00:00")).astimezone().replace(tzinfo=None)


def short(path):
    return (path or "").replace(HOME, "~")


def related(cwd, sd):
    """A session's folder is pr-watch's: the repo, a worktree or tools folder next to it (pr-watch-*), or PR Watch's
    state folder. Other folders (service repos, the ticket board) are only counted."""
    cwd = os.path.realpath(cwd or "/")
    work = os.path.realpath(os.path.join(HOME, "Workspace"))
    first = os.path.relpath(cwd, work).split(os.sep)[0] if cwd.startswith(work + os.sep) else ""
    inside = lambda root: cwd == root or cwd.startswith(root + os.sep)
    return first == "pr-watch" or first.startswith("pr-watch-") or bool(sd and inside(os.path.realpath(sd)))


# ---------- channels: a message to someone that nobody answered ----------

HEADER = re.compile(r"^### \[(\d{4}-\d\d-\d\d \d\d:\d\d)\] (.+?) → (.+?): ?(.*)$")


def messages(path):
    try:
        with open(path, errors="replace") as f:
            found = [HEADER.match(l.rstrip("\n")) for l in f]
    except OSError:
        return []
    return [{"at": datetime.datetime.strptime(m.group(1), "%Y-%m-%d %H:%M"), "from": m.group(2).strip(),
             "to": [t.strip() for t in m.group(3).split(",")], "text": m.group(4).strip()} for m in found if m]


def replies(said, i):
    """True when message i answers the one before it between the same two sides (that side wrote last), and asks
    nothing back (no question mark): an answer waits for nobody."""
    m = said[i]
    before = next((n for n in reversed(said[:i]) if {n["from"], *n["to"]} >= {m["from"], *m["to"]} or
                   (n["from"] in m["to"] and m["from"] in n["to"])), None)
    return bool(before and before["from"] in m["to"] and m["from"] in before["to"] and "?" not in m["text"])


def channel_waits(name, path, now):
    """The oldest message to PR Watch's review side or to this dev session (OURS) that no later message from that
    side answers (acks, leaves and closes ask nothing, nor does an answer), waiting NO_ANSWER_MIN or more; PR Watch's
    own "no answer from" line is a sign too. A message to one of your own sessions (billing, orders) is that
    session's business, not the development flow's: it may be busy fixing."""
    said = messages(path)
    rows = []
    for i, m in enumerate(said):
        if m["text"].lower().split(" ")[0].rstrip(".:") in NOT_QUESTIONS or m["to"] == ["all"] or replies(said, i):
            continue
        waiting = [t for t in m["to"] if t in OURS and t != m["from"] and not any(n["from"] == t for n in said[i + 1:])]
        age = (now - m["at"]).total_seconds() / 60
        if waiting and age >= NO_ANSWER_MIN:
            rows.append({"key": f"channel:{name}:{m['at']:%H%M}:{m['from']}", "tone": "warning" if age < 30 else "error",
                         "what": f"channel {name}: {m['from']} → {', '.join(waiting)} has no answer: {m['text']}",
                         "since": f"{m['at']:%H:%M}", "minutes": int(age)})
            break
    last = said[-1] if said else None
    if last and last["from"] == "pr-watch" and "no answer from" in last["text"] and not rows:
        rows.append({"key": f"channel:{name}:noanswer:{last['at']:%H%M}", "tone": "warning",
                     "what": f"channel {name}: {last['text']}", "since": f"{last['at']:%H:%M}",
                     "minutes": int((now - last["at"]).total_seconds() / 60)})
    return rows


def open_channels(sd):
    """[(name, file)] of the channels open now: the registry's rows."""
    try:
        with open(os.path.join(sd, "channels", "REGISTRY.md")) as f:
            rows = [l.strip().strip("|").split("|") for l in f if l.startswith("|")]
    except OSError:
        return []
    return [(name.strip(), path.strip()) for name, path in (r for r in rows if len(r) == 2)
            if name.strip() not in ("name", "") and not set(name.strip()) <= {"-"}]


# ---------- PR Watch's sessions ----------

def windows():
    """[{session, target, pid, activity}] of every window on PR Watch's own tmux server."""
    out = run("tmux", "-L", "pr-watch", "list-windows", "-a", "-F",
              "#{session_name}\t#{session_name}:#{window_index}\t#{pane_pid}\t#{window_activity}")
    found = []
    for l in out.splitlines():
        parts = l.split("\t")
        if len(parts) == 4 and parts[3].isdigit():
            found.append({"session": parts[0], "target": parts[1], "pid": parts[2], "activity": int(parts[3])})
    return found


def unsent(screen):
    """The text typed into Claude Code's input and not sent: the lines between the input box's two rules, from ❯."""
    lines = screen.rstrip("\n").split("\n")
    rules = [i for i, l in enumerate(lines) if l.count("─") >= 20]
    if len(rules) < 2:
        return ""
    box = lines[rules[-2] + 1:rules[-1]]
    if not box or not box[0].startswith("❯"):
        return ""
    return " ".join(l.strip() for l in [box[0][1:], *box[1:]] if l.strip())


def pr_watch(sd, agents, now):
    """PR Watch's sessions, named from its records, each with its Claude Code session when one matches (by session id,
    else by pid), and any input typed and not sent; and the set of Claude Code session ids they took."""
    records = load(os.path.join(sd, "background", "sessions.json"), {}) if sd else {}
    reopened = load(os.path.join(sd, "background", "reopened.json"), {}) if sd else {}
    channels = load(os.path.join(sd, "channels", "pr-channels.json"), {}) if sd else {}
    by_tmux = {c.get("tmux"): c for c in channels.values() if isinstance(c, dict) and c.get("tmux") and not c.get("closed")}
    by_id = {a.get("sessionId"): a for a in agents if a.get("sessionId")}
    by_pid = {str(a.get("pid")): a for a in agents if a.get("pid")}
    found, taken = [], set()
    for w in windows():
        name, rec = w["session"], records.get(w["session"]) or reopened.get(w["session"])
        detail, folder, sid = "", "", None
        if name == "pr-watch-timer":
            label, kind = "PR Watch's review timer", "timer"
        elif name in by_tmux:
            label, kind, sid = f"channel {by_tmux[name].get('name', name)} · review side", "channel", by_tmux[name].get("session")
        elif isinstance(rec, dict) and rec.get("repo"):
            what = "private review" if rec.get("private") else "conflict pass" if rec.get("conflict") else "review"
            label, kind, sid = f"{what} {rec['repo']} #{rec.get('pr')}", "review", rec.get("session")
            folder = short(rec.get("where") or rec.get("copy"))
            try:
                if rec.get("passEndedAt"):
                    until = parse_stamp(rec["passEndedAt"]) + datetime.timedelta(minutes=int(rec.get("stay") or 0))
                    detail = f"open for questions until {until:%H:%M}"
                elif rec.get("startedAt"):
                    detail = f"reviewing since {parse_stamp(rec['startedAt']):%H:%M}"
            except (TypeError, ValueError):
                pass
            if name in reopened:
                label = "reopened " + label
        else:
            label, kind = name, "other"
        agent = by_id.get(sid) or by_pid.get(w["pid"])
        if agent:
            taken.add(agent.get("sessionId"))
        state = (agent or {}).get("status") or (agent or {}).get("state") or ("running" if kind == "timer" else "")
        started = (agent or {}).get("startedAt")
        typed = "" if kind == "timer" else unsent(run("tmux", "-L", "pr-watch", "capture-pane", "-p", "-t", w["target"]))
        found.append({"name": label, "kind": kind, "tmux": name, "state": state, "detail": detail, "folder": folder,
                      "minutes": int((now.timestamp() * 1000 - started) // 60000) if started else None,
                      "unsent": typed, "quiet": int((now.timestamp() - w["activity"]) // 60)})
    return found, taken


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

def stuck(d, sd, ours, now):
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
    elif b.get("state") == "off" and ((d.get("bugs") or {}).get("queue") or {}).get("count"):
        n = d["bugs"]["queue"]["count"]
        rows.append({"key": "bugs-off", "tone": "warning", "what": f"{n} bug{'s' if n != 1 else ''} wait: the bug runner is not running",
                     "since": "", "minutes": None})
    w = d["watchdog"]
    if w["doctors"] >= w["doctors_max"]:
        rows.append({"key": f"doctors:{now:%Y%m%d}", "tone": "error",
                     "what": f"the watchdog used {w['doctors']} of {w['doctors_max']} doctor sessions in 12 h", "since": "", "minutes": None})
    elif not w["running"] and r["running"]:
        rows.append({"key": "watchdog-off", "tone": "warning", "what": "the watchdog is not running", "since": "", "minutes": None})
    for name, path in open_channels(sd) if sd else []:
        rows += channel_waits(name, path, now)
    for s in ours:
        if s["unsent"] and s["quiet"] >= UNSENT_MIN:
            rows.append({"key": f"unsent:{s['tmux']}:{s['unsent'][:40]}", "tone": "warning",
                         "what": f"{s['name']}: input typed, not sent: {s['unsent']}",
                         "since": f"{now - datetime.timedelta(minutes=s['quiet']):%H:%M}", "minutes": s["quiet"]})
    seen, kept = set(), []
    for row in rows:
        if row["key"] not in seen:
            seen.add(row["key"])
            kept.append(row)
    return sorted(kept, key=lambda x: (x["tone"] != "error", -(x["minutes"] or 0)))
