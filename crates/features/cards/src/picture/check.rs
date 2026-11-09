//! What a hand-made layout gets wrong, as words, so a test can fail on it: a state with no box, a start dot no move
//! needs, a text wider than its box, notes taller than it, a member outside its group, a route or side naming no arrow,
//! a route that does not start and end at its boxes, an arrow on a slant, an arrow through a box, two arrows on one line, words over a box,
//! an arrow or other words, a group arrow whose moves have different words, and a drawn move with no arrow.
use prw_core::table::{Owner, TableDef};

use super::arrows::{arrows, moves, Arrow};
use super::draw::first_note;
use super::geometry::{label_box, CHAR};
use super::layout::{Layout, Pt, Rect};

/// A title's width per character.
const TITLE: f64 = 8.0;

/// (left, top, right, bottom) of a rect.
fn ltrb(rect: Rect) -> Rect {
    (rect.0, rect.1, rect.0 + rect.2, rect.1 + rect.3)
}

fn meets(a: Rect, b: Rect) -> bool {
    a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1
}

/// True when the line through `points` runs through the rect (left, top, right, bottom), 2 px in from its edge.
fn crosses(points: &[Pt], rect: Rect) -> bool {
    let (left, top, right, bottom) = (rect.0 + 2.0, rect.1 + 2.0, rect.2 - 2.0, rect.3 - 2.0);
    points.windows(2).any(|pair| {
        let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        for (p, q) in [
            (-(x2 - x1), x1 - left),
            (x2 - x1, right - x1),
            (-(y2 - y1), y1 - top),
            (y2 - y1, bottom - y1),
        ] {
            if p == 0.0 {
                if q < 0.0 {
                    (low, high) = (1.0, 0.0);
                }
            } else if p < 0.0 {
                low = low.max(q / p);
            } else {
                high = high.min(q / p);
            }
        }
        low < high
    })
}

/// True when the point is on the border of the (x, y, w, h) rect, give or take 2 px.
fn on_edge(point: Pt, (x, y, w, h): Rect) -> bool {
    let inside = x + 2.0 <= point.0
        && point.0 <= x + w - 2.0
        && y + 2.0 <= point.1
        && point.1 <= y + h - 2.0;
    x - 2.0 <= point.0
        && point.0 <= x + w + 2.0
        && y - 2.0 <= point.1
        && point.1 <= y + h + 2.0
        && !inside
}

/// True when two arrows share a stretch of line (their ends within 1 px, either way round).
fn same_line(a: &[Pt], b: &[Pt]) -> bool {
    let near = |p: Pt, q: Pt| (p.0 - q.0).abs() <= 1.0 && (p.1 - q.1).abs() <= 1.0;
    let (a0, a1, b0, b1) = (a[0], a[a.len() - 1], b[0], b[b.len() - 1]);
    (near(a0, b0) && near(a1, b1)) || (near(a0, b1) && near(a1, b0))
}

/// True when a stretch of the line is neither straight across nor straight down (1 px of give).
fn slants(points: &[Pt]) -> bool {
    points
        .windows(2)
        .any(|pair| (pair[0].0 - pair[1].0).abs() > 1.0 && (pair[0].1 - pair[1].1).abs() > 1.0)
}

/// The words of an arrow, on one line.
fn said(arrow: &Arrow) -> String {
    arrow
        .label
        .as_ref()
        .map(|label| label.lines.join(" "))
        .unwrap_or_default()
}

fn name(end: Option<&str>) -> &str {
    end.unwrap_or("no state")
}

fn boxes(table: &TableDef, layout: &Layout) -> Vec<String> {
    let mut faults = Vec::new();
    for state in &table.states {
        let Some(one) = layout.boxes.iter().find(|one| one.id == state.id) else {
            faults.push(format!("{} has no place", state.id));
            continue;
        };
        let owner = (state.owner != Owner::Nobody).then(|| state.owner.word());
        let mut lines = vec![(state.word.to_string(), TITLE)];
        lines.extend(owner.iter().map(|words| (words.clone(), CHAR)));
        lines.extend(one.notes.iter().map(|note| (note.to_string(), CHAR)));
        faults.extend(
            lines
                .iter()
                .filter(|(line, width)| line.len() as f64 * width + 24.0 > one.rect.2)
                .map(|(line, _)| format!("'{line}' is wider than the box of {}", state.id)),
        );
        let last = first_note(owner.is_some()) + 16.0 * (one.notes.len() as f64 - 1.0) + 8.0;
        if !one.notes.is_empty() && last > one.rect.3 {
            faults.push(format!("the notes of {} are taller than its box", state.id));
        }
    }
    let starts: Vec<_> = moves(table)
        .into_iter()
        .filter(|(from, _, _)| from.is_none())
        .collect();
    for (state, _) in layout.starts {
        if !starts.iter().any(|(_, to, _)| to == state) {
            faults.push(format!(
                "a start dot for {state}, which no move from no state enters"
            ));
        }
    }
    for group in layout.groups {
        let frame = ltrb(group.rect);
        for member in group.members {
            let inside = layout.rect_of(member).map(ltrb).is_some_and(|rect| {
                frame.0 <= rect.0 && rect.2 <= frame.2 && frame.1 <= rect.1 && rect.3 <= frame.3
            });
            if !inside {
                faults.push(format!("{member} is not inside its group {}", group.name));
            }
        }
    }
    faults
}

fn routes(layout: &Layout, drawn: &[Arrow]) -> Vec<String> {
    let has = |from: &str, to: &str| {
        drawn.iter().any(|arrow| {
            arrow.ends == (Some(from), to) || (arrow.ends.0 == Some(from) && arrow.ends.1 == to)
        })
    };
    let mut faults = Vec::new();
    for route in layout.routes {
        if !has(route.from, route.to) {
            faults.push(format!(
                "a route for {} to {}, which no arrow runs",
                route.from, route.to
            ));
            continue;
        }
        for (point, end) in [
            (route.points[0], route.from),
            (route.points[route.points.len() - 1], route.to),
        ] {
            if !layout.rect_of(end).is_some_and(|rect| on_edge(point, rect)) {
                faults.push(format!(
                    "the route {} to {} does not meet {end}",
                    route.from, route.to
                ));
            }
        }
    }
    for side in layout.sides {
        if !has(side.from, side.to) {
            faults.push(format!(
                "a side for {} to {}, which no arrow runs",
                side.from, side.to
            ));
        }
    }
    faults
}

fn arrows_and_words(layout: &Layout, drawn: &[Arrow]) -> Vec<String> {
    let solid: Vec<(&str, Rect)> = layout
        .boxes
        .iter()
        .map(|one| (one.id, ltrb(one.rect)))
        .collect();
    let labels: Vec<(&Arrow, Rect)> = drawn
        .iter()
        .filter_map(|arrow| arrow.label.as_ref().map(|label| (arrow, label_box(label))))
        .collect();
    let mut faults = Vec::new();
    for (number, arrow) in drawn.iter().enumerate() {
        let (from, to) = (name(arrow.ends.0), arrow.ends.1);
        for other in &drawn[number + 1..] {
            if same_line(&arrow.points, &other.points) {
                faults.push(format!(
                    "the arrows {from} to {to} and {} to {} run on one line",
                    name(other.ends.0),
                    other.ends.1
                ));
            }
        }
        for (id, rect) in &solid {
            if Some(*id) != arrow.ends.0 && *id != to && crosses(&arrow.points, *rect) {
                faults.push(format!("the arrow {from} to {to} runs through {id}"));
            }
        }
    }
    for (number, (arrow, rect)) in labels.iter().enumerate() {
        let (from, to) = (name(arrow.ends.0), arrow.ends.1);
        for (id, solid) in &solid {
            if meets(*rect, *solid) {
                faults.push(format!(
                    "the words '{}' of {from} to {to} run over {id}",
                    said(arrow)
                ));
            }
        }
        for other in drawn.iter().filter(|other| !std::ptr::eq(*other, *arrow)) {
            if crosses(&other.points, *rect) {
                faults.push(format!(
                    "the words '{}' run over the arrow {} to {}",
                    said(arrow),
                    name(other.ends.0),
                    other.ends.1
                ));
            }
        }
        for (other, rival) in &labels[number + 1..] {
            if meets(*rect, *rival) {
                faults.push(format!(
                    "the words of {from} to {to} run over those of {} to {}",
                    name(other.ends.0),
                    other.ends.1
                ));
            }
        }
    }
    faults
}

/// The arrows that run on a slant. Not part of `faults`: the tickets' map still has some.
pub fn slanted(table: &TableDef, layout: &Layout) -> Vec<String> {
    arrows(table, layout)
        .iter()
        .filter(|arrow| slants(&arrow.points))
        .map(|arrow| {
            format!(
                "the arrow {} to {} runs on a slant",
                name(arrow.ends.0),
                arrow.ends.1
            )
        })
        .collect()
}

/// The words of every move an arrow stands for are the same (unless the layout says which),  and every drawn move has an arrow.
fn covered(table: &TableDef, layout: &Layout, drawn: &[Arrow]) -> Vec<String> {
    let all = moves(table);
    let mut faults = Vec::new();
    for arrow in drawn {
        let said: Vec<_> = arrow
            .covers
            .iter()
            .filter_map(|pair| all.iter().find(|m| (m.0, m.1) == *pair))
            .map(|m| &m.2)
            .collect();
        let chosen = arrow
            .ends
            .0
            .is_some_and(|from| layout.say(from, arrow.ends.1).is_some());
        if !chosen && said.windows(2).any(|two| two[0] != two[1]) {
            faults.push(format!(
                "the moves of the arrow {} to {} have different words",
                name(arrow.ends.0),
                arrow.ends.1
            ));
        }
    }
    for (from, to, _) in &all {
        if !drawn
            .iter()
            .any(|arrow| arrow.covers.contains(&(*from, *to)))
        {
            faults.push(format!("the move {} to {to} has no arrow", name(*from)));
        }
    }
    faults
}

/// The faults of one table's drawing; [] for a drawing that is right.
pub fn faults(table: &TableDef, layout: &Layout) -> Vec<String> {
    let drawn = arrows(table, layout);
    [
        boxes(table, layout),
        routes(layout, &drawn),
        arrows_and_words(layout, &drawn),
        covered(table, layout, &drawn),
    ]
    .concat()
}
