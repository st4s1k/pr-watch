"""testsjob.py: the tests job (run-queue.sh tests, tmux pr-watch-tests: the full suite on each new release tag, beside
the builds) as progress.py shows it, from its state file tests-job.json and its lines in queue.log. Pure functions;
progress.py reads the files and the processes and passes them in. No tokens.

Its lines in queue.log: "tests vX: the full suite, beside the builds", the suite's own "  suite <sha7>: ..." (passed
with "· N min", or "(N min): failed <classes>- rerunning N alone", the failed tests as "    FAIL <test>: <error>",
"  rerun passed: flakes under load" with "  flaky <test>: ..." or "  rerun failed too"), then "tests vX: passed", or
per failing test "  tests vX: <test>: place N of M: ..." (queued as an S · bug item) or "  tests vX: <test> already
queued". The builds' own lines interleave with them; parse() names the job's, so the items' history reads apart."""
import datetime
import re

START = re.compile(r"^tests (v\S+): the full suite")
PASSED = re.compile(r"^tests (v\S+): passed")
BUG = re.compile(r"^  tests (v\S+): (.*)")
SUITE = re.compile(r"^  (suite|quick checks) (\w{7})")
FAIL = re.compile(r"^    (FAIL|ERROR) ([\w.]+): (.*)")
FULL = re.compile(r"  suite \w{7}(?:: ALL CHECKS PASSED.*· (\d+) min$| \((\d+) min\): failed)")


def stamp(l):
    return datetime.datetime.strptime(l[:16], "%Y-%m-%d %H:%M") if re.match(r"\d{4}-\d\d-\d\d \d\d:\d\d", l) else None


def parse(log):
    """(runs, job): each run of the job in the log, oldest first, and the indexes of the log's lines that are the
    job's. A run: {tag, start, end, state (running, passed, failed), minutes, tests, suite (its line seen), rerun
    (passed, failed or None), flaky [tests], errors {test: first error line}, queued [tests], already [tests]}."""
    runs, job, run = [], set(), None
    for i, l in enumerate(log):
        text = l[17:] if stamp(l) else l
        m = START.match(text)
        if m:
            run = {"tag": m.group(1), "start": stamp(l), "end": None, "state": "running", "minutes": None, "tests": None,
                   "suite": False, "rerun": None, "flaky": [], "errors": {}, "queued": [], "already": [], "open": True}
            runs.append(run)
            job.add(i)
            continue
        m = PASSED.match(text)
        if m:
            job.add(i)
            if run and run["tag"] == m.group(1):
                run.update(state="passed", end=stamp(l), open=False)
            continue
        m = BUG.match(text)
        if m:
            job.add(i)
            if run and run["tag"] == m.group(1):
                run.update(state="failed", end=stamp(l), open=False)
                what = m.group(2)
                if what.endswith(" already queued"):
                    run["already"].append(what[:-len(" already queued")])
                elif re.match(r"[\w.]+: ", what) and not what.startswith("more failures"):
                    run["queued"].append(what.split(": ", 1)[0])
            continue
        if not run or not run["open"]:               # its suite's lines come before its last words
            continue
        m = SUITE.match(text)
        if m and not run["suite"] and run["state"] == "running":
            job.add(i)
            run["suite"] = True
            took = re.search(r"· (\d+) min$|\((\d+) min\)", text)
            ran = re.search(r"Ran (\d+) tests", text)
            run["minutes"] = int(took.group(1) or took.group(2)) if took else None
            run["tests"] = int(ran.group(1)) if ran else None
            if "ALL CHECKS PASSED" not in text and "rerunning" not in text:
                run.update(state="failed", end=stamp(l))      # failed with no test named (a part that hung)
            continue
        if not run["suite"]:
            continue
        m = FAIL.match(text)
        if m:
            job.add(i)
            run["errors"][m.group(2)] = m.group(3)[:200]   # the rerun's words win over the full run's
        elif text.startswith("  rerun passed"):
            job.add(i)
            run["rerun"] = "passed"
        elif text.startswith("  rerun failed too"):
            job.add(i)
            run.update(rerun="failed", state="failed", end=stamp(l))
        elif run["rerun"] == "passed" and re.match(r"  flaky \S+: ", text):
            job.add(i)
            run["flaky"].append(text.split()[1].rstrip(":"))
    return runs, job


def suite_minutes(log):
    """The last full suite's minutes (passed, or failed before its rerun), from any run, the items' old ones too."""
    for l in reversed(log):
        m = FULL.search(l)
        if m:
            return int(m.group(1) or m.group(2))
    return None


def tests_run(log):
    """How many tests the last full suite ran."""
    found = re.findall(r"  suite \w{7}: ALL CHECKS PASSED \(Ran (\d+) tests", "\n".join(log))
    return int(found[-1]) if found else None


def when(at, now):                                    # pr-watch's rule: 14:41, yesterday 14:41, Sat 14:41, 26 Sept 14:41
    days = (now.date() - at.date()).days
    if days == 0:
        return f"{at:%H:%M}"
    if days == 1:
        return f"yesterday {at:%H:%M}"
    if days < 7:
        return f"{at:%a %H:%M}"
    return f"{at.day} {at:%b}".replace("Sep", "Sept") + f" {at:%H:%M}"


def iso(text):
    try:
        return datetime.datetime.fromisoformat(text) if text else None
    except ValueError:
        return None


def newer(a, b):
    """Whether release tag a comes after b."""
    key = lambda t: tuple(int(x) for x in re.findall(r"\d+", t or "")[:3])
    return bool(a and b) and key(a) > key(b)


def block(state, log, now, alive, live=None, latest=""):
    """What the board and /progress say of the tests job. <state>: tests-job.json (None when it is not there yet);
    <alive>: its process runs; <live>: the suite running now ({failed: tests failed so far, rerunning: how many run
    alone now}); <latest>: the newest release tag.
    {state: running, passed, failed, idle or off; tag; minutes (so far, or what the run took); expected (the last full
    suite's minutes); fraction; ends; since; at (when it ended); result (the shown run's: passed, failed or None);
    failed [{test, error, queued, already}]; queued; flaky; tests; rerunning; failing_now; stopped (it ended in the
    middle of a run); next (a newer tag that waits)}."""
    runs, _ = parse(log)
    expected = suite_minutes(log)
    state = state or {}
    tag = state.get("tag") or (runs[-1]["tag"] if runs else "")
    run = next((r for r in reversed(runs) if r["tag"] == tag), None) if tag else None
    said = state.get("state")
    if not said and run:                              # no state file: the log alone
        said = run["state"] if run["state"] != "running" or alive else "running"
    out = {"state": said or "idle", "tag": tag, "minutes": None, "expected": expected, "fraction": None, "ends": "",
           "since": "", "at": "", "result": None, "failed": [], "queued": 0, "flaky": len(run["flaky"]) if run else 0,
           "tests": (run or {}).get("tests") or tests_run(log), "rerunning": None, "failing_now": 0, "stopped": False,
           "next": ""}
    since = iso(state.get("since")) or (run or {}).get("start")
    if out["state"] == "running":
        if since:
            out["minutes"] = max(0, int((now - since).total_seconds() // 60))
            out["since"] = f"{since:%H:%M}"
            if expected:
                out["fraction"] = min(0.95, (now - since).total_seconds() / (expected * 60))
                out["ends"] = f"{max(now, since + datetime.timedelta(minutes=expected)):%H:%M}"
        live = live or {}
        out["rerunning"] = live.get("rerunning")
        out["failing_now"] = live.get("failed") or 0
        if not alive:
            out.update(state="off", stopped=True)
    else:
        last = state.get("lastDone") or {}
        result = said if said in ("passed", "failed") else last.get("state") or (run or {}).get("state")
        out["result"] = result if result in ("passed", "failed") else None
        ended = iso(state.get("at") if said in ("passed", "failed") else last.get("at")) or (run or {}).get("end")
        out["at"] = when(ended, now) if ended and out["result"] else ""
        out["minutes"] = state.get("minutes") if state.get("minutes") is not None else (run or {}).get("minutes")
        if out["result"] == "failed":
            queued = set(state.get("queued") or (run or {}).get("queued") or [])
            already = set((run or {}).get("already") or [])
            names = list(dict.fromkeys((state.get("failed") or []) + list((run or {}).get("queued") or []) + list(already)))
            errors = (run or {}).get("errors") or {}
            out["failed"] = [{"test": t, "error": errors.get(t, ""), "queued": t in queued, "already": t in already and t not in queued}
                             for t in names]
            out["queued"] = sum(1 for f in out["failed"] if f["queued"])
        if out["result"] is None:
            out["tag"] = ""                           # idle and nothing done yet: no tag to show
        if not alive:
            out["state"] = "off"
    if latest and newer(latest, tag or ""):
        out["next"] = latest
    return out


def short(test):
    return test.split(".")[-1]


def result(b):
    """The shown run's result in a few words: "v1.77.0 passed (38 min, 14:05)", or failed with its tests."""
    parts = [p for p in (f"{b['minutes']} min" if b["minutes"] is not None else "", b["at"]) if p]
    took = f" ({', '.join(parts)})" if parts else ""
    if b["result"] == "passed":
        return f"{b['tag']} passed{took}" + (f", {b['flaky']} flaky (named in flaky.log)" if b["flaky"] else "")
    if b["result"] == "failed":
        names = ", ".join(short(f["test"]) for f in b["failed"][:4]) + (f" and {len(b['failed']) - 4} more" if len(b["failed"]) > 4 else "")
        already = sum(1 for f in b["failed"] if f["already"])
        queued = [f"{b['queued']} queued as bug item{'s' if b['queued'] != 1 else ''}" if b["queued"] else "",
                  f"{already} already queued" if already else ""]
        return f"{b['tag']} failed{took}" + (f": {names}" if names else ", see the suite log") \
            + "".join(f"; {q}" for q in queued if q)
    return ""


def words(b):
    """The tests job in one plain line, for /progress."""
    if not b:
        return ""
    last = result(b)
    if b["state"] == "running":
        line = f"Tests job: {b['tag']}, the full suite" \
            + (f", {b['minutes']}" + (f" of ~{b['expected']}" if b["expected"] else "") + " min" if b["minutes"] is not None else "") \
            + (f", ends about {b['ends']}" if b["ends"] else "")
        if b["rerunning"]:
            line += f"; rerunning {b['rerunning']} failed tests alone"
        elif b["failing_now"]:
            line += f"; {b['failing_now']} failed so far (rerun alone at the end)"
    elif b["state"] in ("passed", "failed"):
        line = "Tests job: " + last
    elif b["state"] == "idle":
        line = "Tests job: waits for the next release" + (f"; last {last}" if last else "")
    else:
        line = "Tests job: not running, so new releases go untested (run-queue.sh start starts it)" \
            + (f"; it stopped during {b['tag']}" if b["stopped"] else "") + (f"; last {last}" if last else "")
    return line + "." + (f" {b['next']} is next." if b["next"] else "")
