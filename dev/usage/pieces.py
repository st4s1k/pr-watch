"""Auto (daily)'s line in pieces (the maintainer, 2026-10-20: "the slope should change from the present not the past as
well", "but it redraws the line in the past as well"). Each recalculation, the day's start (the reset's hour) or the
learned work day changing mid-day, starts a new piece from where the line stands then; the line before it never moves.
The pieces of the week are kept in state/gate-pieces.json for the gate's next look and the dev board's charts:

    {"week_reset": ISO, "start": ISO, "pieces": [{"at": ISO, "y0": % of the week, "per_sec": % a second, "day": the work day, %}]}

Pure but load() and save(), which read and write that file (tmp + replace: the gate and the board's run may write at
once).
"""
import json
import os
from datetime import datetime, timedelta

import budget

SAME_RESET = timedelta(hours=1)                          # the same weekly reset, give or take its seconds


def load(path, reset, start):
    """This week's pieces, [] when the file has none, is not readable or is of another week or another start of its line
    (a refill: the builds' use starts again from it, so the pieces before it are not this line's). Each with its moment as
    a datetime."""
    try:
        with open(path) as f:
            data = json.load(f)
        if abs(datetime.fromisoformat(data["week_reset"]) - reset) >= SAME_RESET \
                or abs(datetime.fromisoformat(data["start"]) - start) >= SAME_RESET:
            return []
        return [dict(p, at=datetime.fromisoformat(p["at"])) for p in data["pieces"]]
    except (OSError, ValueError, KeyError, TypeError):
        return []


def save(path, reset, start, pieces, before):
    """The pieces written, only when they differ from `before`."""
    if pieces == before:
        return
    tmp = f"{path}.{os.getpid()}.tmp"
    with open(tmp, "w") as out:
        json.dump({"week_reset": reset.isoformat(), "start": start.isoformat(),
                   "pieces": [dict(p, at=p["at"].isoformat()) for p in pieces]}, out)
    os.replace(tmp, path)


def day_piece(at, walk, week_walk, reset, day):
    """The piece for the day that starts at `at`: from the builds' own use, the slope budget.auto_line gives."""
    line = budget.auto_line(day, walk, week_walk, at, reset)
    return {"at": at, "y0": line.y0, "per_sec": line.per_sec, "day": day}


def value_at(piece, at):
    """The piece's line at `at`."""
    return budget.line_from(piece["at"], piece["y0"], piece["per_sec"], at)


def update(saved, walk, week_walk, now, reset, day):
    """`saved` (load()) with what is new at `now`: a piece at each day's start missed since its last piece, then, when
    the learned work day `day` is not the last piece's, a piece at `now` from the line's value there, its slope what
    the week has left less the share kept over the time to the reset. `walk`: the builds' own course, `week_walk`: the
    week's."""
    pieces = list(saved)
    if not pieces:
        pieces.append(day_piece(budget.day_start(now, reset), walk, week_walk, reset, day))
    while True:
        first = budget.day_start(pieces[-1]["at"], reset)
        acme = budget.day_start(first + timedelta(hours=36), reset)    # the next day: 23 to 25 h on
        if acme > now:
            break
        pieces.append(day_piece(acme, walk, week_walk, reset, day))
    last = pieces[-1]
    if abs(last["day"] - day) > 1e-9 and last["at"] < now:
        room = max(0.0, 100 - budget.own_at(week_walk, now) - budget.kept({"mode": "auto-daily"}, now, reset, day))
        left = (reset - now).total_seconds()
        pieces.append({"at": now, "y0": value_at(last, now), "per_sec": room / left if left > 0 else 0.0, "day": day})
    return pieces


def line_for(pieces, reset):
    """A function from a moment to the line there: the last piece that began by then, a Line to the next piece or the
    next day's start; before the first piece, flat at its start."""
    def at(moment):
        before = [i for i, p in enumerate(pieces) if p["at"] <= moment]
        if not before:
            first = pieces[0]
            return budget.Line(moment, first["y0"], 0.0, first["at"])
        i = before[-1]
        p = pieces[i]
        end = pieces[i + 1]["at"] if i + 1 < len(pieces) else \
            budget.day_start(budget.day_start(p["at"], reset) + timedelta(hours=36), reset)
        return budget.Line(p["at"], p["y0"], p["per_sec"], end)
    return at
