"""The Usage tab's address on the dashboard (the host's routes point):
    GET /api/usage   {"ok", "read" (the switch), "lines" (what to say, the first one the lead: PR Watch's share, then the
                     plan's head), "kinds" (a row per kind of session: label, facts, share), "failed" (why the plan
                     cannot be read, else None), "spend", "limits" (the settings as limitsview.of() has them), "head"
                     (PR Watch's use against its limits), "waits" (what holds it now, else ""), "chart" (the week's and the day's
                     lines, chart.build(), else None)}"""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from planusage import limits, limitsview, reading, share, times, words  # noqa: E402


def answer(host, state_dir):
    """The tab's words: the plan's numbers and PR Watch's share in % when the read is on; with it off, what PR Watch
    used in the last 7 days, in two lines."""
    now, config = host.clock(), host.config()
    passes = share.logged(config)
    found = reading.current(host, state_dir, now, passes)
    usage = limits.settings(config.get("usage") or {})
    base = {"ok": True, "read": found is not None, "lines": [], "kinds": [], "failed": None, "spend": words.SPEND,
            "limits": limitsview.of(usage), "head": "", "waits": "", "chart": None}
    if found is None:
        return dict(base, lines=words.off_lines(share.by_kind(passes, times.stamp(now - share.LENGTHS["week"]))))
    if "failed" in found:
        rows = share.by_kind(passes, times.stamp(now - share.LENGTHS["week"]))
        return dict(base, failed=words.failed(found["failed"], now), kinds=[words.kind_row(row) for row in rows])
    per_point, starts = share.learned(state_dir), {name: share.period_start(found, name) for name in share.LENGTHS}
    shares = {name: share.total(passes, times.stamp(starts[name])) / per_point[name] if starts[name] and per_point[name]
              else None for name in share.LENGTHS}
    lines = [words.share_line(shares["week"], shares["window"]), words.head(found, now)]
    rows = share.by_kind(passes, times.stamp(starts["week"]))
    return dict(base, limits=limitsview.of(usage, limitsview.line_now(usage, found, now)),
                lines=[line for line in lines if line], kinds=[words.kind_row(row, per_point["week"]) for row in rows],
                head=limitsview.head(usage, found, passes, per_point, now), waits=limitsview.waits(state_dir, now),
                chart=limitsview.drawn(config, usage, found, passes, per_point, shares["week"], now))


def table(host):
    """{(method, path): handler(request, state_dir) -> (status, answer)}, the handler on `host`."""
    return {("GET", "/api/usage"): lambda request, state_dir: (200, answer(host, state_dir))}
