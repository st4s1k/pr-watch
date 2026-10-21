"""Where PR Watch's week goes from now if its passes keep coming at their usual pace (the Usage tab's chart): it
climbs to the pause line, waits there for the go-on line, climbs again; in the week's last 12 hours nothing holds it. Where
it reaches the whole budget is where the week runs out. x in % of the week's time, y in % of the week used. Pure."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed

HOUR = 100 / 168                                       # an hour, in % of the week's time
IN_USE = 0.01                                          # a step that used less, in % of the week an hour, is an idle one
STEP = 0.05                                            # x between two looks, in % of the week's time (5 minutes)
ON = 1e-9


def median(numbers):
    """The middle one, or the mean of the middle two; None with none."""
    found = sorted(numbers)
    middle = len(found) // 2
    return None if not found else found[middle] if len(found) % 2 else (found[middle - 1] + found[middle]) / 2


def usual_pace(points):
    """The median of the 15-minute steps with use, in % of the week an hour; None with none. points: [(x, y)]; a step
    shorter than half the usual one (the last to now) is left out."""
    steps = [b[0] - a[0] for a, b in zip(points, points[1:])]
    usual = median(steps) or 0
    rates = [(b[1] - a[1]) / ((b[0] - a[0]) / HOUR) for a, b in zip(points, points[1:]) if b[0] - a[0] > usual / 2]
    return median([rate for rate in rates if rate > IN_USE])


def zigzag(now, rate, pause, go_on, budget, free_from, held, rides=False):
    """The path from `now` (x, y), as [(x, y)] of its turns, with "out" (x where it reaches `budget`, or None), "meets"
    (x where it first reaches the pause line), "back" (the first point where a wait ends) and "turns" ([(kind, x)] of
    each "pause" and "go on", in order). rate: % of the week an hour; pause(x), go_on(x): the lines, go_on under or on
    pause; free_from: x from where nothing holds; held: waiting now; rides: no go-on line of its own (the resume row
    off): once on the pause line it follows it, no turns."""
    k = rate / HOUR                                    # % used per % of time
    x, y = now
    path, found = [(x, y)], {"out": None, "meets": None, "back": None, "turns": []}
    while x < 100 and y < budget - ON:
        x = min(100.0, x + STEP)
        if x >= free_from:
            held = False
        if held and rides:
            if pause(x) >= y - ON:                     # on the line, or flat until it rises to the use
                if y < pause(x) - ON or not found["back"] and path[-1][1] == y and path[-1][0] < x - STEP:
                    found["back"] = found["back"] or (x, y)
                y = pause(x)
                if round(x / STEP) % 10 == 0:
                    path.append((x, y))
            continue
        if held:
            if y <= go_on(x) + ON:
                held = False
                path.append((x, y))
                found["back"] = found["back"] or (x, y)
                found["turns"].append(("go on", x))
            continue
        y += k * STEP
        if x < free_from and y >= pause(x) - ON:
            y, held = pause(x), True
            path.append((x, y))
            found["meets"] = found["meets"] or x
            found["turns"].append(("pause", x))
    if y >= budget - ON:
        found["out"] = x
        path.append((x, budget))
    elif path[-1][0] < x:
        path.append((x, y))
    return dict(found, path=path)
