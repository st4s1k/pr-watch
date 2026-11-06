//! The review pass's picture: its four boxes in a row, each move an arrow through the streets between the boxes (the
//! gutters between columns and between rows), so no arrow and no words cross a box. It has the look of the others
//! (`draw::rules`) and no hand-placed layout, which four boxes do not need.
use std::fmt::Write;

use prw_core::html::escape;
use prw_core::table::TableDef;

use super::draw::class;

const W: f64 = 150.0;
const H: f64 = 44.0;
const GX: f64 = 110.0;
const GY: f64 = 80.0;
const MARGIN: f64 = 40.0;
const LANES: usize = 4;

/// (state id, column, row).
const PLACES: &[(&str, usize, usize)] = &[
    ("queued", 0, 0),
    ("running", 1, 0),
    ("paused", 2, 0),
    ("ended", 3, 0),
];

struct Spot {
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

fn spot(id: &str) -> Option<Spot> {
    PLACES
        .iter()
        .find(|(name, _, _)| *name == id)
        .map(|&(_, col, row)| Spot { col, row })
}

/// The street an arrow from one row to another runs along.
fn street(from: &Spot, to: &Spot) -> usize {
    if to.row > from.row {
        from.row + 1
    } else {
        from.row.max(to.row) + usize::from(to.row == from.row)
    }
}

/// The points of the arrow from a box to a box, along the streets, and where the words go: on the street, over the
/// middle of the run along it. `out` and `into`: which of the arrows at each end this one is, of how many (so they
/// leave and enter at different heights).
fn route(
    from: &Spot,
    to: &Spot,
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
    let (xa, ga) = if to.col >= from.col {
        (x_of(from.col) + W, from.col + 1)
    } else {
        (x_of(from.col), from.col)
    };
    let (xb, gb) = if to.col > from.col {
        (x_of(to.col), to.col)
    } else {
        (x_of(to.col) + W, to.col + 1)
    };
    let y = gutter_y(street(from, to)) + (lane as f64 - (LANES as f64 - 1.0) / 2.0) * 12.0;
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

/// The drawn moves, one per pair of states, with every event between them.
fn pairs(table: &TableDef) -> Vec<(&'static str, &'static str, Vec<&'static str>)> {
    let mut pairs: Vec<(&str, &str, Vec<&str>)> = Vec::new();
    for row in table
        .rows
        .iter()
        .filter(|row| row.drawn && row.from.is_some_and(|from| from != row.to))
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
    pairs
}

/// The picture of the pass table.
pub fn diagram(table: &TableDef) -> String {
    let (cols, rows) = PLACES.iter().fold((0, 0), |(c, r), &(_, col, row)| {
        (c.max(col + 1), r.max(row + 1))
    });
    let (width, height) = (x_of(cols) - GX + MARGIN, y_of(rows) - GY + MARGIN);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" height=\"{height}\" \
         role=\"img\" aria-label=\"A review's states\"><defs><marker id=\"a\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" \
         markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\"><path class=\"ah\" d=\"M0 0 L10 5 L0 10 z\"/></marker></defs>\
         <rect class=\"bg\" width=\"{width}\" height=\"{height}\"/>"
    );
    let pairs = pairs(table);
    let mut lanes = vec![0usize; rows + 1];
    for (from, to, events) in &pairs {
        let (Some(a), Some(b)) = (spot(from), spot(to)) else {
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
        let lane = lanes[street(&a, &b).min(rows)] % LANES;
        lanes[street(&a, &b).min(rows)] += 1;
        let (points, (mx, my)) = route(&a, &b, out, into, lane);
        let path: Vec<String> = points
            .iter()
            .map(|(x, y)| format!("{x:.1} {y:.1}"))
            .collect();
        let words = events
            .iter()
            .map(|event| event.replace('_', " "))
            .collect::<Vec<_>>()
            .join(", ");
        let word = |id: &'static str| table.state(id).map_or(id, |state| state.word);
        let _ = write!(
            svg,
            "<path class=\"e\" d=\"M{}\" marker-end=\"url(#a)\" data-part=\"review\" data-moves=\"{}&gt;{}\"/>\
             <text class=\"lbl\" x=\"{mx:.1}\" y=\"{my:.1}\" text-anchor=\"middle\">{}</text>",
            path.join(" L"), escape(word(from)), escape(word(to)), escape(&words)
        );
    }
    for state in &table.states {
        let Some(at) = spot(state.id) else {
            continue;
        };
        let (x, y) = (x_of(at.col), y_of(at.row));
        let _ = write!(
            svg,
            "<g class=\"b {}\" data-state=\"review:{}\" data-id=\"{}\"><rect x=\"{x}\" y=\"{y}\" width=\"{W}\" height=\"{H}\" rx=\"10\"/>\
             <text class=\"t\" x=\"{}\" y=\"{}\">{}</text><text class=\"s o\" x=\"{}\" y=\"{}\">{}</text></g>",
            class(state.owner), escape(state.word), state.id, x + 12.0, y + 19.0, escape(state.word), x + 12.0, y + 35.0,
            state.owner.word()
        );
    }
    svg.push_str("</svg>");
    svg
}
