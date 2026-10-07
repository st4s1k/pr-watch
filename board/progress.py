#!/usr/bin/python3
"""progress.py [--since ISO|--all] [--peek] [--json] [--tests-job PATH]: the queue runner's progress in a few plain lines,
ready to pass on.

Released (since the last call, or --since), the item in flight (built, its parse check, push and release), being built
(its last note), the tests job (the full suite on each release, beside the builds: running, passed, or failed with the
tests it queued as bug items), the inbox, usage, and whether the runner runs; a stopped runner says on what and why.
Keeps the time of the last call in state/.progress-seen; --peek leaves it as it was. No tokens: answer "how's the progress?"
with its output. --tests-job reads another tests-job.json (a check of each state).

--json: everything the dev board mod (devboard/) draws, as one object: runner, watchdog, build, flight, tests job,
sessions, queue, releases, usage, PR Watch's error records the runner triaged (errors), the tools' own queue, its
item in flight and the tools runner (tools) and the log's last lines. The mod only draws it; it fetches main at most once a minute.

This file puts the read together and says it in words; the readers are its parts beside it: progressrunner.py,
progressflight.py, progresslists.py, progresserrors.py and progresstools.py, on what they share in progressbase.py."""
import datetime
import glob
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))   # its parts, one copy shared: one clock, one cache
from progressbase import BOARD, JSON, LOG, REPO, S, T, TEST, TJ, now, paths, procs, ps, run, stamp, when  # noqa: E402
from progresserrors import errors  # noqa: E402
from progressflight import build_minutes, built_waiting, flight, shipping, size_kind  # noqa: E402
from progresslists import held, queue, release_subjects, releases, sessions, usage  # noqa: E402
import defaultmodel  # noqa: E402
import progressstop  # noqa: E402
import progresstools  # noqa: E402
import settings  # noqa: E402   runner/settings.py: the runners' session settings (state/sessions.json)
from progressrunner import (bug_runner, bug_tree, building, failing, lanes, not_applied, paused, planned,  # noqa: E402
                            releasing, rerunning, stopped, suites, testing, tests_job, tree_of)

SEEN = os.path.join(S, ".progress-seen")
FETCHED = os.path.join(S, ".progress-fetched")       # --json: the last fetch of main (the pane reads every 5 s)


def since():
    if "--all" in sys.argv:
        return now - datetime.timedelta(hours=12)
    if "--since" in sys.argv:
        return datetime.datetime.fromisoformat(sys.argv[sys.argv.index("--since") + 1])
    try:
        return datetime.datetime.fromisoformat(open(SEEN).read().strip())
    except (OSError, ValueError):
        return now - datetime.timedelta(hours=2)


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
    own, other, elsewhere = sessions(table, tree, tree_of(table, "pr-watch-tools-runner")) if JSON else ([], [], 0)
    data["building"] = building(items, table, own, tree)
    tested = run("git", "-C", TEST, "rev-parse", "HEAD")[:7] if data["testing"] else ""
    data["waiting"] = built_waiting(items, data["building"], tested)
    data["inbox"] = [open(f).read().split("**")[1] for f in sorted(glob.glob(os.path.join(T, "inbox", "*.item")))]
    last = items[-1] if items else ""
    running = bool([p for p in procs(r"run-queue.sh (loop|push|ship|fix)", table=table)   # a hand restart (push or ship
                    if p[2] not in tree])                                                 # first, then start) runs too
    restarting = planned("pr-watch-queue")              # run-queue.sh restart: stops after its item, starts at once
    data["runner"] = {"running": running or restarting, "last": last[11:], "paused": paused(items), "restarting": restarting,
                      "stopped": None if running or restarting else stopped(items)}
    data["failing"] = failing(items)
    data["not_applied"] = not_applied(log)            # inbox files a runner could not apply (the board's notifications)
    data["tests_job"] = tests_job(log, table, jobs)
    tries = []
    try:
        tries = [int(t) for t in open(os.path.join(S, ".watchdog-tries")).read().split() if t.isdigit()]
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
    data["runner"]["stopping"] = running and os.path.exists(paths.STOP) and not restarting
    data["bugs"] = bug_runner(bug_lines, table, tree, own, items)
    data["queue"] = queue(data["building"]["item"] if data["building"] else None,
                          data["bugs"]["building"]["item"] if data["bugs"]["building"] else None)
    data["bugs"]["queue"] = {"next": data["queue"].pop("bugs"), "count": 0}
    data["bugs"]["queue"]["count"] = len(data["bugs"]["queue"]["next"])
    if JSON:
        data["sessions"] = {"runner": own, "other": other, "elsewhere": elsewhere}
        data["releases"] = releases([l for l in log if " released v" in l and stamp(l)][-10:])[::-1]   # the board scrolls them
        data["log"] = [f"{when(stamp(l))} {l[17:240]}" for l in log if stamp(l)][-30:][::-1]
        data["errors"], data["errors_counts"] = errors(log)   # the Errors card: what the runner's triage made of each
    data["tools"] = progresstools.tools(log, table)       # the tools' own queue (work.md), its item in flight, its runner
    data["stop"] = progressstop.stop()                    # the dev board's Stop: how, since when, what it waits for
    if data["stop"]:
        progressstop.quiet(data)                          # stopped by you: no runner's stop is an alarm
    data["settings"] = settings.read()                    # each runner's sessions: model, effort, workflows
    data["default_model"] = defaultmodel.words(os.path.join(T, "sessions"))   # and which model "default" is
    data["default_effort"] = defaultmodel.efforts(os.path.join(T, "sessions"), data["settings"])   # and which effort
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
    if progresstools.words(d["tools"]):
        lines.append(progresstools.words(d["tools"]))
    if d["inbox"]:
        lines.append("Inbox (joins the queue at the next build): " + "; ".join(d["inbox"]))
    p = d["pause"]
    if p:
        lines.append((f"Paused by you since {p['since']}: no Claude session starts until Resume" if p["by"] == "you" else
                      f"Paused since {p['since']}: no network, it goes on by itself when the health check is green")
                     + (f" (not answering: {', '.join(p['waiting_for'])})" if p["waiting_for"] else "") + ".")
    st = d.get("stop")
    if st:
        lines.append(progressstop.words(st))
    r = d["runner"]
    if not r["running"] and not st:
        lines.append(f"The runner is NOT running. Last line: {r['last']}")
        s = r["stopped"]
        if s:
            lines.append(f"Stopped on: {s['item'] or 'no item'} ({s['time']}): {s['why']}"
                         + (f". Its session's last words: {s['said']}" if s["said"] else ""))
    elif re.search(r"paused by the usage gate|stopping|queue is empty", r["last"]):
        lines.append(f"Runner: {r['last']}")
    lines += [f"Failed: {f['test']}: {f['error']}" for f in d["failing"]]
    lines += [f"Inbox{' (bugs)' if n['lane'] else ''} at {n['time'][11:]}: {n['text']}" for n in d["not_applied"]]
    asks = (d["queue"].get("groom") or {}).get("asks") or []
    if asks:
        lines.append("The weekly groom asks you about: " + "; ".join(f"{a['title']} ({a['list']}: {a['why']})" for a in asks) + ".")
    lines += [f"Watchdog: {l}" for l in d["watchdog"]["since"]]
    if not d["watchdog"]["running"] and not st:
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
