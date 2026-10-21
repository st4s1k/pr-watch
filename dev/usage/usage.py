#!/usr/bin/python3
"""Claude usage on this Mac, from the session logs (~/.claude/projects/**/*.jsonl): every reply records its tokens.

    usage.py                  last 5 h, today, last 7 days, per day, and the biggest users this week
    usage.py --gate [POINTS] [--cost C] [--running R]
                              exit 2 (a build waits) by gate.json's "mode" (budget.py mode_of; R is what the builds
                              running in the other runners still spend, C this build's expected cost, both in % of
                              the week). whole: never. workdays and share: while the week plus R and C is over 100 %
                              less the share kept for the maintainer's own work ("keep_day" a work day left, or
                              "keep"), whatever else is set. calendar: while the week is over the pace line plus its
                              points (0 by default; R and C counted only with the resume line off, "resume": false;
                              the maintainer, 2026-10-14: "disable that fit check when resume is on"); once the week
                              went over that line, until it is under the resume line, gate.json's gap (5 by default)
                              lower, worked out again from the week's course at each ask (waited() below;
                              state/gate-held.json only tells the dev board); never in the last 12 h before the
                              weekly reset; POINTS only without gate.json. budget and rate (budget.py: the builds'
                              own line, an even budget or a rate a day from their use at the day's start) the builds
                              alone: while their own use plus R and C is over their line, or the week plus them
                              would pass 100 %. auto (workday.py: the maintainer's learned work day) as rate, its
                              rate what is left after the work day × the work days left, evenly to the reset, and the
                              week plus them held under 100 % less that; no override, no last-12-h exemption
    usage.py --since ISO      all use on this Mac since a moment, every session (not one build's cost)
    usage.py --session SID..  units of those sessions alone: <sid>.jsonl and <sid>/**/*.jsonl (queue.log's cost)
    usage.py --series         the week every 15 minutes, for the dev board's chart in Ghostty (JSON, series() below),
                              the builds' own use beside it (builds.py: the runners' sessions)
    usage.py --calibrate W F WEEK_RESET WINDOW_RESET   what /usage says now: W % of the week, F % of the 5 h
                              window, and when each resets (ISO); later runs estimate both, and the daily pace

The percentages come live from Anthropic when they can be read (live() below, the numbers /usage shows);
otherwise they are estimated from units and one calibration. The live week's % is whole: the gate and --series add its
tenths from the replies since it last went up (tenths.py); the plain run shows it whole, its pace with them, and says
them after it. Units weigh each token by what it costs (list prices, relative): output 5, input 1, cache write 1.25
(5 min) or 2 (1 h), cache read 0.1; Sonnet 0.6 of Opus, Haiku 0.2. Plan limits follow cost, so units track them; the
percentages are only estimates from one calibration. Replies are counted once (message id + request id). A cache of
per-file totals (by size and mtime) keeps reruns fast.
"""
import glob
import json
import os
import re
import sys
from collections import defaultdict
from datetime import datetime, timedelta, timezone

HERE = os.path.dirname(os.path.abspath(__file__))   # usage/: this file and its data (cache, calibration, readings)
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "runner"))
import paths  # noqa: E402   gate.json, gate-override and usage-refill.json, in state/
import tenths  # noqa: E402   the live week's tenths, from the replies since its whole % went up
import builds  # noqa: E402   which replies are the runners' own (one rule with the dev board's reader/shares.ts)
import budget as budgets  # noqa: E402   the gate's budget mode: the builds' own line
import workday  # noqa: E402   the maintainer's average work day, learned once a day (auto-daily)
import curve  # noqa: E402   the builds' curve and the pause curve
import pieces  # noqa: E402   auto-daily's line in pieces, one per recalculation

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
    tmp = f"{CACHE}.{os.getpid()}.tmp"                 # its own: the gate and the board's run may write at once
    with open(tmp, "w") as out:
        json.dump(fresh, out)
    os.replace(tmp, CACHE)
    return [row for row in rows if row[0] >= since]


def session_rows(sids):
    """The replies of these sessions only: each one's log and its agents' logs, in any project folder."""
    rows = []
    for sid in sids:
        if not re.fullmatch(r"[0-9A-Za-z-]+", sid):
            continue
        found = glob.glob(os.path.join(ROOT, "*", sid + ".jsonl"))
        found += glob.glob(os.path.join(ROOT, "*", sid, "**", "*.jsonl"), recursive=True)
        for path in found:
            rows += [(parse(t), u, o, path) for t, u, o in replies(path)]
    return rows


def parse(text):                                     # None stays None: no 5 h window open has no reset time
    return datetime.fromisoformat(text.replace("Z", "+00:00")) if text else None


def who(path):
    rel = os.path.relpath(path, ROOT).split(os.sep)
    project = rel[0].replace(re.sub(r"[^A-Za-z0-9]", "-", os.path.expanduser("~")) + "-", "~/").replace("-", "/")[:40]
    if "workflows" in rel:
        return f"{project} workflow {rel[rel.index('workflows') + 1][:12]}"
    return f"{project} {'subagent' if 'subagents' in rel else 'session'}"


LIVE = os.path.join(HERE, "usage-live.json")
ANCHOR = os.path.join(HERE, "usage-anchor.json")     # the last real reading, kept: estimates move on from it


REFILL = paths.state("usage-refill.json")            # a refill's moment: the pace line starts again from it
FREE_HOURS = 12                                      # no pause in the week's last 12 h: what is left is used
GAP = 5.0                                            # the resume line under the pause line, by default
SERIES_STEP = timedelta(minutes=15)                  # --series: a point every 15 minutes, a spike within an hour shows


def fetch():
    """The numbers /usage shows, from Anthropic with Claude Code's own login (macOS keychain, entry
    "Claude Code-credentials"): {"window": %, "window_reset": ISO, "week": %, "week_reset": ISO}, or None.
    The address is the one Claude Code itself uses, not a published API: it may change with a Claude Code update."""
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
    return {"window": float(five["utilization"]), "window_reset": five["resets_at"],
            "week": float(seven["utilization"]), "week_reset": seven["resets_at"]}


def same_reset(a, b):
    return abs((a - b).total_seconds()) < 3600       # the same weekly reset, give or take its seconds


def last_reading():
    """The last real reading (usage-anchor.json), or None."""
    try:
        return json.load(open(ANCHOR))
    except (OSError, ValueError):
        return None


def note_refill(reading, last, now):
    """A refill (the plan's Full reset): the week's % fell to under half of the `last` real reading's (more than a
    point), with the same reset time; a small dip is not one. Its moment goes to state/usage-refill.json, and the
    pace line starts again from it (the maintainer, 2026-10-07)."""
    try:
        week, was = reading["week"], last["week"]
        if same_reset(parse(reading["week_reset"]), parse(last["week_reset"])) and week < min(was / 2, was - 1):
            json.dump({"at": now.isoformat(), "week_reset": reading["week_reset"]}, open(REFILL, "w"))
    except (OSError, ValueError, KeyError, TypeError):  # no reading before: nothing to compare
        pass


def live(now, max_age=300):
    """The real numbers /usage shows (fetch() above): {"window": %, "window_reset": dt, "week": %, "week_reset": dt,
    "rose": when the week's whole % last went up (tenths.py)}, or None when they cannot be read (then the estimate
    below is used). Kept 5 min in usage-live.json (the numbers only, never the token)."""
    try:
        kept = json.load(open(LIVE))
        if (now - parse(kept["at"])).total_seconds() < max_age:
            return dict(kept, window_reset=parse(kept["window_reset"]), week_reset=parse(kept["week_reset"]))
    except (OSError, ValueError, KeyError):
        pass
    try:
        reading = fetch()
        if not reading:
            return None
        kept, last = dict(reading, at=now.isoformat()), last_reading()
        note_refill(kept, last, now)                     # before the anchor moves on: both compare with it
        kept["rose"] = rise(last, kept, now)
        json.dump(kept, open(LIVE, "w"))
        json.dump(kept, open(ANCHOR, "w"))
        return dict(kept, window_reset=parse(kept["window_reset"]), week_reset=parse(kept["week_reset"]))
    except Exception:                                    # no network, logged out, the address changed: the estimate
        return None


def rise(last, reading, now):
    """When the week's whole % last went up (tenths.risen), from the `last` real reading to this one, read `now`; None
    with no reading before, one it cannot read, or one of another week (its rises start afresh)."""
    try:
        if not same_reset(parse(last["week_reset"]), parse(reading["week_reset"])):
            return None
        return tenths.risen(last["week"], reading["week"], parse(last["at"]), now, last.get("rose"))
    except (KeyError, TypeError, ValueError, AttributeError):
        return None


def with_tenths(reading, rows, until, per_pct):
    """A real reading's week with its tenths (tenths.finer): what this Mac used from when its whole % went up to
    `until` (now, or the reading's own time); its whole % when that rise is not known."""
    try:
        since = parse(reading["rose"]["at"])
    except (KeyError, TypeError, ValueError, AttributeError):
        return reading["week"]
    return tenths.finer(reading["week"], reading["rose"], sum(r[1] for r in rows if since <= r[0] < until), per_pct)


def said_tenths(used, week):
    """The week with its tenths in words, after the pace: ", 37.4 % with this Mac's use since it reached 37 %"
    (the dev board reads it); nothing when it has none."""
    return f", {used:g} % with this Mac's use since it reached {week:.0f} %" if used != week else ""


def line_start(week_reset, now):
    """Where the pace line starts: a refill in this week (state/usage-refill.json, read each time), else the week's
    start."""
    try:
        r = json.load(open(REFILL))
        at = parse(r["at"])
        if same_reset(parse(r["week_reset"]), week_reset) and at <= now < week_reset:
            return at
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return week_reset - timedelta(days=7)


def gate_points():
    """gate.json's points, the slack above the pace line (0 when there is none); and the gate itself ({} when none)."""
    try:
        rule = json.load(open(paths.GATE))
    except (OSError, ValueError):
        rule = {}
    rule = rule if isinstance(rule, dict) else {}
    try:
        return float(rule.get("points", 0)), rule
    except (TypeError, ValueError):
        return 0.0, rule


def resume_points(points, rule):
    """Where builds go on after a wait, in points above the pace line: gate.json's gap under the pause points (5 by
    default; the maintainer, 2026-10-14: "the unpause line which will be below the pause line and configurable", then
    "5"), never under the line itself; with its switch off (gate.json "resume": false; "I'd rather make it a toggle
    instead of setting it to 0") the pause line itself, the gap kept."""
    if rule.get("resume") is False:
        return points
    try:
        gap = max(0.0, float(rule.get("gap", GAP)))
    except (TypeError, ValueError):
        gap = GAP
    return max(0.0, points - gap)


def course(rows, used, begin, now):
    """The week's course: [(moment, % of the week used)], SERIES_STEP apart from `begin` (where the pace line starts),
    the last one `now` at `used` (the week as the gate reads it, live: the whole % with its tenths): the replies' units
    since `begin` added up, scaled so they end at it. series() draws it; waited() walks the gate along it."""
    rows = sorted((r[0], r[1]) for r in rows if begin <= r[0] <= now)
    total = sum(u for _, u in rows)
    scale = used / total if total else 0              # the replies' units in % of the week as the gate reads it
    points, spent, i, at = [], 0.0, 0, begin
    while at < now:
        while i < len(rows) and rows[i][0] <= at:
            spent, i = spent + rows[i][1], i + 1
        points.append((at, spent * scale))
        at += SERIES_STEP
    return points + [(now, used)]


def waited(rows, used, week_reset, now, points, rule):
    """Whether builds wait now, worked out again at every look from the week's own course (course() above), nothing
    remembered between looks (the maintainer, 2026-10-14: "don't rely on crossing over event, it can be already crossed
    over"; a long build crossed the pause line with nobody looking, the next ask found the line caught up and builds
    went on: "I thought it was supposed to unpause in 8 hours"). Walking the course forward, a wait starts where the
    week is over the pause line (the calendar there plus the points, from 0: curve.py) and ends where it is at or under
    the resume line (resume_points); none in the week's last 12 h; with the resume line off, over the pause line now is all it takes.
    gate.json as it is now counts for the whole week: a pause moved below the use waits until the resume line reaches
    it. `rows`: the last 7 days' replies, None when they cannot be read (then only now counts). When the wait now
    began, None when builds go on."""
    start = line_start(week_reset, now)
    span, opens = week_reset - start, week_reset - timedelta(hours=FREE_HOURS)
    drop, since = points - resume_points(points, rule), None
    for at, y in course(rows or [], used, start, now):
        calendar = (at - start) / span * 100             # as gate() reads it
        if at >= opens:
            since = None
        elif since is None and y > budgets.pause_at(calendar, points, 0.0, rule):
            since = at
        elif since is not None and y <= budgets.pause_at(calendar, points, drop, rule):
            since = None
    return since


def hold(week_reset, since):
    """What the dev board reads (state/gate-held.json, its gate_held): while builds wait, when the wait began and its
    week; removed when they go on. Nothing reads it to decide: waited() works it out at every look."""
    if since:
        tmp = f"{paths.GATE_HELD}.{os.getpid()}.tmp"     # its own: the gate and the board's run may write at once
        with open(tmp, "w") as out:
            json.dump({"since": since.isoformat(), "week_reset": week_reset.isoformat()}, out)
        os.replace(tmp, paths.GATE_HELD)
    else:
        try:
            os.remove(paths.GATE_HELD)
        except FileNotFoundError:
            pass


def watch(rows, used, week_reset, now, points, rule):
    """The gate's look at the week, before each build (--gate) and each minute the dev board reads it (the plain run):
    whether builds wait (waited() above), told to the board (hold()); the line a build must fit under now, in points
    above the pace line: the resume line while builds wait, else the pause line; and how far the line is dropped for it
    (the points less that)."""
    since = waited(rows, used, week_reset, now, points, rule)
    hold(week_reset, since)
    return (points, points - resume_points(points, rule)) if since else (points, 0.0)


def builds_now(rows, used, week_reset, now):
    """The builds' own use since the pace line starts, in % of the week (builds.py), and their course (course())."""
    begin = line_start(week_reset, now)
    mine, _ = builds.parts(rows or [], ROOT, builds.runner_ids(paths.SESSIONS, begin))
    own = builds.share(mine, rows or [], used, begin, now)
    return own, course(mine, own, begin, now)


def week_per_pct():
    """The calibration's units in 1 % of the week; None when there is none."""
    try:
        return json.load(open(CALIBRATION))["week_per_pct"]
    except (OSError, ValueError, KeyError, TypeError):
        return None


def work_day(now):
    """The maintainer's average work day in % of the week (workday.py), worked out once a day from the last 28 days'
    logs; budget.py's "keep_day" before it can be (no calibration, no logs). Read only in auto-daily."""
    def compute():
        per_pct = week_per_pct()
        if not per_pct:
            return None
        ids = builds.runner_ids(paths.SESSIONS, now - timedelta(days=workday.DAYS))
        return workday.average(load_all(now - timedelta(days=workday.DAYS + 1)), ROOT, ids, per_pct, now)
    day = workday.learned(now, compute)
    return budgets.DEFAULTS["keep_day"] if day is None else day


AUTOS = ("auto", "auto-daily")


def builds_opens(mode, week_reset):
    """Where the builds' wait stops: the week's last 12 h, but never in auto or auto-daily (they keep to the reset)."""
    return week_reset if mode in AUTOS else week_reset - timedelta(hours=FREE_HOURS)


def top_of(mode, rule, now, reset, day):
    """Where the week may go for the builds, %: 100, auto-daily less the share kept for the maintainer."""
    return 100 - budgets.kept(rule, now, reset, day) if mode == "auto-daily" else 100


def watch_builds(rows, used, week_reset, now, mode, rule):
    """The gate's look in budget, rate, auto and auto-daily mode (budget.py): whether the builds wait, from their own
    course (budget.waited), told to the board (hold()); the builds' own use now, their line now (budget.Line, or the
    curve) and, in auto-daily, the work day it keeps (None in the others). Auto-daily's pieces are kept (pieces.py)."""
    own, walk = builds_now(rows, used, week_reset, now)
    start = line_start(week_reset, now)
    daily = mode == "auto-daily"
    week_walk, day = (course(rows or [], used, start, now), work_day(now)) if daily else (None, None)
    if daily:
        saved = pieces.load(paths.GATE_PIECES, week_reset, start)
        if rows is None and saved:                       # a read that failed (two runs at once): no new piece from nothing
            made = saved
        else:
            made = pieces.update(saved, walk, week_walk, now, week_reset, day)
            if rows is not None:
                pieces.save(paths.GATE_PIECES, week_reset, start, made, saved)
        line_for = pieces.line_for(made, week_reset)
    else:
        line_for = budgets.line_maker(mode, rule, walk, start, week_reset, week_walk, day)
    hold(week_reset, budgets.waited(walk, line_for, builds_opens(mode, week_reset)))
    return own, line_for(now), day


def looked(rows, used, week_reset, now, points, rule):
    """The gate's look by gate.json's mode and the pace words with it (pace()): the calendar's watch() sets the board's
    held word; budget, rate, auto and auto-daily look at the builds' own line; whole, workdays and share hold nothing
    here."""
    mode = budgets.mode_of(rule)
    if mode == "calendar":
        points, drop = watch(rows, used, week_reset, now, points, rule)
        return pace(used, week_reset, now, points, drop=drop, rule=rule)
    if mode in ("budget", "rate") + AUTOS:
        own, line, day = watch_builds(rows, used, week_reset, now, mode, rule)
        return pace(used, week_reset, now, points, (mode, own, line, rule, day))
    hold(None, None)
    return pace(used, week_reset, now, 0)


def needs_words(cost, running):
    """What a wait's words say of the builds' costs: " The builds running still need about 0.5 % and this one about
    1.0 %."; nothing when neither was given."""
    return (f" The builds running still need about {running:.1f} % and this one about {cost:.1f} %."
            if cost or running else "")


def wait_kept(week, keep, cost, running):
    """--gate in workdays and share mode: exit 2 with the wait's words while the week used plus `running` and `cost` is
    over 100 % less `keep` (budget.kept), whatever else is set: today's override, the week's last 12 h. `week`:
    week_now()'s (used, reset), None when it cannot be read (then it never waits)."""
    if not week or week[0] + cost + running <= 100 - keep:
        return
    sys.stderr.write(f"Build waits for room: {round(week[0], 1):g} % of the week is used; {keep:g} % is kept for your "
                     f"own work.{needs_words(cost, running)}\n")
    sys.exit(2)


def week_read(now):
    """The last 7 days' replies and the week's figure from them (week_now()), read once for all the gate's rules."""
    rows = week_rows(now)
    return rows, week_now(now, rows)


def auto_why(g, own, used, line, keep, week_reset):
    """Why auto-daily's builds wait, in words: nothing left of the week for them, the week full, or over the day's
    line."""
    if used + keep >= 100 or line.per_sec <= 0:
        return f"nothing is left for the builds this week; builds wait until {week_reset.astimezone():%a %H:%M}."
    if g["full"]:
        return f"{round(used, 1):g} % of the week is used; {keep:g} % is kept for your own work."
    return (f"the builds used {own - line.y0:.1f} % today; their line is at {g['line'] - line.y0:.1f} % "
            f"({line.per_sec * budgets.DAY:.1f} % a day: what is left over the time to the reset).")


def curve_words(own, line_now, line, now):
    """auto's builds against their curve: "the builds used 12.0 %; their line is at 14.1 % (2.0 % under the calendar)"."""
    return (f"the builds used {own:.1f} %; their line is at {line_now:.1f} % "
            f"({curve.calendar(line.at0, line.reset, now) - line_now:.1f} % under the calendar)")


def wait_budget(rows, used, week_reset, now, mode, rule, cost, running, override):
    """--gate in budget, rate, auto and auto-daily mode: exit 2 with the wait's words while the builds' own use plus
    `running` and `cost` is over their line, or the week plus them would pass 100 % (auto-daily: 100 % less the share
    kept); the week's last 12 h never wait, the autos' neither way (no override, no free hours)."""
    own, line, day = watch_builds(rows, used, week_reset, now, mode, rule)
    keep = budgets.kept(rule, now, week_reset, day) if mode == "auto-daily" else 0
    g = budgets.gate(own, used, line, now, builds_opens(mode, week_reset), cost + running,
                     top_of(mode, rule, now, week_reset, day))
    if not g["waits"]:
        return
    needs = needs_words(cost, running)
    if mode in AUTOS:
        room = f" Room about {when(g['back'], now)}." if g["back"] and used + keep < 100 else ""
        if mode == "auto":
            why = (f"{round(used, 1):g} % of the week is used, and the builds would take it past 100 %." if g["full"]
                   else curve_words(own, g["line"], line, now) + ".")
        else:
            why = auto_why(g, own, used, line, keep, week_reset)
        sys.stderr.write(f"Build waits for room: {why}{needs}{room}\n")
        sys.exit(2)
    if g["full"]:
        why = f"{round(used, 1):g} % of the week is used, and the builds would take it past 100 %."
    elif mode == "rate":
        why = (f"the builds used {own - line.y0:.1f} % today; their line is at {g['line'] - line.y0:.1f} % "
               f"({budgets.number(rule, 'rate'):g} % a day from {line.y0:.1f} % at {line.at0:%H:%M}).")
    else:
        why = (f"the builds used {round(own, 1):g} % of the week, their budget line is at {g['line']:.0f} % "
               f"({budgets.number(rule, 'budget'):g} % at the reset).")
    back = f"Room about {when(g['back'], now)}, n" if g["back"] else "N"
    sys.stderr.write(f"Build waits for room: {why}{needs} {back}o pause from {g['opens'].astimezone():%a %H:%M}. "
                     f"Small fixes can go on; the maintainer lifts it for today with: date +%Y-%m-%d > {override}\n")
    sys.exit(2)


def week_rows(now):
    """The last 7 days' replies, as the plain run reads them each minute (the same cache); None when a log cannot be
    read (one gone while read, two runs at once)."""
    try:
        return load_all(now - timedelta(days=7))
    except (OSError, ValueError):
        return None


def gate(used, week_reset, now, points, need=0.0, drop=0.0, rule=None):
    """What the gate does now. The pace line runs from the week's start (or a refill) to its reset, 0 to 100 %; a
    build waits while the week used plus `need` (what the builds running still spend and its own cost, in %) is over
    the pause line (curve.py: from 0, turning into the calendar plus `points`, less `drop` while waiting for the resume
    line), never in the last 12 h before the reset: room for the next build (the maintainer, 2026-10-13: "yes"), as the
    dev board's devboard/hooks/gateroom.ts says it.
    {"calendar": the line now in %, "start": a refill's moment or None, "waits", "free": the last 12 h,
    "back": when the pause line reaches used + need if nothing more is used, None when not before "opens",
    "opens": where the last 12 h start}"""
    rule = rule or {}
    start = line_start(week_reset, now)
    span = week_reset - start
    calendar = (now - start) / span * 100
    opens = week_reset - timedelta(hours=FREE_HOURS)
    free = now >= opens
    over = used + need > budgets.pause_at(calendar, points, drop, rule)
    back = curve.first(lambda at: budgets.pause_at(curve.calendar(start, week_reset, at), points, drop, rule)
                       >= used + need, now, opens) if over else None
    return {"calendar": calendar, "start": start if span < timedelta(days=7) else None, "waits": over and not free,
            "free": free, "back": back, "opens": opens}


def gate_args(argv):
    """--gate's own words: POINTS (None when not given), --cost C and --running R in % of the week (0 when not given
    or not a number: the gate then looks at the week alone, never at a figure it cannot read)."""
    figures, rest, i = {"--cost": 0.0, "--running": 0.0}, [], 0
    while i < len(argv):
        if argv[i] in figures and i + 1 < len(argv):
            try:
                figures[argv[i]] = max(0.0, float(argv[i + 1]))
            except ValueError:
                pass
            i += 2
        else:
            rest.append(argv[i])
            i += 1
    try:
        points = float(rest[0]) if rest else None
    except ValueError:
        points = None
    return points, figures["--cost"], figures["--running"]


def when(at, now):
    """A time the gate says: "02:10" today, else "Tue 02:10"."""
    local = at.astimezone()
    return f"{local:%H:%M}" if local.date() == now.astimezone().date() else f"{local:%a %H:%M}"


def ahead(used, calendar):
    """How far the week runs ahead of the line, in % with one decimal: the two numbers shown, one decimal each, taken
    apart (the maintainer, 2026-10-20), so what is said adds up."""
    return round(round(used, 1) - round(calendar, 1), 1)


def side(used, calendar):
    """The week against the line in words: "on pace" (under 0.1 %), "2.3 % ahead" or "3.0 % behind"."""
    gap = ahead(used, calendar)
    return "on pace" if abs(gap) < 0.1 else f"{abs(gap):.1f} % {'ahead' if gap > 0 else 'behind'}"


def pace(used, week_reset, now, points, builds=None, drop=0.0, rule=None):
    """The week's use against the pace line, then the gate's times: "calendar 74 %, 2 % ahead, on pace again about
    Thu 14:20, no pause from Sun 20:00"; after a refill "... ahead since the refill of Wed 10:00, ...". With `builds`
    ((mode, own use, their Line now, gate.json, the work day in auto-daily): budget.py), the builds' own use against
    their line, and when it reaches it: "calendar 32 %, 35 % ahead, builds 36.6 % of their 40 %, on pace again about
    Fri 13:20, ..."; a rate: "..., builds 3.1 % of their 4.0 % today (from 2.0 % at 08:00), ..."; auto: "..., builds
    3.1 % of their 4.0 % (1.0 % under the calendar), on pace again about ..." and from its free moment "..., builds
    3.1 % of their 100 % (they have no limit until Mon 08:00), ..."; auto-daily: "..., builds 3.1 % of their 4.0 %
    today (from 2.0 % at 08:00, 1.2 % a day), you about 7.6 % a work day, on pace again about ..." and no pause words
    for the two autos (the dev board reads all of them). `drop`: how far the pause line is dropped while waiting for
    the resume line (calendar mode)."""
    g = gate(used, week_reset, now, points, drop=drop, rule=rule)
    words = f"calendar {g['calendar']:.1f} %, {side(used, g['calendar'])}"
    if g["start"]:
        words += f" since the refill of {g['start'].astimezone():%a %H:%M}"
    if builds:
        mode, own, line, rule, day = builds
        b = budgets.gate(own, used, line, now, week_reset if mode in AUTOS else g["opens"],
                         top=top_of(mode, rule, now, week_reset, day))
        if mode == "rate":
            words += (f", builds {own - line.y0:.1f} % of their {b['line'] - line.y0:.1f} % today "
                      f"(from {line.y0:.1f} % at {line.at0:%H:%M})")
        elif mode == "auto-daily":
            words += (f", builds {own - line.y0:.1f} % of their {b['line'] - line.y0:.1f} % today "
                      f"(from {line.y0:.1f} % at {line.at0:%H:%M}, {line.per_sec * budgets.DAY:.1f} % a day), "
                      f"you about {day:.1f} % a work day")
        elif mode == "auto":
            under = (f"they have no limit until {week_reset.astimezone():%a %H:%M}" if line.free and now >= line.free
                     else f"{g['calendar'] - b['line']:.1f} % under the calendar")
            words += f", builds {own:.1f} % of their {b['line']:.1f} % ({under})"
        else:
            words += f", builds {own:.1f} % of their {budgets.number(rule, 'budget'):g} %"
        g = dict(g, back=b["back"])
    if g["back"]:
        words += f", on pace again about {g['back'].astimezone():%a %H:%M}"
    if builds and builds[0] in AUTOS:                    # no pause to speak of: they keep to the reset
        return words
    return words + (", no pause now (the week's last 12 h)" if g["free"] else f", no pause from {g['opens'].astimezone():%a %H:%M}")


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
    week = with_tenths(a, rows, at, cal["week_per_pct"])      # the reading's tenths, then what came after it
    return {"week": week + after / cal["week_per_pct"], "week_reset": week_reset,
            "window": window, "window_reset": window_reset, "since": at}


def windows(rows, cal, now):
    """(week reset, window start, window reset) now, from the reset times /usage gave: the week moves on
    in whole weeks; a 5 h window starts at the first reply after the previous one ended."""
    week_reset = parse(cal["week_reset"])
    while week_reset <= now:
        week_reset += timedelta(days=7)
    start, end = parse(cal["window_reset"]) - timedelta(hours=5), parse(cal["window_reset"])
    times = sorted(r[0] for r in rows)
    while end <= now:
        later = [t for t in times if t >= end]
        if not later:
            return week_reset, None, None
        start, end = later[0], later[0] + timedelta(hours=5)
    return week_reset, start, end


def live_week(real, now, rows=None):
    """The live week's % with tenths (with_tenths), by the calibration; `rows` the last 7 days' replies when already
    read. Its whole % with no rise seen, no calibration, or logs it cannot read."""
    if not real.get("rose"):
        return real["week"]
    try:
        per_pct = json.load(open(CALIBRATION))["week_per_pct"]
        rows = load_all(now - timedelta(days=7)) if rows is None else rows   # 7 days as the plain run: the same cache
    except (OSError, ValueError, KeyError, TypeError):  # a log gone while read, two runs at once: the whole %
        return real["week"]
    return with_tenths(real, rows, now, per_pct)


def week_now(now, rows=None):
    """(the week's % used, its reset): live with its tenths, else the last reading plus what was used since, else the
    calibration's estimate (after a refill, what was used since it); None with no calibration. `rows`: the last 7
    days' replies when already read (enough: the week and its last reading are within them)."""
    real = live(now)
    if real:
        return live_week(real, now, rows), real["week_reset"]
    try:
        cal = json.load(open(CALIBRATION))
    except (OSError, ValueError):
        return None
    rows = load_all(now - timedelta(days=8)) if rows is None else rows
    kept = from_anchor(rows, cal, now)
    if kept:
        return kept["week"], kept["week_reset"]
    week_reset, _, _ = windows(rows, cal, now)
    since = line_start(week_reset, now)
    return sum(r[1] for r in rows if r[0] >= since) / cal["week_per_pct"], week_reset


def series(now):
    """The week every 15 minutes, for the dev board's chart in Ghostty (specs/board-ghostty.md; the maintainer,
    2026-10-14: "for the day view it's more rough ... maybe we should take 15 to 30 min"): {"points": [[x, y], ...]
    with x in % of the week's time from its start (Monday to Monday) and y in % of the week used: the week's course
    (course(), the one the gate walks); "builds": the same for the runners' own sessions (builds.py; the maintainer,
    2026-10-14: "will builds still happen the whole week alongside with my own use?"), at the same x; "prwatch": what PR
    Watch's sessions used, the same course (its last point is the week's total of theirs; your own sessions are the
    week less builds less PR Watch at each point); "from": where the pace line starts (a refill, else 0); "opens": where the
    week's last 12 h start; "days": each day's name from the start; "start": when the week started (ISO), for the Day
    view's hours}. None with no numbers."""
    rows = load_all(now - timedelta(days=7))          # as the plain run each minute, so the cache keeps the same files
    week = week_now(now, rows)
    if not week:
        return None
    used, week_reset = week
    start, begin = week_reset - timedelta(days=7), line_start(week_reset, now)
    span = (week_reset - start).total_seconds()
    def x(at):
        return round((at - start).total_seconds() / span * 100, 2)
    points = [[x(at), round(y, 2)] for at, y in course(rows, used, begin, now)]
    mine, theirs = builds.parts(rows, ROOT, builds.runner_ids(paths.SESSIONS, begin))
    own = builds.share(mine, rows, used, begin, now)  # course() scales by its rows: the builds' share keeps the week's
    other = builds.share(theirs, rows, used, begin, now)
    return {"points": points, "builds": [[x(at), round(y, 2)] for at, y in course(mine, own, begin, now)],
            "prwatch": [[x(at), round(y, 2)] for at, y in course(theirs, other, begin, now)], "from": x(begin),
            "opens": x(week_reset - timedelta(hours=FREE_HOURS)),
            "days": [f"{(start + timedelta(days=d)).astimezone():%a}" for d in range(7)], "start": start.isoformat()}


def builds_said(rows, used, week_reset, now):
    """The builds' own use so far, in words: "builds 36.1 % of the week since Mon 07:59 (the runners' own sessions) ·
    PR Watch 7.9 %"."""
    begin = line_start(week_reset, now)
    mine, theirs = builds.parts(rows, ROOT, builds.runner_ids(paths.SESSIONS, begin))
    return (f"builds {builds.share(mine, rows, used, begin, now):.1f} % of the week since {begin.astimezone():%a %H:%M} "
            f"(the runners' own sessions) · PR Watch {builds.share(theirs, rows, used, begin, now):.1f} %")


def main(argv):
    now = datetime.now(timezone.utc)
    if argv[:1] == ["--series"]:
        print(json.dumps(series(now) or {}))
        return
    if argv[:1] == ["--calibrate"]:                      # --calibrate WEEK% WINDOW% WEEK_RESET WINDOW_RESET (ISO)
        week_pct, window_pct, week_reset, window_reset = float(argv[1]), float(argv[2]), parse(argv[3]), parse(argv[4])
        rows = load_all(now - timedelta(days=8))
        week_units = sum(r[1] for r in rows if r[0] >= line_start(week_reset, now))   # after a refill: since it
        window_units = sum(r[1] for r in rows if r[0] >= window_reset - timedelta(hours=5))
        json.dump({"at": now.isoformat(), "week_reset": week_reset.isoformat(), "window_reset": window_reset.isoformat(),
                   "week_per_pct": week_units / week_pct, "window_per_pct": window_units / window_pct},
                  open(CALIBRATION, "w"))
        print(f"calibrated: 1 % of the week = {week_units / week_pct / 1e6:.2f} M units, "
              f"1 % of a 5 h window = {window_units / window_pct / 1e6:.2f} M units")
        return
    if argv[:1] == ["--gate"]:                          # before a build: exit 2 and it waits
        points, rule = gate_points()                     # the board's Gate box sets them (the maintainer, 2026-10-07:
        given, cost, running = gate_args(argv[1:])       # "a pacing mechanism, so that we could stretch the use of
        if not rule and given is not None:               # claude for the whole week")
            points = given
        mode = budgets.mode_of(rule)
        if mode == "whole":                              # builds never wait (the maintainer, 2026-10-06: "how about adding a
            hold(None, None)                             # toggle for the gate?"; since 2026-10-15 a choice of "Builds may use")
            return
        if mode in ("workdays", "share"):                # the maintainer's own share (2026-10-15: "I want at least 20% left
            _, week = week_read(now)                     # for my work"), no override and no last-12-h exemption
            hold(None, None)
            if week:
                wait_kept(week, budgets.kept(rule, now, week[1]), cost, running)
            return
        if mode in AUTOS:                                # its own line and share (2026-10-15: "yes"): no override and no
            rows, week = week_read(now)                  # last-12-h exemption
            if week:
                wait_budget(rows, week[0], week[1], now, mode, rule, cost, running, None)
            return
        override = paths.state("gate-override")
        if os.path.exists(override) and open(override).read().strip() == now.astimezone().strftime("%Y-%m-%d"):
            return
        rows, week = week_read(now)                      # read once: the week's figure and its course
        if not week:
            return                                       # no calibration: no gate (say so elsewhere)
        used, week_reset = week
        if mode in ("budget", "rate"):                   # the builds' own line (budget.py)
            return wait_budget(rows, used, week_reset, now, mode, rule, cost, running, override)
        _, drop = watch(rows, used, week_reset, now, points, rule)   # the resume line while builds wait
        if rule.get("resume") is not False:              # the resume line on: the two lines alone, no cost counted
            cost = running = 0.0
        g = gate(used, week_reset, now, points, cost + running, drop, rule)
        if g["waits"]:
            slack = ((f", {points:.0f} % allowed" if points else "")
                     + (f", {points - drop:.0f} % to go on after a pause" if drop else ""))
            needs = needs_words(cost, running)
            back = f"Room about {when(g['back'], now)}, n" if g["back"] else "N"
            sys.stderr.write(f"Build waits for room: {used:.1f} % of the week is used, the calendar is at "
                             f"{g['calendar']:.1f} % ({side(used, g['calendar'])}{slack}).{needs} {back}o pause from "
                             f"{g['opens'].astimezone():%a %H:%M}. Small fixes can go on; the maintainer lifts it for "
                             f"today with: date +%Y-%m-%d > {override}\n")
            sys.exit(2)
        return
    if argv[:1] == ["--session"]:
        rows = session_rows(argv[1:])
        print(f"{sum(r[1] for r in rows) / 1e6:.2f} M units ({len(rows)} replies)")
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
    est = seen = None                                    # seen: the week's % and its reset, once read
    points, rule = gate_points()
    real = live(now)
    if real:
        used = live_week(real, now, rows)                # the gate's figure: its pace and times, the shown % whole
        seen = used, real["week_reset"]
        said = looked(rows, used, real["week_reset"], now, points, rule)
        days_left = max((real["week_reset"] - now).total_seconds() / 86400, 0.01)
        in_win = (f"{real['window']:.0f} % of this 5 h window (resets {real['window_reset'].astimezone():%H:%M})"
                  if real["window_reset"] else "0 % of this 5 h window (none open)")
        est = (f"  {in_win} · "
               f"{real['week']:.0f} % of the week (resets {real['week_reset'].astimezone():%a %d %H:%M}), "
               f"{(100 - real['week']) / days_left:.0f} % a day left to spend; {said}"
               f"{said_tenths(used, real['week'])} (live, from Anthropic)")
        try:                                             # keep the estimate honest for when live() fails
            week_units = total(line_start(real["week_reset"], now))   # after a refill, the % counts from it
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
            seen = kept["week"], kept["week_reset"]
            said = looked(rows, kept["week"], kept["week_reset"], now, points, rule)
            days_left = max((kept["week_reset"] - now).total_seconds() / 86400, 0.01)
            in_win = (f"≈ {kept['window']:.0f} % of this 5 h window (resets {kept['window_reset'].astimezone():%H:%M})"
                      if kept["window"] is not None else "the 5 h window of the last reading has ended")
            est = (f"  {in_win} · ≈ {kept['week']:.0f} % of the week (resets {kept['week_reset'].astimezone():%a %d %H:%M}), "
                   f"{(100 - kept['week']) / days_left:.0f} % a day left to spend; {said} "
                   f"(from the reading of "
                   f"{kept['since'].astimezone():%a %H:%M} on)")
            raise KeyError("anchored")
        week_reset, start, end = windows(rows, cal, now)
        week_pct = total(line_start(week_reset, now)) / cal["week_per_pct"]
        seen = week_pct, week_reset
        days_left = max((week_reset - now).total_seconds() / 86400, 0.01)
        said = looked(rows, week_pct, week_reset, now, points, rule)
        in_window = (f"≈ {total(start) / cal['window_per_pct']:.0f} % of this 5 h window (resets {end.astimezone():%H:%M})"
                  if start else "no 5 h window open")
        est = (f"  {in_window} · ≈ {week_pct:.0f} % of the week (resets {week_reset.astimezone():%a %d %H:%M}), "
               f"{(100 - week_pct) / days_left:.0f} % a day left to spend; {said}")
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
    if seen:
        print(builds_said(rows, seen[0], seen[1], now))


if __name__ == "__main__":                  # progress.py imports it for a session's own cost
    main(sys.argv[1:])
