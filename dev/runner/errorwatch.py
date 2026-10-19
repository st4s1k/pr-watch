#!/usr/bin/python3
"""errorwatch.py: the installed PR Watch's new error records, for the runner's errors loop to triage (run-queue.sh
errors; the maintainer, 2026-10-06: "why isn't it auto handled by the main job ... orchestrator"), and what became of
each, for the dev board's Errors card (runner/errorstore.py, state/errors.json).

  errorwatch.py --take                  the records to triage now, as JSON, marked told and kept, each with the PR
                                        Watch version it happened on (runner/cameback.py); [] when none yet
  errorwatch.py --outcome ID KIND TEXT  the triage's word on one: KIND bug, already, network, known or other; for bug
                                        and already TEXT is the item's exact bold title
  errorwatch.py --back ID ITEM VERSION COMMIT FIX
                                        one that came back after its fix shipped: when it happened on VERSION (the
                                        fix's) or later, ITEM opens with the fix (FIX, its title; COMMIT, its commit),
                                        is queued (queue-add.py --force error-ID) and kind back is recorded; else it
                                        says "not back" and changes nothing
  errorwatch.py --settle ID…            after a triage that ended READY: those with an outcome acknowledged in PR Watch
                                        (as --ack), those without given back (as --untake); prints the batch in words
  errorwatch.py --ack ID…               acknowledged in PR Watch's own Errors; prints how many, 0 while it has no command
  errorwatch.py --untake [ID…]          given back: they come again in the next batch; no ID: every one taken and not
                                        settled (a loop stopped mid-batch)
  errorwatch.py --list                  every record kept, newest first, with where it is now, as JSON
  errorwatch.py --clear ID              that record's finished entries out of the store; prints how many
  errorwatch.py --clear-done            every finished entry out of the store; prints how many
  errorwatch.py --clear-shown ID…       the board's × and Clear done: those records' decided entries out of the store,
                                        as the board saw them finished (it also follows fixes landed from the cloud or
                                        by hand, devboard reader/landed.ts, which this store cannot see); prints how many

The runner depends on PR Watch, never the other way (the maintainer: "it's important that PR Watch doesn't depend on
devboard, devboard is for development only"): it uses PR Watch's public command, pr-watch-ctl.sh `errors --json` and
`errors-ack` (v1.89.0), the maintainer's choice ("so pr-watch-ctl.sh then? for the error ack", "yes"); PR Watch
knows nothing of the runner.
"""
import datetime
import fcntl
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cameback  # noqa: E402
import errorstore  # noqa: E402
import paths  # noqa: E402
import queuefile  # noqa: E402
import requeued  # noqa: E402

CTL = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/pr-watch-ctl.sh"
STATE = paths.state(".errors-told.json")
HEALTH = paths.HEALTH
EVERY = 600                                             # s: at most one batch per 10 min
SEVERE = ("warning", "error", "critical")
WORDS = {"bug": "bug queued", "already": "already queued", "back": "came back", "network": "network", "known": "known",
         "other": "other"}
QUEUE_ADD = os.path.join(paths.ROOT, "runner", "queue-add.py")


def ctl(*args):
    """PR Watch's public command: (exit code, output); (2, "") when it cannot run (not installed, too slow)."""
    try:
        r = subprocess.run([CTL, *args], capture_output=True, text=True, timeout=60)
        return r.returncode, r.stdout
    except (OSError, subprocess.TimeoutExpired):
        return 2, ""


def records():
    """PR Watch's error records; None when it cannot say."""
    code, out = ctl("errors", "--json")
    try:
        found = json.loads(out) if code == 0 else None
    except ValueError:
        return None
    return [r for r in found if isinstance(r, dict)] if isinstance(found, list) else None


def is_open(r):
    failing, recovered = r.get("failingSince") or r.get("firstSeen") or "", r.get("recoveredAt") or ""
    return r.get("severity") in SEVERE and not r.get("acknowledged") and (not recovered or recovered < failing)


def green(now):
    try:
        h = json.load(open(HEALTH))
        fresh = (now - datetime.datetime.fromisoformat(h["at"])).total_seconds() < 300
    except (OSError, ValueError, KeyError):
        return True                                     # no health loop: nothing to hold for
    return h.get("green", True) or not fresh


def load():
    try:
        return json.load(open(STATE))
    except (OSError, ValueError):
        return None


def save(state):
    tmp = STATE + ".tmp"
    with open(tmp, "w") as f:
        json.dump(state, f)
    os.replace(tmp, STATE)


def shown(r):
    return {k: (str(r.get(k))[:600] if r.get(k) is not None else None) for k in
            ("id", "severity", "source", "message", "detail", "fixHint", "link", "firstSeen", "failingSince", "count")}


def take(now):
    state = load()
    found = records()
    kept = errorstore.load()
    if found is not None and errorstore.gone(kept, {r.get("id") for r in found if is_open(r)}, now):
        errorstore.save(kept)                           # given back, then closed in PR Watch meanwhile: settled
    found = [r for r in found or [] if r.get("id")]
    if state is None:                                   # the first run: what is there is known, nothing is said
        save({"told": {r["id"]: r.get("failingSince") or r.get("firstSeen") for r in found}, "sent": None})
        return []
    if not green(now):
        return []
    new = [r for r in found if is_open(r) and state["told"].get(r["id"]) != (r.get("failingSince") or r.get("firstSeen"))]
    sent = state.get("sent")
    if not new or (sent and (now - datetime.datetime.fromisoformat(sent)).total_seconds() < EVERY):
        return []
    for r in new:
        state["told"][r["id"]] = r.get("failingSince") or r.get("firstSeen")
    state["sent"] = now.isoformat(timespec="seconds")
    save(state)
    found_updates = cameback.updates()
    taken = [dict(shown(r), version=cameback.version_of(r, found_updates)) for r in new]
    errorstore.remember(kept, taken, now)
    errorstore.save(kept)
    return taken


def ack(ids):
    """Acknowledged through PR Watch's own command: how many (a record that fails again later is no longer
    acknowledged there, and is taken again here)."""
    code, out = ctl("errors-ack", *ids)
    return int(out.strip()) if code == 0 and out.strip().isdigit() else 0


def untake(ids, now):
    kept = errorstore.load()
    ids = ids or errorstore.pending(kept)
    state = load()
    if state:
        for i in ids:
            state["told"].pop(i, None)
        state["sent"] = None
        save(state)
    errorstore.give_back(kept, ids, now)
    errorstore.save(kept)


def outcome(i, kind, text, now):
    if kind not in errorstore.KINDS or kind == "back":
        kinds = ", ".join(k for k in errorstore.KINDS if k != "back")
        sys.exit(f"errorwatch.py --outcome: the kind is one of {kinds}, not {kind!r} (one that came back: --back)")
    kept = errorstore.load()
    if not errorstore.decide(kept, i, kind, " ".join(text.split())[:300], now):
        sys.exit(f"errorwatch.py --outcome: no record {i} was taken")
    errorstore.save(kept)


def queue_add(name, item):
    """queue-add.py --force: (exit code, what it said)."""
    r = subprocess.run([sys.executable, QUEUE_ADD, "--force", name, item], capture_output=True, text=True)
    return r.returncode, (r.stdout + r.stderr).strip()


def back(i, item, fix, commit, fix_title, now):
    """Record <i> came back after the fix that shipped in <fix>: the item opens with that fix, is queued, and kind back
    is recorded with the item's title. Not on <fix> or later (or no version known): "not back", nothing changed."""
    kept = errorstore.load()
    e = errorstore.newest(kept, i)
    if e is None:
        sys.exit(f"errorwatch.py --back: no record {i} was taken")
    if not cameback.holds(e.get("version"), fix):
        on = f"on {e['version']}" if e.get("version") else "on a version nothing tells"
        sys.exit(f"not back: record {i} happened {on}, not on {fix} or later; record it already or known")
    with open(item) as f:
        text = cameback.opened(f.read(), cameback.opening(fix_title, fix, commit))
    with open(item, "w") as f:
        f.write(text)
    code, said = queue_add(f"error-{i}", item)
    if code:
        sys.exit(f"errorwatch.py --back: not queued: {said}")
    title = " ".join(queuefile.title(queuefile.block_of(text.strip())).split())[:300]   # as --outcome keeps it
    errorstore.decide(kept, i, "back", title, now, fix=" ".join(fix_title.split()), fixedIn=fix, commit=commit)
    errorstore.save(kept)
    print(said)


def settle(ids, now):
    """After READY: what has an outcome acknowledged in PR Watch, what has none given back; the batch in words."""
    kept = errorstore.load()
    decided = {i: (errorstore.newest(kept, i) or {}).get("outcome") for i in ids}
    done, left = [i for i in ids if decided[i]], [i for i in ids if not decided[i]]
    if done:
        ack(done)
    if left:
        untake(left, now)
    counts = {}
    for i in done:
        counts[decided[i]["kind"]] = counts.get(decided[i]["kind"], 0) + 1
    words = [f"{n} {WORDS.get(k, k)}" for k, n in counts.items()]
    if left:
        words.append(f"{len(left)} with no outcome: again in the next batch")
    return ", ".join(words) or "nothing to settle"


def log_lines():
    try:
        return open(paths.QUEUE_LOG).read().splitlines()
    except OSError:
        return []


def main(argv, now=None):
    now = now or datetime.datetime.now()
    cmd, args = (argv[:1] or [""])[0], argv[1:]
    with open(STATE + ".lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if cmd == "--take":
            print(json.dumps(take(now)))
        elif cmd == "--outcome" and len(args) >= 3:
            outcome(args[0], args[1], " ".join(args[2:]), now)
        elif cmd == "--back" and len(args) >= 5:
            back(args[0], args[1], args[2], args[3], " ".join(args[4:]), now)
        elif cmd == "--settle":
            print(settle(args, now))
        elif cmd == "--ack":
            print(ack(args) if args else 0)
        elif cmd == "--untake":
            untake(args, now)
        elif cmd == "--list":
            print(json.dumps(errorstore.listing(errorstore.load(), log_lines(), requeued.requeues())))
        elif cmd == "--clear-shown":
            kept = errorstore.load()
            n = errorstore.clear_shown(kept, args)
            errorstore.save(kept)
            print(n)
        elif cmd == "--clear-done" or (cmd == "--clear" and args):
            kept = errorstore.load()
            n = errorstore.clear(kept, log_lines(), args[0] if cmd == "--clear" else None, requeued.requeues())
            errorstore.save(kept)
            print(n)
        else:
            sys.exit(__doc__.strip().splitlines()[0])


if __name__ == "__main__":
    main(sys.argv[1:])
