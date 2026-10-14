"""The gate's budget mode: the builds' own budget (the maintainer, 2026-10-14: "will builds still happen the whole week alongside
with my own use?", then "A" to mockups/usage-builds-budget, with a 40 % budget). Before it the gate capped only
the week's total, so the runners spent about 30 % of the week in their first 16 h and then stopped.

gate.json "budget": B, a whole % of the week (none: the pause line, as before). The budget line runs evenly from 0
where the pace line starts (the week's start, or a refill) to B at the reset. A build waits while the builds' own use
(builds.py: the runners' sessions) plus what the builds running still spend and its own cost is over the line now, or
while the week's total plus those would pass 100 %; never in the week's last 12 h. The maintainer's own sessions and
PR Watch's are never held. Pure: usage.py reads the files and says the words.
"""


def budget_of(rule):
    """gate.json's budget, 0 to 100 % of the week; None when it has none (the pause line) or not a number."""
    budget = rule.get("budget")
    if isinstance(budget, bool) or not isinstance(budget, (int, float)):
        return None
    return float(max(0, min(100, budget)))


def line(budget, start, reset, at):
    """The budget line at `at`, in % of the week: 0 at `start`, `budget` at `reset`."""
    return budget * ((at - start) / (reset - start))


def reaches(budget, start, reset, used):
    """When the budget line reaches `used` %; None when it never does (a budget of 0, or past it)."""
    if budget <= 0 or used > budget:
        return None
    return start + (reset - start) * (used / budget)


def gate(own, used, start, reset, now, budget, opens, need=0.0):
    """What the gate does now in budget mode. `own`: the builds' own use, `used`: the week's total, `need`: what the
    builds running still spend and this one's cost, all in % of the week.
    {"line": the budget line now, "over": the builds over it, "full": the week would pass 100 %, "waits", "free": the
    week's last 12 h, "back": when the line reaches own + need (None when the week would be full, or not before
    `opens`), "opens"}"""
    now_line = line(budget, start, reset, now)
    free = now >= opens
    over, full = own + need > now_line, used + need > 100
    back = reaches(budget, start, reset, own + need) if over and not full else None
    return {"line": now_line, "over": over, "full": full, "waits": (over or full) and not free, "free": free,
            "back": back if back and back < opens else None, "opens": opens}


def waited(walk, start, reset, budget, opens):
    """When the builds' wait now began, walking their course (`walk`: [(moment, % used)], usage.py's course()) as the
    pause line's waited() walks the week's: a wait runs while they are over the budget line, none in the week's last
    12 h; None when they are under it now."""
    since = None
    for at, y in walk:
        if at < opens and y > line(budget, start, reset, at):
            since = since or at
        else:
            since = None
    return since
