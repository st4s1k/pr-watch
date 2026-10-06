#!/usr/bin/python3
"""Claude usage on this Mac, from the session logs (~/.claude/projects/**/*.jsonl): every reply records its tokens.

    usage.py                  last 5 h, today, last 7 days, per day, and the biggest users this week
    usage.py --gate [POINTS]  exit 2 (a hook refuses the build) when gate.json's "on" is not false and the week is its
                            points (15 %) ahead of the
                            calendar, never once one more build reaches 100 - points % of the week used, or the
                            calendar reaches 100 - points % (85 % at 15); POINTS only without gate.json
    usage.py --since ISO      units since a moment (a build's cost: run before, then with --since)
    usage.py --calibrate W F WEEK_RESET WINDOW_RESET   what /usage says now: W % of the week, F % of the 5 h
                              window, and when each resets (ISO); later runs estimate both, and the daily pace

The percentages come live from Anthropic when they can be read (live() below, the numbers /usage shows);
otherwise they are estimated from units and one calibration. Units weigh each token by what it costs (list prices, relative): output 5, input 1, cache write 1.25 (5 min) or 2
(1 h), cache read 0.1; Sonnet 0.6 of Opus, Haiku 0.2. Plan limits follow cost, so units track them; the percentages
are only estimates from one calibration. Replies are counted once (message id + request id). A cache of per-file
totals (by size and mtime) keeps reruns fast.
"""
import glob
import json
import os
import re
import statistics
import sys
from collections import defaultdict
from datetime import datetime, timedelta, timezone

HERE = os.path.dirname(os.path.abspath(__file__))   # usage/: this file and its data (cache, calibration, readings)
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "runner"))
import paths  # noqa: E402   queue.log, gate.json and gate-override, in state/

ROOT = os.path.expanduser("~/.claude/projects")
CACHE = os.path.join(HERE, "usage-cache.json")
CALIBRATION = os.path.join(HERE, "usage-calibration.json")
MODEL = {"opus": 1.0, "fable": 1.0, "sonnet": 0.6, "haiku": 0.2}


def units(usage, model):
    cache = usage.get("cache_creation") or {}
    written_1h = cache.get("ephemeral_1h_input_tokens", 0)
    written_5m = usage.get("cache_creation_input_tokens", 0) - written_1h
    raw = (usage.get("input_tokens", 0) + 1.25 * written_5m + 2 * written_1h
           + 0.1 * usage.get("cache_read_input_tokens", 0) + 5 * usage.get("output_tokens", 0))
    factor = next((f for name, f in MODEL.items() if name in (model or "")), 1.0)
    return raw * factor


def replies(path):
    """[(iso time, units, output tokens)] for one log, each reply once."""
    seen, out = set(), []
    with open(path, errors="replace") as log:
        for line in log:
            if '"usage"' not in line:
                continue
            try:
                row = json.loads(line)
            except ValueError:
                continue
            message = row.get("message") or {}
            usage = message.get("usage")
            if not isinstance(usage, dict) or not row.get("timestamp"):
                continue
            key = (message.get("id"), row.get("requestId"))
            if key in seen:
                continue
            seen.add(key)
            out.append((row["timestamp"], units(usage, message.get("model")), usage.get("output_tokens", 0)))
    return out


def load_all(since):
    try:
        cache = json.load(open(CACHE))
    except (OSError, ValueError):
        cache = {}
    rows, fresh = [], {}
    for path in glob.glob(os.path.join(ROOT, "**", "*.jsonl"), recursive=True):
        stat = os.stat(path)
        if datetime.fromtimestamp(stat.st_mtime, timezone.utc) < since:
            continue
        stamp = f"{stat.st_size}:{int(stat.st_mtime)}"
        entry = cache.get(path)
        if not entry or entry["stamp"] != stamp:
            entry = {"stamp": stamp, "replies": replies(path)}
        fresh[path] = entry
        rows += [(parse(t), u, o, path) for t, u, o in entry["replies"]]
    with open(CACHE + ".tmp", "w") as out:
        json.dump(fresh, out)
    os.replace(CACHE + ".tmp", CACHE)
    return [row for row in rows if row[0] >= since]


def parse(text):                                     # None stays None: no 5 h window open has no reset time
    return datetime.fromisoformat(text.replace("Z", "+00:00")) if text else None


def who(path):
    rel = os.path.relpath(path, ROOT).split(os.sep)
    project = rel[0].replace("-Users-skim-", "~/").replace("-", "/")[:40]
    if "workflows" in rel:
        return f"{project} workflow {rel[rel.index('workflows') + 1][:12]}"
    return f"{project} {'subagent' if 'subagents' in rel else 'session'}"


LIVE = os.path.join(HERE, "usage-live.json")
ANCHOR = os.path.join(HERE, "usage-anchor.json")     # the last real reading, kept: estimates move on from it


def build_step(least=1.0):
    """What one queue build uses, in % of the week: the median of the last 10 in queue.log, at least 1 point. The
    logged cost counts every session on this Mac meanwhile, so it errs high, which only opens the gate sooner."""
    try:
        per_pct = json.load(open(CALIBRATION))["week_per_pct"]
        log = open(paths.QUEUE_LOG).read()
        costs = [float(m) * 1e6 / per_pct for m in re.findall(r"build session: .*? · ([\d.]+) M units", log)][-10:]
        return max(least, statistics.median(costs)) if costs else least
    except (OSError, ValueError, KeyError, ZeroDivisionError):
        return least


def live(now, max_age=300):
    """The real numbers /usage shows, from Anthropic with Claude Code's own login (macOS keychain, entry
    "Claude Code-credentials"): {"window": %, "window_reset": dt, "week": %, "week_reset": dt}, or None when it cannot
    be read (then the estimate below is used). Kept 5 min in usage-live.json (the numbers only, never the token).
    The address is the one Claude Code itself uses, not a published API: it may change with a Claude Code update."""
    try:
        kept = json.load(open(LIVE))
        if (now - parse(kept["at"])).total_seconds() < max_age:
            return dict(kept, window_reset=parse(kept["window_reset"]), week_reset=parse(kept["week_reset"]))
    except (OSError, ValueError, KeyError):
        pass
    try:
        import subprocess
        import urllib.request
        raw = subprocess.run(["security", "find-generic-password", "-s", "Claude Code-credentials", "-w"],
                             capture_output=True, text=True, timeout=10).stdout.strip()
        token = (json.loads(raw).get("claudeAiOauth") or {}).get("accessToken") if raw.startswith("{") else raw
        if not token:
            return None
        request = urllib.request.Request("https://api.anthropic.com/api/oauth/usage", headers={
            "Authorization": f"Bearer {token}", "anthropic-beta": "oauth-2025-04-20", "Content-Type": "application/json"})
        data = json.load(urllib.request.urlopen(request, timeout=15))
        five, seven = data["five_hour"], data["seven_day"]
        kept = {"at": now.isoformat(), "window": float(five["utilization"]), "window_reset": five["resets_at"],
                "week": float(seven["utilization"]), "week_reset": seven["resets_at"]}
        json.dump(kept, open(LIVE, "w"))
        json.dump(kept, open(ANCHOR, "w"))
        return dict(kept, window_reset=parse(kept["window_reset"]), week_reset=parse(kept["week_reset"]))
    except Exception:                                    # no network, logged out, the address changed: the estimate
        return None


def calendar_pct(week_reset, now):
    """How much of the week has passed, in %: where the week's use would be at an even pace."""
    return (now - (week_reset - timedelta(days=7))).total_seconds() / (7 * 86400) * 100


def pace(used, week_reset, now):
    """The week's use against the calendar: "calendar 74 %, 2 % ahead"."""
    calendar = calendar_pct(week_reset, now)
    gap = round(used - calendar)
    side = "on pace" if not gap else f"{abs(gap)} % {'ahead' if gap > 0 else 'behind'}"
    return f"calendar {calendar:.0f} %, {side}"


def from_anchor(rows, cal, now):
    """When the live numbers cannot be read: the last real reading plus what was used since, in % (units since the
    reading / units per %). {"window", "window_reset", "week", "week_reset", "since"}, or None when there is no
    reading in this week. The 5 h part only while the reading's window is still open."""
    try:
        a = json.load(open(ANCHOR))
        at, week_reset, window_reset = parse(a["at"]), parse(a["week_reset"]), parse(a["window_reset"])
    except (OSError, ValueError, KeyError):
        return None
    if now >= week_reset:
        return None                                      # a new week: the calibration's estimate takes over
    after = sum(r[1] for r in rows if r[0] >= at)
    window = a["window"] + after / cal["window_per_pct"] if window_reset and now < window_reset else None
    return {"week": a["week"] + after / cal["week_per_pct"], "week_reset": week_reset,
            "window": window, "window_reset": window_reset, "since": at}


def windows(rows, cal, now):
    """(week start, week reset, window start, window reset) now, from the reset times /usage gave: the week moves on
    in whole weeks; a 5 h window starts at the first reply after the previous one ended."""
    week_reset = parse(cal["week_reset"])
    while week_reset <= now:
        week_reset += timedelta(days=7)
    start, end = parse(cal["window_reset"]) - timedelta(hours=5), parse(cal["window_reset"])
    times = sorted(r[0] for r in rows)
    while end <= now:
        later = [t for t in times if t >= end]
        if not later:
            return week_reset - timedelta(days=7), week_reset, None, None
        start, end = later[0], later[0] + timedelta(hours=5)
    return week_reset - timedelta(days=7), week_reset, start, end


def main(argv):
    now = datetime.now(timezone.utc)
    if argv[:1] == ["--calibrate"]:                      # --calibrate WEEK% WINDOW% WEEK_RESET WINDOW_RESET (ISO)
        week_pct, window_pct, week_reset, window_reset = float(argv[1]), float(argv[2]), parse(argv[3]), parse(argv[4])
        rows = load_all(now - timedelta(days=8))
        week_units = sum(r[1] for r in rows if r[0] >= week_reset - timedelta(days=7))
        window_units = sum(r[1] for r in rows if r[0] >= window_reset - timedelta(hours=5))
        json.dump({"at": now.isoformat(), "week_reset": week_reset.isoformat(), "window_reset": window_reset.isoformat(),
                   "week_per_pct": week_units / week_pct, "window_per_pct": window_units / window_pct},
                  open(CALIBRATION, "w"))
        print(f"calibrated: 1 % of the week = {week_units / week_pct / 1e6:.2f} M units, "
              f"1 % of a 5 h window = {window_units / window_pct / 1e6:.2f} M units")
        return
    if argv[:1] == ["--gate"]:                          # a Claude Code hook before a build: exit 2 refuses it
        try:                                             # gate.json holds the numbers (the maintainer, 2026-10-04: 5 %
            rule = json.load(open(paths.GATE))   # ahead; from 95 % of the week no pause, use the rest)
        except (OSError, ValueError):
            rule = {}
        if rule.get("on") is False:                      # the devboard's Gate switch off: builds never pause
            return                                       # (the maintainer, 2026-10-06: "how about adding a toggle for the gate?")
        points = float(rule.get("points", argv[1] if len(argv) > 1 else 15))
        open_from = open_used = 100 - points             # the last (gate) % of the week: nothing left worth saving
        # (the maintainer, 2026-10-06: "off from 100% - gate, not 95% hardcoded")
        override = paths.state("gate-override")
        if os.path.exists(override) and open(override).read().strip() == now.astimezone().strftime("%Y-%m-%d"):
            return
        real = live(now)
        if real:
            week_start, used = real["week_reset"] - timedelta(days=7), real["week"]
        else:
            try:
                cal = json.load(open(CALIBRATION))
            except (OSError, ValueError):
                return                                   # no calibration: no gate (say so elsewhere)
            rows = load_all(now - timedelta(days=8))
            kept = from_anchor(rows, cal, now)
            if kept:
                week_start, used = kept["week_reset"] - timedelta(days=7), kept["week"]
            else:
                week_start, week_reset, _, _ = windows(rows, cal, now)
                used = sum(r[1] for r in rows if r[0] >= week_start) / cal["week_per_pct"]
        calendar = calendar_pct(week_start + timedelta(days=7), now)
        step = build_step()                              # a pause that saves less than one build before the last
        if calendar >= open_from or used + step >= open_used:   # few % (or the week's end) saves nothing: no pause
            return
        if used > calendar + points:
            back = week_start + timedelta(days=7) * (used - points) / 100
            opens = week_start + timedelta(days=7) * min(open_from, 100) / 100
            sys.stderr.write(f"Build paused: {used:.0f} % of the week is used, the calendar is at {calendar:.0f} % "
                             f"(more than {points:.0f} % ahead). On pace again about "
                             f"{back.astimezone():%a %H:%M}, no pause at all from {opens.astimezone():%a %H:%M} or from {open_used - step:.0f} % used. Small fixes can go on; the maintainer lifts it for today "
                             f"with: date +%Y-%m-%d > {override}\n")
            sys.exit(2)
        return
    if argv[:1] == ["--since"]:
        start = parse(argv[1])
        rows = load_all(start)
        print(f"{sum(r[1] for r in rows) / 1e6:.2f} M units since {argv[1]} ({len(rows)} replies)")
        return
    rows = load_all(now - timedelta(days=7))
    def total(since):
        return sum(r[1] for r in rows if r[0] >= since)
    local = now.astimezone()
    today = local.replace(hour=0, minute=0, second=0, microsecond=0).astimezone(timezone.utc)
    window, week = total(now - timedelta(hours=5)), total(now - timedelta(days=7))
    est = None
    real = live(now)
    if real:
        days_left = max((real["week_reset"] - now).total_seconds() / 86400, 0.01)
        in_win = (f"{real['window']:.0f} % of this 5 h window (resets {real['window_reset'].astimezone():%H:%M})"
                  if real["window_reset"] else "0 % of this 5 h window (none open)")
        est = (f"  {in_win} · "
               f"{real['week']:.0f} % of the week (resets {real['week_reset'].astimezone():%a %d %H:%M}), "
               f"{(100 - real['week']) / days_left:.0f} % a day left to spend; {pace(real['week'], real['week_reset'], now)} "
               f"(live, from Anthropic)")
        try:                                             # keep the estimate honest for when live() fails
            week_units = total(real["week_reset"] - timedelta(days=7))
            window_units = total(real["window_reset"] - timedelta(hours=5))
            if real["week"] >= 1 and real["window"] >= 1:
                json.dump({"at": now.isoformat(), "week_reset": real["week_reset"].isoformat(),
                           "window_reset": real["window_reset"].isoformat(), "week_per_pct": week_units / real["week"],
                           "window_per_pct": window_units / real["window"]}, open(CALIBRATION, "w"))
        except (OSError, ZeroDivisionError, TypeError):   # TypeError: no 5 h window open, nothing to calibrate
            pass
    try:
        if real:
            raise KeyError("live")
        cal = json.load(open(CALIBRATION))
        kept = from_anchor(rows, cal, now)
        if kept:
            days_left = max((kept["week_reset"] - now).total_seconds() / 86400, 0.01)
            in_win = (f"≈ {kept['window']:.0f} % of this 5 h window (resets {kept['window_reset'].astimezone():%H:%M})"
                      if kept["window"] is not None else "the 5 h window of the last reading has ended")
            est = (f"  {in_win} · ≈ {kept['week']:.0f} % of the week (resets {kept['week_reset'].astimezone():%a %d %H:%M}), "
                   f"{(100 - kept['week']) / days_left:.0f} % a day left to spend; {pace(kept['week'], kept['week_reset'], now)} "
                   f"(from the reading of "
                   f"{kept['since'].astimezone():%a %H:%M} on)")
            raise KeyError("anchored")
        week_start, week_reset, start, end = windows(rows, cal, now)
        week_pct = total(week_start) / cal["week_per_pct"]
        days_left = max((week_reset - now).total_seconds() / 86400, 0.01)
        in_window = (f"≈ {total(start) / cal['window_per_pct']:.0f} % of this 5 h window (resets {end.astimezone():%H:%M})"
                  if start else "no 5 h window open")
        est = (f"  {in_window} · ≈ {week_pct:.0f} % of the week (resets {week_reset.astimezone():%a %d %H:%M}), "
               f"{(100 - week_pct) / days_left:.0f} % a day left to spend; {pace(week_pct, week_reset, now)}")
    except (OSError, ValueError, KeyError):
        if est is None:
            est = "  (no calibration: usage.py --calibrate <week %> <5h %> <week reset ISO> <5h reset ISO>, from /usage)"
    print(f"last 5 h {window / 1e6:.1f} M · today {total(today) / 1e6:.1f} M · 7 days {week / 1e6:.1f} M units")
    print(est)
    days = defaultdict(float)
    for r in rows:
        days[r[0].astimezone().strftime("%a %d")] += r[1]
    print("per day: " + " · ".join(f"{d} {u / 1e6:.1f} M" for d, u in sorted(days.items(), key=lambda kv: kv[0][-2:])))
    users = defaultdict(float)
    for r in rows:
        users[who(r[3])] += r[1]
    print("biggest this week:")
    for name, u in sorted(users.items(), key=lambda kv: -kv[1])[:8]:
        print(f"  {u / 1e6:6.1f} M  {name}")


if __name__ == "__main__":                  # progress.py imports it for a session's own cost
    main(sys.argv[1:])
