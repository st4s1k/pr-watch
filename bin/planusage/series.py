"""PR Watch's use of the week, one point per 15 minutes, for the Usage tab's chart: <state_dir>/usage/series.json,
{"points": [[stamp, % of the week], ...]}, the current week's only. Kept after each check, from the last reading."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock, files  # noqa: E402
from planusage import reading, share, times  # noqa: E402

FILE = os.path.join("usage", "series.json")
EVERY = 15 * 60                                        # seconds between two points


def read(state_dir):
    """The week's points, [(stamp, % of the week PR Watch used)] in order."""
    return [(stamp, used) for stamp, used in files.read_json(os.path.join(state_dir, FILE)).get("points", [])]


def keep(config, state_dir, at):
    """The check hook: adds the point for `at` (a stamp) when the read is on, a reading and the units a % costs are
    known, and the last point is 15 minutes old; drops the points of weeks gone."""
    last = reading.kept(state_dir) if reading.on(config) else None
    per_point = share.learned(state_dir)["week"]
    if not last or not per_point:
        return
    now, reset = clock.parse_stamp(at), times.moment(last["week_reset"])
    while reset <= now:                                # the reading is older than its week
        reset += share.LENGTHS["week"]
    start = reset - share.LENGTHS["week"]
    points = [point for point in files.read_json(os.path.join(state_dir, FILE)).get("points", [])
              if clock.parse_stamp(point[0]) >= start]
    if points and (clock.since(points[-1][0], now) or EVERY) < EVERY:
        return
    use = share.total(share.logged(config), times.stamp(start)) / per_point
    files.write_json(os.path.join(state_dir, FILE), {"points": points + [[at, round(use, 3)]]})
