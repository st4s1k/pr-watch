"""progressflight.py: the item in flight, from the items' lines in queue.log: its check, push and release (shipping),
its four stages with their numbers and words (flight), what builds, pushes and releases usually take, and the item
built and not shipped yet."""
import datetime
import os
import re
import statistics

from progressbase import REPO, W, now, run, stamp, title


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
