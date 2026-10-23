"""A state machine's picture, drawn from its tables (core/statemachine.py): one SVG on a light surface, each state a
rounded box coloured by its owner, each move an arrow with its words, in the light and dark colours of the docs.
The tables say what is drawn (every move is an arrow, every state a box); a Layout says where: a place per state, the
groups several states share (a move that all of a group's states make to one state is one arrow from the group), a
start dot for a move from no state, and a route for an arrow that a straight line would draw across a box. Nothing is
laid out by itself: core/statecheck.py lists what a layout gets wrong, so it can be corrected by hand and tested."""
from __future__ import annotations

import html
import sys
from dataclasses import dataclass, field
from typing import Optional

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import statemachine  # noqa: E402
from core.statemachine import Table  # noqa: E402

CLASSES = {"session": "ses", "app": "code", "you": "you", "github": "hold", "stopped": "stop"}   # an owner kind's colour
GAP, CHAR, TITLE = 7, 5.7, 8.0                         # px: the two arrows of a pair apart; a text's width per character
WRAP = 26                                              # characters of an arrow's words per line along a vertical arrow
LINE = 13                                              # px between two lines of words


@dataclass(frozen=True)
class Box:
    """Where a state is (x, y, width, height) and its extra lines under the owner. `frame`: a state that holds a part
    of its own, drawn as a panel with its name over it; `end`: the box of a state that ends something (a ring inside);
    `dashed`: a state nothing moves into."""
    x: float
    y: float
    w: float
    h: float
    notes: tuple = ()
    frame: bool = False
    end: bool = False
    dashed: bool = False


@dataclass(frozen=True)
class Group:
    """States drawn together in a dashed frame (x, y, w, h) with a name over it. `out` False: each member keeps its
    own moves out of the group (only the moves into it, a start dot's included, are one arrow of the group)."""
    name: str
    x: float
    y: float
    w: float
    h: float
    members: tuple
    out: bool = True


@dataclass
class Layout:
    """Where one table is drawn: `boxes` {state: Box}; `groups` {name: Group}; `starts` {state: (x, y)} the dot of the
    move into it from no state; `routes` {(from, to): [(x, y)]} an arrow's points, where from and to are a state or a
    group; `sides` {(from, to): +1 or -1} the side an arrow's words go to where the usual one has no room (+1 right of a
    vertical arrow, below a horizontal one); `panel` the part's own surface and its name (x, y, w, h, name)."""
    boxes: dict
    groups: dict = field(default_factory=dict)
    starts: dict = field(default_factory=dict)
    routes: dict = field(default_factory=dict)
    sides: dict = field(default_factory=dict)
    panel: Optional[tuple] = None


@dataclass
class Arrow:
    """One arrow: the moves it stands for (`covers`: [(from, to)]), its `points`, its words and where they are."""
    part: str
    ends: tuple
    covers: list
    points: list
    words: str
    label: Optional[tuple]                             # (x, y, anchor, lines, rotated) or None with no words


def _overlap(a1: float, a2: float, b1: float, b2: float) -> Optional[float]:
    """The middle of where two ranges overlap, or None when they share less than 24 px."""
    low, high = max(a1, b1), min(a2, b2)
    return (low + high) / 2 if high - low >= 24 else None


def _center(rect: tuple) -> tuple:
    return rect[0] + rect[2] / 2, rect[1] + rect[3] / 2


def _clip(rect: tuple, inside: tuple, outside: tuple) -> tuple:
    """Where the line from `inside` (a point in the rect) to `outside` leaves the rect."""
    dx, dy = outside[0] - inside[0], outside[1] - inside[1]
    steps = [((rect[0] + rect[2] if dx > 0 else rect[0]) - inside[0]) / dx if dx else 1e9,
             ((rect[1] + rect[3] if dy > 0 else rect[1]) - inside[1]) / dy if dy else 1e9]
    return inside[0] + dx * min(steps), inside[1] + dy * min(steps)


def _toward(a: tuple, b: tuple, distance: float) -> tuple:
    length = max(((b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) ** 0.5, 1)
    return a[0] + (b[0] - a[0]) / length * distance, a[1] + (b[1] - a[1]) / length * distance


def _side(a: tuple, b: tuple) -> int:
    """Which side of the pair's line an arrow runs: +1 right of a vertical one (down) or below a horizontal one
    (leftward); -1 left of it (up) or above it (rightward); a diagonal's normal turns with its direction: +1."""
    if _overlap(a[0], a[0] + a[2], b[0], b[0] + b[2]) is not None:
        return 1 if a[1] < b[1] else -1
    if _overlap(a[1], a[1] + a[3], b[1], b[1] + b[3]) is not None:
        return -1 if a[0] < b[0] else 1
    return 1


def _straight(a: tuple, b: tuple, sign: int, paired: bool) -> list:
    """The points of a straight arrow from rect a to rect b: vertical or horizontal where they face each other, else
    from middle to middle; the two arrows of a pair run GAP apart (`sign`)."""
    shift = sign * GAP / 2 if paired else 0
    across = _overlap(a[0], a[0] + a[2], b[0], b[0] + b[2])
    if across is not None:
        start, end = (a[1] + a[3], b[1]) if a[1] < b[1] else (a[1], b[1] + b[3])
        return [(across + shift, start), (across + shift, end)]
    along = _overlap(a[1], a[1] + a[3], b[1], b[1] + b[3])
    if along is not None:
        start, end = (a[0] + a[2], b[0]) if a[0] < b[0] else (a[0], b[0] + b[2])
        return [(start, along + shift), (end, along + shift)]
    ca, cb = _center(a), _center(b)
    length = max(((cb[0] - ca[0]) ** 2 + (cb[1] - ca[1]) ** 2) ** 0.5, 1)
    nx, ny = (cb[1] - ca[1]) / length * shift, -(cb[0] - ca[0]) / length * shift
    ca, cb = (ca[0] + nx, ca[1] + ny), (cb[0] + nx, cb[1] + ny)
    return [_clip(a, ca, cb), _clip(b, cb, ca)]


def _wrap(words: str, width: int) -> list:
    lines: list = []
    for word in words.split():
        if lines and len(lines[-1]) + 1 + len(word) <= width:
            lines[-1] += " " + word
        else:
            lines.append(word)
    return lines


def _label(points: list, words: str, sign: Optional[int], routed: bool) -> Optional[tuple]:
    """(x, y, anchor, lines, rotated) of an arrow's words, by its longest stretch: right of a vertical one, over a
    horizontal one, by the middle of a diagonal. `sign`: the side of a pair's arrow (None: the usual side)."""
    if not words:
        return None
    (x1, y1), (x2, y2) = max(zip(points, points[1:]), key=lambda s: abs(s[1][0] - s[0][0]) + abs(s[1][1] - s[0][1]))
    mx, my = (x1 + x2) / 2, (y1 + y2) / 2
    if abs(x1 - x2) < 1:                                # vertical
        if routed:
            return mx + 14 * (sign or 1), my, "middle", [words], True
        side, lines = sign or 1, _wrap(words, WRAP)
        return mx + side * 7, my - (len(lines) - 1) * LINE / 2 + 4, "start" if side > 0 else "end", lines, False
    if abs(y1 - y2) < 1:                                # horizontal
        return mx, my + (15 if sign and sign > 0 else -6), "middle", [words], False
    length = max(((x2 - x1) ** 2 + (y2 - y1) ** 2) ** 0.5, 1)                  # a diagonal: on the side it is shifted to
    nx, ny = (y2 - y1) / length * (sign or 1), -(x2 - x1) / length * (sign or 1)
    return mx + nx * 10, my + ny * 10 + 4, "start" if nx >= 0 else "end", _wrap(words, WRAP), False


def _arrows_between(table: Table, layout: Layout) -> list:
    """[(from, to, covers, words)]: the table's moves; those that all the states of a group make to one state, or take
    from one (a group with `out`), are one arrow from or to the group; a move from no state into every member is the
    group's one start."""
    moves = {(frm, to): words for frm, to, words in statemachine.moves(table)}
    done: set = set()
    found = []
    for group in layout.groups.values():
        for other in [None, *statemachine.states(table)]:
            if other in group.members:
                continue
            ways = [([(other, m) for m in group.members], (other, group.name))]
            if other is not None and group.out:
                ways.append(([(m, other) for m in group.members], (group.name, other)))
            for pairs, ends in ways:
                if all(pair in moves and pair not in done for pair in pairs):
                    found.append((*ends, pairs, moves[pairs[0]]))
                    done.update(pairs)
    return found + [(frm, to, [(frm, to)], words) for (frm, to), words in moves.items() if (frm, to) not in done]


def rect_of(layout: Layout, name: Optional[str]) -> tuple:
    found = layout.groups.get(name) or layout.boxes[name]
    return found.x, found.y, found.w, found.h


def arrows(part: str, table: Table, layout: Layout) -> list:
    """Every arrow of the table, as the layout places its ends."""
    found = _arrows_between(table, layout)
    ends = {(frm, to) for frm, to, _, _ in found}
    drawn = []
    for frm, to, covers, words in found:
        routed, paired, sign = layout.routes.get((frm, to)), (to, frm) in ends, layout.sides.get((frm, to))
        if routed:
            points = routed
        elif frm is None:
            box = rect_of(layout, to)
            dot = layout.starts[to]
            edge = _clip(box, _center(box), dot)
            points = [_toward(dot, edge, 5), edge]
        else:
            a, b = rect_of(layout, frm), rect_of(layout, to)
            sign = layout.sides.get((frm, to)) or _side(a, b)
            points = _straight(a, b, sign, paired)
        drawn.append(Arrow(part, (frm, to), covers, points, words,
                           _label(points, words, sign if paired or (frm, to) in layout.sides else None, bool(routed))))
    return drawn


def label_box(label: tuple) -> tuple:
    """(left, top, right, bottom) of an arrow's words."""
    x, y, anchor, lines, rotated = label
    width, height = max((len(line) for line in lines), default=0) * CHAR, (len(lines) - 1) * LINE + 13
    if rotated:
        return x - 8, y - width / 2, x + 8, y + width / 2
    left = x - width / 2 if anchor == "middle" else x - width if anchor == "end" else x
    return left, y - 10, left + width, y - 10 + height


VARS = """
svg { --surface: #ffffff; --fg: #17242c; --muted: #5a6b75; --rule: #d5dfe5; --line: #7f939f; --group: #f7fafc;
  --accent: #1673b8; --accent-soft: #e3f0fa; --code: #0f8a7e; --code-soft: #e0f4f1; --you: #b26a00; --you-soft: #fdf2e0;
  --hold: #6d7c86; --hold-soft: #eef2f4; --stop: #c0392b; --stop-soft: #fbe9e7; }
@media (prefers-color-scheme: dark) { svg { --surface: #16222a; --fg: #e3ecf1; --muted: #93a6b1; --rule: #2a3a44;
  --line: #6f8794; --group: #131e25; --accent: #5fb0ec; --accent-soft: #15334a; --code: #4fd1c0; --code-soft: #12332f;
  --you: #f0b25a; --you-soft: #3a2a12; --hold: #9aabb5; --hold-soft: #22313a; --stop: #f07a6c; --stop-soft: #3d1e1b; } }
"""
RULES = """.bg { fill: var(--surface); }
.b rect { stroke-width: 1.5; }
.ses rect { fill: var(--accent-soft); stroke: var(--accent); }
.code rect { fill: var(--code-soft); stroke: var(--code); }
.you rect { fill: var(--you-soft); stroke: var(--you); }
.hold rect { fill: var(--hold-soft); stroke: var(--hold); stroke-dasharray: 5 4; }
.stop rect { fill: var(--stop-soft); stroke: var(--stop); }
.dashed rect { stroke-dasharray: 5 4; }
.end rect.inner { fill: none; stroke: var(--accent); }
.panel { fill: none; stroke: var(--rule); stroke-width: 1.2; }
.frame { fill: none; stroke: var(--line); stroke-width: 1.6; }
.grp { fill: var(--group); stroke: var(--line); stroke-width: 1.2; stroke-dasharray: 3 4; }
.gl { font: 600 13px "Ubuntu Sans", "Segoe UI", system-ui, sans-serif; fill: var(--muted); }
.t { font: 600 15px "Ubuntu Sans", "Segoe UI", system-ui, sans-serif; fill: var(--fg); }
.s { font: 11.5px "Noto Sans", system-ui, -apple-system, sans-serif; fill: var(--muted); }
.o { font-weight: 500; fill: var(--fg); }
.lbl { font: 11.5px "Noto Sans", system-ui, -apple-system, sans-serif; fill: var(--fg); }
.e { fill: none; stroke: var(--line); stroke-width: 1.6; }
.ah, .dot { fill: var(--line); }
"""
STYLE = VARS + RULES


def scoped_rules(scope: str) -> str:
    """The picture's class rules (not its colours), each selector under `scope`, for a page that inlines the picture
    drawn with style False and sets the colour variables itself."""
    out = []
    for line in RULES.strip().splitlines():
        selectors, _, body = line.partition(" {")
        out.append(", ".join(f"{scope} {one.strip()}" for one in selectors.split(",")) + " {" + body)
    return "\n".join(out)


def _num(value: float) -> str:
    return f"{value:.1f}".rstrip("0").rstrip(".")


def _attr(value: object) -> str:
    return html.escape(str(value), quote=True)


def first_note(owner: str) -> int:
    """The baseline of a box's first note: under the owner line, or where that line would be with none."""
    return 58 if owner else 42


def _box(part: str, state: str, table: Table, box: Box) -> str:
    name, (owner, kind) = statemachine.label(table, state), table.owners.get(state, ("", "session"))
    ident = f'data-state="{_attr(part)}:{_attr(state)}"'
    if box.frame:
        return (f'<rect class="frame" x="{_num(box.x)}" y="{_num(box.y)}" width="{_num(box.w)}" height="{_num(box.h)}" '
                f'rx="16" {ident}/><text class="gl" x="{_num(box.x)}" y="{_num(box.y - 6)}">{html.escape(name)}</text>')
    inner = (f'<rect class="inner" x="{_num(box.x + 4)}" y="{_num(box.y + 4)}" width="{_num(box.w - 8)}" '
             f'height="{_num(box.h - 8)}" rx="7"/>') if box.end else ""
    lines = [f'<text class="t" x="{_num(box.x + 12)}" y="{_num(box.y + 23)}">{html.escape(name)}</text>']
    if owner:
        lines.append(f'<text class="s o" x="{_num(box.x + 12)}" y="{_num(box.y + 42)}">{html.escape(owner)}</text>')
    lines += [f'<text class="s" x="{_num(box.x + 12)}" y="{_num(box.y + first_note(owner) + 16 * number)}">'
              f'{html.escape(note)}</text>' for number, note in enumerate(box.notes)]
    classes = f"b {CLASSES[kind]}" + (" dashed" if box.dashed else "") + (" end" if box.end else "")
    return (f'<g class="{classes}" {ident}><rect x="{_num(box.x)}" y="{_num(box.y)}" width="{_num(box.w)}" '
            f'height="{_num(box.h)}" rx="10"/>{inner}{"".join(lines)}</g>')


def _arrow(arrow: Arrow) -> str:
    path = "M" + " L".join(f"{_num(x)} {_num(y)}" for x, y in arrow.points)
    moves = ";".join(f"{frm or ''}>{to}" for frm, to in arrow.covers)
    out = (f'<path class="e" d="{path}" marker-end="url(#a)" data-part="{_attr(arrow.part)}" '
           f'data-moves="{_attr(moves)}"/>')
    if arrow.label:
        x, y, anchor, lines, rotated = arrow.label
        turn = f' transform="rotate(90 {_num(x)} {_num(y)})"' if rotated else ""
        spans = "".join(f'<tspan x="{_num(x)}" dy="{0 if number == 0 else LINE}">{html.escape(line)}</tspan>'
                        for number, line in enumerate(lines))
        out += f'<text class="lbl" x="{_num(x)}" y="{_num(y)}" text-anchor="{anchor}"{turn}>{spans}</text>'
    return out


def svg(parts: list, size: tuple, title: str, key: Optional[tuple] = None, style: bool = True,
        view: Optional[tuple] = None) -> str:
    """The picture of `parts` ([(name, table, layout)]) on a surface of `size` (width, height), `title` for a screen
    reader. key: (x, y, {kind: words}), the colours' meaning, one under the other. style False: no embedded <style>,
    for a page that inlines the picture and colours its boxes and arrows itself. view: (x, y, width, height), the part
    of the surface to show, as the picture's own size; None shows all of it."""
    left, top, width, height = view or (0, 0, *size)
    origin = f' x="{_num(left)}" y="{_num(top)}"' if view else ""
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{_num(left)} {_num(top)} {_num(width)} {_num(height)}" '
           f'width="{_num(width)}" height="{_num(height)}" '
           f'role="img" aria-label="{_attr(title)}">', f"<title>{html.escape(title)}</title>", *([f"<style>{STYLE}</style>"] if style else []),
           '<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" '
           'orient="auto-start-reverse"><path class="ah" d="M0 0 L10 5 L0 10 z"/></marker></defs>',
           f'<rect class="bg"{origin} width="{_num(width)}" height="{_num(height)}"/>']
    for name, table, layout in parts:
        if layout.panel:
            x, y, w, h, label = layout.panel
            out.append(f'<rect class="panel" x="{_num(x)}" y="{_num(y)}" width="{_num(w)}" height="{_num(h)}" rx="12"/>'
                       f'<text class="gl" x="{_num(x + 14)}" y="{_num(y + 22)}">{html.escape(label)}</text>')
        out += [f'<rect class="grp" x="{_num(g.x)}" y="{_num(g.y)}" width="{_num(g.w)}" height="{_num(g.h)}" rx="14"/>'
                f'<text class="gl" x="{_num(g.x)}" y="{_num(g.y - 8)}">{html.escape(g.name)}</text>'
                for g in layout.groups.values()]
        out += [_box(name, state, table, box) for state, box in layout.boxes.items() if box.frame]
        out += [f'<circle class="dot" cx="{_num(x)}" cy="{_num(y)}" r="5"/>' for x, y in layout.starts.values()]
        out += [_arrow(arrow) for arrow in arrows(name, table, layout)]
        out += [_box(name, state, table, box) for state, box in layout.boxes.items() if not box.frame]
    if key:
        x, y, words = key
        for kind in CLASSES:
            out.append(f'<g class="b {CLASSES[kind]}"><rect x="{_num(x)}" y="{_num(y)}" width="18" height="12" rx="3"/></g>'
                       f'<text class="s" x="{_num(x + 26)}" y="{_num(y + 10)}">{html.escape(words[kind])}</text>')
            y += 28
    return "\n".join([*out, "</svg>"]) + "\n"
