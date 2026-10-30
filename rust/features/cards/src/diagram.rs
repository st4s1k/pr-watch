//! A table's picture, drawn from its states and its moves: one SVG, each state a box at its place, each move an arrow
//! through the streets between the boxes (the gutters between columns and between rows), so no arrow and no words
//! cross a box. The places are a table here; the tables say what is drawn.
use std::fmt::Write;

use prw_core::table::{Registry, TableDef};

use crate::map::kind;

pub enum Part {
    Pr,
    Review,
}

const W: f64 = 150.0;
const H: f64 = 44.0;
const GX: f64 = 110.0;
const GY: f64 = 80.0;
const MARGIN: f64 = 40.0;
const CHAR: f64 = 5.7;
const LANES: usize = 4;

/// (state id, column, row) for the PR's table.
const PR_PLACES: &[(&str, usize, usize)] = &[
    ("draft", 0, 0),
    ("in_review", 1, 0),
    ("fixing", 2, 0),
    ("staged", 3, 0),
    ("pushing", 4, 0),
    ("held", 0, 1),
    ("waits_for_github", 1, 1),
    ("your_call", 2, 1),
    ("reworking", 3, 1),
    ("check_failing", 4, 1),
    ("behind_main", 0, 2),
    ("conflicts_with_main", 1, 2),
    ("merging", 2, 2),
    ("merge_refused", 3, 2),
    ("closed", 0, 3),
    ("merged", 1, 3),
];
/// The review pass's table.
const PASS_PLACES: &[(&str, usize, usize)] = &[
    ("queued", 0, 0),
    ("running", 1, 0),
    ("paused", 2, 0),
    ("ended", 3, 0),
];

const CSS: &str = ".b rect{stroke:#8a94a6;stroke-width:1.2;rx:8;fill:#fff}.b text{font:12px sans-serif;fill:#222}\
.b .o{font-size:10px;fill:#566}.ses rect{fill:#e8f1ff}.code rect{fill:#eef7ee}.you rect{fill:#fff4e0}.hold rect{fill:#f1ecff}\
.stop rect{fill:#f0f0f0}path.e{fill:none;stroke:#8a94a6;stroke-width:1.2;marker-end:url(#arr)}\
.lbl{font:10px sans-serif;fill:#566;text-anchor:middle}";

struct Place {
    col: usize,
    row: usize,
}

fn x_of(col: usize) -> f64 {
    MARGIN + col as f64 * (W + GX)
}

fn y_of(row: usize) -> f64 {
    MARGIN + row as f64 * (H + GY)
}

/// The street left of column `k` (k = columns: right of the last).
fn gutter_x(k: usize) -> f64 {
    x_of(k) - GX / 2.0
}

/// The street above row `k`.
fn gutter_y(k: usize) -> f64 {
    y_of(k) - GY / 2.0
}

fn places(part: &Part) -> &'static [(&'static str, usize, usize)] {
    match part {
        Part::Pr => PR_PLACES,
        Part::Review => PASS_PLACES,
    }
}

fn table<'a>(reg: &'a Registry, part: &Part) -> Option<&'a TableDef> {
    reg.table(match part {
        Part::Pr => "pr",
        Part::Review => "pass",
    })
}

fn place(part: &Part, id: &str) -> Option<Place> {
    places(part)
        .iter()
        .find(|(name, _, _)| *name == id)
        .map(|&(_, col, row)| Place { col, row })
}

/// The points of the arrow from a box to a box, along the streets. `out` and `into`: which of the arrows at each end
/// this one is, of how many (so they leave and enter at different heights).
/// The points, and where the words go: on the street, over the middle of the run along it.
fn route(
    from: &Place,
    to: &Place,
    out: (usize, usize),
    into: (usize, usize),
    lane: usize,
) -> (Vec<(f64, f64)>, (f64, f64)) {
    let spread = |at: (usize, usize)| {
        (at.0 as f64 - (at.1 as f64 - 1.0) / 2.0) * (30.0 / at.1 as f64).min(6.0)
    };
    let (ya, yb) = (
        y_of(from.row) + H / 2.0 + spread(out),
        y_of(to.row) + H / 2.0 + spread(into),
    );
    let right_of_from = to.col >= from.col;
    let (xa, ga) = if right_of_from {
        (x_of(from.col) + W, from.col + 1)
    } else {
        (x_of(from.col), from.col)
    };
    let enter_left = to.col > from.col;
    let (xb, gb) = if enter_left {
        (x_of(to.col), to.col)
    } else {
        (x_of(to.col) + W, to.col + 1)
    };
    let street = if to.row > from.row {
        from.row + 1
    } else {
        from.row.max(to.row) + usize::from(to.row == from.row)
    };
    let y = gutter_y(street) + (lane as f64 - (LANES as f64 - 1.0) / 2.0) * 12.0;
    let mut points = vec![
        (xa, ya),
        (gutter_x(ga), ya),
        (gutter_x(ga), y),
        (gutter_x(gb), y),
        (gutter_x(gb), yb),
        (xb, yb),
    ];
    points.dedup();
    (points, ((gutter_x(ga) + gutter_x(gb)) / 2.0, y - 3.0))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The picture of `part` as (svg, css), or None for a table that is not kept.
pub fn diagram(reg: &Registry, part: &Part) -> Option<(String, String)> {
    let table = table(reg, part)?;
    let name = match part {
        Part::Pr => "pr",
        Part::Review => "review",
    };
    let (cols, rows) = places(part).iter().fold((0, 0), |(c, r), &(_, col, row)| {
        (c.max(col + 1), r.max(row + 1))
    });
    let (width, height) = (x_of(cols) - GX + MARGIN, y_of(rows) - GY + MARGIN);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" \
         role=\"img\" aria-label=\"A {name}'s states\"><defs><marker id=\"arr\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" \
         markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0L8 4L0 8z\" fill=\"#8a94a6\"/></marker></defs>"
    );
    let mut pairs: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    for row in table
        .rows
        .iter()
        .filter(|row| row.from.is_some_and(|from| from != row.to))
    {
        let from = row.from.unwrap_or_default();
        match pairs
            .iter_mut()
            .find(|(a, b, _)| *a == from && *b == row.to)
        {
            Some((_, _, events)) => events.push(row.event),
            None => pairs.push((from, row.to, vec![row.event])),
        }
    }
    let mut lanes = vec![0usize; rows + 1];
    for (from, to, events) in &pairs {
        let (Some(a), Some(b)) = (place(part, from), place(part, to)) else {
            continue;
        };
        let leaving: Vec<_> = pairs.iter().filter(|p| p.0 == *from).collect();
        let entering: Vec<_> = pairs.iter().filter(|p| p.1 == *to).collect();
        let out = (
            leaving.iter().position(|p| p.1 == *to).unwrap_or(0),
            leaving.len(),
        );
        let into = (
            entering.iter().position(|p| p.0 == *from).unwrap_or(0),
            entering.len(),
        );
        let street = if b.row > a.row {
            a.row + 1
        } else {
            a.row.max(b.row) + usize::from(a.row == b.row)
        };
        let lane = lanes[street.min(rows)] % LANES;
        lanes[street.min(rows)] += 1;
        let (points, (mx, my)) = route(&a, &b, out, into, lane);
        let mut d = String::new();
        for (i, (x, y)) in points.iter().enumerate() {
            let _ = write!(d, "{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" });
        }
        let words = events
            .iter()
            .map(|event| event.replace('_', " "))
            .collect::<Vec<_>>()
            .join(", ");
        let (wa, wb) = (
            table.state(from).map_or(*from, |s| s.word),
            table.state(to).map_or(*to, |s| s.word),
        );
        let _ = write!(
            svg,
            "<path class=\"e\" data-part=\"{name}\" data-moves=\"{}&gt;{}\" data-from=\"{from}\" data-to=\"{to}\" d=\"{d}\"/>\
             <text class=\"lbl\" x=\"{mx:.1}\" y=\"{my:.1}\" data-w=\"{:.1}\">{}</text>",
            escape(wa), escape(wb), words.len() as f64 * CHAR, escape(&words)
        );
    }
    for state in &table.states {
        let Some(at) = place(part, state.id) else {
            continue;
        };
        let (x, y) = (x_of(at.col), y_of(at.row));
        let _ = write!(
            svg,
            "<g class=\"b {}\" data-state=\"{name}:{}\" data-id=\"{}\"><rect x=\"{x}\" y=\"{y}\" width=\"{W}\" height=\"{H}\"/>\
             <text x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text><text class=\"o\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text></g>",
            css_class(kind(state.owner)), escape(state.word), state.id,
            x + W / 2.0, y + 19.0, escape(state.word), x + W / 2.0, y + 35.0, state.owner.word()
        );
    }
    svg.push_str("</svg>");
    Some((svg, CSS.to_string()))
}

fn css_class(kind: &str) -> &'static str {
    match kind {
        "session" => "ses",
        "app" => "code",
        "you" => "you",
        "github" => "hold",
        _ => "stop",
    }
}
