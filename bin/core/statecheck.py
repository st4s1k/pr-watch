"""What a hand-made layout of a state machine's picture gets wrong (core/statedraw.py), as words, so a test can fail
on it: a state or start dot with no place, a text wider than its box, notes taller than it, a member outside its
group, a route or side naming no arrow, a route that does not start and end at its boxes, an arrow through a box, two
arrows on one line, words over a box, an arrow or other words, and a group arrow whose moves have different words."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import statedraw, statemachine  # noqa: E402
from core.statedraw import CHAR, TITLE, Layout  # noqa: E402
from core.statemachine import Table  # noqa: E402


def _meets(a: tuple, b: tuple) -> bool:
    """True when two (left, top, right, bottom) rects share area."""
    return a[0] < b[2] and a[2] > b[0] and a[1] < b[3] and a[3] > b[1]


def _inside(rect: tuple, frame: tuple) -> bool:
    return frame[0] <= rect[0] and rect[2] <= frame[2] and frame[1] <= rect[1] and rect[3] <= frame[3]


def _rect(box) -> tuple:
    return box.x, box.y, box.x + box.w, box.y + box.h


def _crosses(points: list, rect: tuple) -> bool:
    """True when the line through `points` runs through the rect (left, top, right, bottom), 2 px in from its edge."""
    left, top, right, bottom = rect[0] + 2, rect[1] + 2, rect[2] - 2, rect[3] - 2
    for (x1, y1), (x2, y2) in zip(points, points[1:]):
        low, high, dx, dy = 0.0, 1.0, x2 - x1, y2 - y1
        for p, q in ((-dx, x1 - left), (dx, right - x1), (-dy, y1 - top), (dy, bottom - y1)):
            if p == 0:
                if q < 0:
                    low, high = 1.0, 0.0
            elif p < 0:
                low = max(low, q / p)
            else:
                high = min(high, q / p)
        if low < high:
            return True
    return False


def _on_edge(point: tuple, rect: tuple) -> bool:
    """True when the point is on the border of the (x, y, w, h) rect, give or take 2 px."""
    x, y, w, h = rect
    inside = x + 2 <= point[0] <= x + w - 2 and y + 2 <= point[1] <= y + h - 2
    return x - 2 <= point[0] <= x + w + 2 and y - 2 <= point[1] <= y + h + 2 and not inside


def _boxes(name: str, table: Table, layout: Layout) -> list:
    faults = []
    for state in statemachine.states(table):
        box = layout.boxes.get(state)
        if box is None:
            faults.append(f"{name}: {state} has no place")
            continue
        lines = [(statemachine.label(table, state), TITLE), (table.owners.get(state, ("", ""))[0], CHAR),
                 *[(note, CHAR) for note in box.notes]]
        faults += [f"{name}: '{line}' is wider than the box of {state}" for line, width in lines
                   if not box.frame and len(line) * width + 24 > box.w]
        if box.notes and not box.frame and statedraw.first_note(lines[1][0]) + 16 * (len(box.notes) - 1) + 8 > box.h:
            faults.append(f"{name}: the notes of {state} are taller than its box")
    starts = {(frm, to) for frm, to, _ in statemachine.moves(table)}
    for state in layout.starts:
        if (None, state) not in starts and not _group_starts(layout, state, starts):
            faults.append(f"{name}: a start dot for {state}, which no move from no state enters")
    for group in layout.groups.values():
        frame = (group.x, group.y, group.x + group.w, group.y + group.h)
        faults += [f"{name}: {state} is not inside its group {group.name}" for state in group.members
                   if state in layout.boxes and not layout.boxes[state].frame
                   and not _inside(_rect(layout.boxes[state]), frame)]
    return faults


def _group_starts(layout: Layout, name: str, starts: set) -> bool:
    """True when `name` is a group whose every member has a move from no state: one start dot for them all."""
    group = layout.groups.get(name)
    return bool(group) and all((None, member) in starts for member in group.members)


def _routes(name: str, layout: Layout, drawn: list) -> list:
    faults, ends = [], {arrow.ends for arrow in drawn}
    for kind, named in (("route", layout.routes), ("side", layout.sides)):
        faults += [f"{name}: a {kind} for {frm} to {to}, which no arrow runs" for frm, to in named if (frm, to) not in ends]
    for arrow in drawn:
        if arrow.ends in layout.routes:
            frm, to = arrow.ends
            for point, end in ((arrow.points[0], frm), (arrow.points[-1], to)):
                if not _on_edge(point, statedraw.rect_of(layout, end)):
                    faults.append(f"{name}: the route {frm} to {to} does not meet {end}")
    return faults


def _drawn(name: str, table: Table, layout: Layout, solid: dict) -> list:
    """Faults of the arrows and words of one part against every box of the drawing."""
    faults, drawn = [], statedraw.arrows(name, table, layout)
    words = {arrow.ends: _words(table, arrow) for arrow in drawn}
    faults += [f"{name}: the moves of the arrow {ends[0]} to {ends[1]} have different words" for ends, found in words.items()
               if len(found) > 1]
    labels = [(arrow, statedraw.label_box(arrow.label)) for arrow in drawn if arrow.label]
    for number, arrow in enumerate(drawn):
        own = {(name, end) for end in arrow.ends}
        for other in drawn[number + 1:]:
            if _same_line(arrow.points, other.points):
                faults.append(f"{name}: the arrows {arrow.ends[0]} to {arrow.ends[1]} and {other.ends[0]} to "
                              f"{other.ends[1]} run on one line")
        for key, rect in solid.items():
            if key not in own and _crosses(arrow.points, rect):
                faults.append(f"{name}: the arrow {arrow.ends[0]} to {arrow.ends[1]} runs through {key[1]}")
    for number, (arrow, box) in enumerate(labels):
        faults += [f"{name}: the words '{arrow.words}' run over {key[1]}" for key, rect in solid.items()
                   if _meets(box, rect)]
        faults += [f"{name}: the words '{arrow.words}' run over the arrow {other.ends[0]} to {other.ends[1]}"
                   for other in drawn if other is not arrow and _crosses(other.points, box)]
        faults += [f"{name}: the words of {arrow.ends[0]} to {arrow.ends[1]} run over those of {other.ends[0]} to "
                   f"{other.ends[1]}" for other, rival in labels[number + 1:] if _meets(box, rival)]
    return faults


def _words(table: Table, arrow) -> set:
    """The words of the moves an arrow stands for."""
    said = {(frm, to): words for frm, to, words in statemachine.moves(table)}
    return {said[pair] for pair in arrow.covers}


def _same_line(a: list, b: list) -> bool:
    """True when two arrows share a stretch of line (their ends within 1 px, either way round)."""
    near = lambda p, q: abs(p[0] - q[0]) <= 1 and abs(p[1] - q[1]) <= 1  # noqa: E731
    return (near(a[0], b[0]) and near(a[-1], b[-1])) or (near(a[0], b[-1]) and near(a[-1], b[0]))


def check(parts: list) -> list:
    """The faults of a drawing; `parts`: [(name, table, layout)]. [] for a drawing that is right."""
    faults, solid = [], {}
    for name, table, layout in parts:
        faults += _boxes(name, table, layout)
        solid.update({(name, state): _rect(box) for state, box in layout.boxes.items() if not box.frame})
    for name, table, layout in parts:
        starts = {(frm, to) for frm, to, _ in statemachine.moves(table)}
        group_start = {member for name, group in layout.groups.items() if name in layout.starts
                       and _group_starts(layout, name, starts) for member in group.members}
        if any(state not in layout.boxes for state in statemachine.states(table)) or any(
                frm is None and to not in layout.starts and to not in group_start
                for frm, to, _ in statemachine.moves(table)):
            faults.append(f"{name}: not drawn: a state or start dot has no place")
            continue                                   # its arrows cannot be placed
        drawn = statedraw.arrows(name, table, layout)
        faults += _routes(name, layout, drawn) + _drawn(name, table, layout, solid)
    return faults
