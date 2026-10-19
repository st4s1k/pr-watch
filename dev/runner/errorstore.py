"""errorstore.py: what became of PR Watch's error records the runner's triage took (state/errors.json), and how far
each bug it queued got, read from the bug runner's lines in queue.log (the maintainer, 2026-10-06: "I wanna see errors
acked in devboard and the status of their processing, and I want to be able to purge ... those that have been
processed"). errorwatch.py writes it, under its lock; the dev board reads it (devboard/hooks/reader/errors.ts, the
same follow() and status() in TypeScript: a change here goes there too). An item dropped and queued again under a new
title is followed under that title (runner/requeued.py: the bug runner's inbox).

Each entry: the record as taken (id, severity, source, message, detail, link, failingSince, and the PR Watch version
it happened on: runner/cameback.py), when (taken), when it was given back (untaken: the triage did not finish), and
what the triage decided (outcome: {kind, text, title, at}, for "back" also the fix that did not hold: {fix, fixedIn,
commit}; null until then). A record that fails again is a new entry.
"""
import datetime
import json
import os
import re

import paths

STORE = paths.ERRORS
KINDS = ("bug", "already", "back", "network", "known", "other")   # the triage's; "gone": PR Watch closed it first
QUEUED = ("bug", "back")                                   # the kinds that queued an item, followed in queue.log
CHANGE = "WORK.md: queued "                                # the bug runner's queue change: "dropped <title start>; <title>; …"
KEEP = 200                                                 # entries kept, the newest


def load():
    try:
        found = json.load(open(STORE))
    except (OSError, ValueError):
        return []
    return [e for e in found if isinstance(e, dict)] if isinstance(found, list) else []


def save(entries):
    tmp = STORE + ".tmp"
    with open(tmp, "w") as f:
        json.dump(entries[-KEEP:], f, indent=1)
    os.replace(tmp, STORE)


def since(r):
    return r.get("failingSince") or r.get("firstSeen")


def remember(entries, records, now):
    """The records just taken: a new entry each, or the same failure taken again (given back before) made fresh."""
    at = now.isoformat(timespec="seconds")
    for r in records:
        e = next((e for e in entries if e["id"] == r["id"] and e.get("failingSince") == since(r)), None)
        if e is None:
            e = {"id": r["id"]}
            entries.append(e)
        e.update({k: r.get(k) for k in ("severity", "source", "message", "detail", "link", "version")},
                 failingSince=since(r), taken=at, untaken=None, outcome=None)


def newest(entries, i):
    return next((e for e in reversed(entries) if e["id"] == i), None)


def decide(entries, i, kind, text, now, **more):
    """The triage's word on record <i> (<more>: a "back"'s fix): False when no entry has that id."""
    e = newest(entries, i)
    if e is None:
        return False
    e["outcome"] = {"kind": kind, "text": text, "title": text if kind in QUEUED + ("already",) else None,
                    "at": now.isoformat(timespec="seconds"), **more}
    e["untaken"] = None
    return True


def pending(entries):
    """The ids taken and not settled: no outcome, not given back."""
    return [e["id"] for e in entries if not e.get("outcome") and not e.get("untaken")]


def give_back(entries, ids, now):
    for i in ids:
        e = newest(entries, i)
        if e and not e.get("outcome"):
            e["untaken"] = now.isoformat(timespec="seconds")


def gone(entries, still_open, now):
    """Given back, then closed in PR Watch (recovered, or acknowledged by hand) before a triage took it again: it never
    comes again, so it is settled here. True when one was."""
    found = [e for e in entries if e.get("untaken") and not e.get("outcome") and e["id"] not in still_open]
    for e in found:
        e["outcome"] = {"kind": "gone", "text": "closed in PR Watch before the triage", "title": None,
                        "at": now.isoformat(timespec="seconds")}
    return bool(found)


# ---------- how far a queued bug got ----------

def stamp(l):
    try:
        return datetime.datetime.strptime(l[:16], "%Y-%m-%d %H:%M")
    except ValueError:
        return None


def key(title):
    return (title or "").strip().rstrip(".").strip()


def matches(name, t):
    """A title start or the whole title."""
    return bool(name) and (name.startswith(t) or t.startswith(name))


def follow(entries, log, requeued=()):
    """({title: status}, {dropped title: the title it was queued again as}) for each item a triage queued (a bug, or
    one that came back), in one pass over queue.log: queued, building, shipping, pushed (in the next release), fixed in
    vX.Y.Z, parked or dropped; one dropped and queued again in the same change under a new title is followed under
    that title from then on (<requeued>: runner/requeued.py); only the bug runner's lines after the record was taken
    count."""
    want = {}
    for e in entries:
        o = e.get("outcome") or {}
        try:
            taken = datetime.datetime.fromisoformat(e.get("taken") or "").replace(second=0, microsecond=0)
        except ValueError:
            continue
        if o.get("kind") in QUEUED and o.get("title"):
            want[key(o["title"])] = min(taken, want.get(key(o["title"]), taken))
    state, moved = {t: "queued" for t in want}, {}
    if not want:
        return state, moved
    cur, shipping, unreleased = None, set(), set()

    def drop(text, at):
        """A queue change that dropped a followed title: the item queued with it in that change (its removal's file in
        the bug runner's inbox, its title among what the change queued) is followed from then on; with none, it is
        dropped."""
        parts = text[len(CHANGE):].split("; ")
        names = [key(p[8:]) for p in parts if p.startswith("dropped ")]
        queued = "; ".join(p for p in parts if not p.startswith("dropped "))
        for t in list(want):
            if at < want[t] or t in moved or state[t].startswith("fixed") or not any(matches(n, t) for n in names):
                continue
            again = next((n for r in requeued if matches(key(r["start"]), t) and "dropped " + r["start"] in text
                          for n in r["titles"] if n in queued), None)
            if again is not None and key(again) == t:      # queued again under the same title
                continue
            shipping.discard(t)
            unreleased.discard(t)
            if again is None:
                state[t] = "dropped"
                continue
            moved[t] = again
            state.setdefault(key(again), "queued")
            want[key(again)] = min(at, want.get(key(again), at))

    for l in log:
        at = stamp(l)
        if at is None:
            continue
        text, bugs = l[17:], l[17:].startswith("[bugs] ")
        released = re.match(r"\s+released (v\S+)", text[7:] if bugs else text)
        if not bugs:
            if released:                                   # a release of main holds what the bug runner pushed before
                for t in unreleased:
                    state[t] = "fixed in " + released.group(1)
                unreleased = set()
            continue
        text = text[7:]
        if text.startswith("start: "):
            cur = key(text[7:].split(" (while")[0])
            if cur in want and at >= want[cur] and state[cur] != "parked" and not state[cur].startswith("fixed"):
                state[cur] = "building"
        elif "  build session: READY " in text and cur in want and state[cur] == "building":
            state[cur] = "shipping"
            shipping.add(cur)
        elif re.match(r"(stopping|no progress on)", text) and cur in want and state[cur] == "building":
            state[cur] = "queued"                          # it is built again from the list
        elif released:
            for t in shipping | unreleased:
                state[t] = "fixed in " + released.group(1)
            shipping, unreleased = set(), set()
        elif re.match(r"\s+(nothing to release|release v\S+ failed)", text):
            for t in shipping:
                state[t] = "pushed"
            unreleased |= shipping
            shipping = set()
        elif text.startswith(CHANGE):
            drop(text, at)
        else:
            parked = re.match(r'\s+parked "(.+?)":', text)
            name = key(parked.group(1)) if parked else ""
            for t in want:
                if name and (name.startswith(t) or t.startswith(name)) and at >= want[t]:
                    state[t] = "parked"
                    shipping.discard(t)
    return state, moved


def status(e, followed):
    """(where it is, finished, the title its item is queued under now when it was dropped and queued again under a new
    one, else ""): what the board says after the outcome, and whether × may clear it."""
    o = e.get("outcome")
    if not o:
        return ("again in the next batch" if e.get("untaken") else "being looked at"), False, ""
    if o["kind"] not in QUEUED:
        return "done", True, ""
    state, moved = followed
    t, title, seen = key(o.get("title")), "", set()
    while t in moved and t not in seen:                    # dropped twice: the last title; a loop ends where it began
        seen.add(t)
        title = moved[t]
        t = key(title)
    s = state.get(t, "queued")
    return s, s.startswith("fixed") or s in ("parked", "dropped"), title


def listing(entries, log, requeued=()):
    """Every entry with its status, whether it is finished and the title it is queued under now (queuedAs, only when
    dropped and queued again), newest first: errorwatch.py --list and the board."""
    followed = follow(entries, log, requeued)
    rows = []
    for e in entries:
        s, done, now = status(e, followed)
        rows.append({**e, "status": s, "done": done, **({"queuedAs": now} if now else {})})
    return sorted(rows, key=lambda r: (r.get("taken") or "", r.get("failingSince") or ""), reverse=True)


def clear(entries, log, i=None, requeued=()):
    """The finished entries out of the store (record <i>'s only, with <i>); how many."""
    drop = {(r["id"], r.get("taken")) for r in listing(entries, log, requeued) if r["done"] and i in (None, r["id"])}
    entries[:] = [e for e in entries if (e["id"], e.get("taken")) not in drop]
    return len(drop)


def clear_shown(entries, ids):
    """Records <ids>' decided entries out of the store, on the board's word that they are finished; how many."""
    before = len(entries)
    entries[:] = [e for e in entries if not (e["id"] in ids and e.get("outcome"))]
    return before - len(entries)
