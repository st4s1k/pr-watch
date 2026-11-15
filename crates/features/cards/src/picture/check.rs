//! What a hand-made layout gets wrong, as `Fault`s, so a test can fail on it: a state with no box, a start dot no move
//! needs, a text wider than its box, notes taller than it, a member outside its group, a route or side naming no arrow,
//! a route that does not start and end at its boxes, an arrow on a slant, an arrow through a box, two arrows on one line, words over a box,
//! an arrow or other words, a group arrow whose moves have different words, and a drawn move with no arrow.
use super::arrows::{moves, Arrow};
use super::geometry::{first_note, label_box, Pt, Rect, CHAR};
use super::map::Map;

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

/// One thing a layout gets wrong; its `Display` is the words for the test's message.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    NoPlace(String),
    WiderThanBox {
        line: String,
        state: String,
    },
    NotesTaller(String),
    StartWithNoMove(String),
    OutsideGroup {
        member: String,
        group: String,
    },
    RouteWithNoArrow {
        from: String,
        to: String,
    },
    RouteMisses {
        from: String,
        to: String,
        end: String,
    },
    SideWithNoArrow {
        from: String,
        to: String,
    },
    OneLine {
        a: Move,
        b: Move,
    },
    RunsThrough {
        arrow: Move,
        state: String,
    },
    WordsOverBox {
        words: String,
        arrow: Move,
        state: String,
    },
    WordsOverArrow {
        words: String,
        arrow: Move,
    },
    WordsOverWords {
        a: Move,
        b: Move,
    },
    Slant(Move),
    DifferentWords(Move),
    NoArrow(Move),
}

/// A move's ends, for a fault's words.
#[derive(Clone, Debug, PartialEq)]
pub struct Move(String, String);

impl Move {
    fn of(arrow: &Arrow) -> Move {
        Move(name(arrow.ends.0).to_string(), arrow.ends.1.to_string())
    }
}

impl std::fmt::Display for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} to {}", self.0, self.1)
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fault::NoPlace(id) => write!(f, "{id} has no place"),
            Fault::WiderThanBox { line, state } => {
                write!(f, "'{line}' is wider than the box of {state}")
            }
            Fault::NotesTaller(id) => write!(f, "the notes of {id} are taller than its box"),
            Fault::StartWithNoMove(id) => write!(
                f,
                "a start dot for {id}, which no move from no state enters"
            ),
            Fault::OutsideGroup { member, group } => {
                write!(f, "{member} is not inside its group {group}")
            }
            Fault::RouteWithNoArrow { from, to } => {
                write!(f, "a route for {from} to {to}, which no arrow runs")
            }
            Fault::RouteMisses { from, to, end } => {
                write!(f, "the route {from} to {to} does not meet {end}")
            }
            Fault::SideWithNoArrow { from, to } => {
                write!(f, "a side for {from} to {to}, which no arrow runs")
            }
            Fault::OneLine { a, b } => write!(f, "the arrows {a} and {b} run on one line"),
            Fault::RunsThrough { arrow, state } => {
                write!(f, "the arrow {arrow} runs through {state}")
            }
            Fault::WordsOverBox {
                words,
                arrow,
                state,
            } => write!(f, "the words '{words}' of {arrow} run over {state}"),
            Fault::WordsOverArrow { words, arrow } => {
                write!(f, "the words '{words}' run over the arrow {arrow}")
            }
            Fault::WordsOverWords { a, b } => write!(f, "the words of {a} run over those of {b}"),
            Fault::Slant(arrow) => write!(f, "the arrow {arrow} runs on a slant"),
            Fault::DifferentWords(arrow) => {
                write!(f, "the moves of the arrow {arrow} have different words")
            }
            Fault::NoArrow(mv) => write!(f, "the move {mv} has no arrow"),
        }
    }
}

fn name(end: Option<&str>) -> &str {
    end.unwrap_or("no state")
}

/// A map's drawing, checked.
pub struct Check<'m, 'a>(pub &'m Map<'a>);

impl Check<'_, '_> {
    /// The faults of the drawing; [] for a drawing that is right.
    pub fn faults(&self) -> Vec<Fault> {
        [
            self.boxes(),
            self.routes(),
            self.arrows_and_words(),
            self.covered(),
            self.slanted(),
        ]
        .concat()
    }

    /// The arrows that run on a slant.
    fn slanted(&self) -> Vec<Fault> {
        self.0
            .arrows
            .iter()
            .filter(|arrow| slants(&arrow.points))
            .map(|arrow| Fault::Slant(Move::of(arrow)))
            .collect()
    }

    fn boxes(&self) -> Vec<Fault> {
        let (table, layout) = (self.0.table, self.0.layout);
        let mut faults = Vec::new();
        for state in &table.states {
            let Some(one) = layout.boxes.iter().find(|one| one.id == state.id) else {
                faults.push(Fault::NoPlace(state.id.to_string()));
                continue;
            };
            let owner = one.owner_line(state);
            let mut lines = vec![(state.word.to_string(), TITLE)];
            lines.extend(owner.iter().map(|words| (words.clone(), CHAR)));
            lines.extend(one.notes.iter().map(|note| (note.to_string(), CHAR)));
            faults.extend(
                lines
                    .iter()
                    .filter(|(line, width)| line.len() as f64 * width + 24.0 > one.rect.2)
                    .map(|(line, _)| Fault::WiderThanBox {
                        line: line.clone(),
                        state: state.id.to_string(),
                    }),
            );
            let last = first_note(owner.is_some()) + 16.0 * (one.notes.len() as f64 - 1.0) + 8.0;
            if !one.notes.is_empty() && last > one.rect.3 {
                faults.push(Fault::NotesTaller(state.id.to_string()));
            }
        }
        let starts: Vec<_> = moves(table)
            .into_iter()
            .filter(|(from, _, _)| from.is_none())
            .collect();
        let starts_in = |state: &str| starts.iter().any(|(_, to, _)| *to == state);
        for (state, _) in layout.starts {
            // a group's start is the one move into every member
            let group_starts = layout.groups.iter().any(|group| {
                group.name == *state && group.members.iter().all(|one| starts_in(one))
            });
            if !starts_in(state) && !group_starts {
                faults.push(Fault::StartWithNoMove(state.to_string()));
            }
        }
        for group in layout.groups {
            let frame = ltrb(group.rect);
            for member in group.members {
                let inside = layout.rect_of(member).map(ltrb).is_some_and(|rect| {
                    frame.0 <= rect.0 && rect.2 <= frame.2 && frame.1 <= rect.1 && rect.3 <= frame.3
                });
                if !inside {
                    faults.push(Fault::OutsideGroup {
                        member: member.to_string(),
                        group: group.name.to_string(),
                    });
                }
            }
        }
        faults
    }

    fn routes(&self) -> Vec<Fault> {
        let layout = self.0.layout;
        let has = |from: &str, to: &str| {
            self.0
                .arrows
                .iter()
                .any(|arrow| arrow.ends.0 == Some(from) && arrow.ends.1 == to)
        };
        let (own, mut faults) = (
            |from: &str, to: &str| (from.to_string(), to.to_string()),
            Vec::new(),
        );
        for route in layout.routes {
            let (from, to) = own(route.from, route.to);
            if !has(route.from, route.to) {
                faults.push(Fault::RouteWithNoArrow { from, to });
                continue;
            }
            for (point, end) in [
                (route.points[0], route.from),
                (route.points[route.points.len() - 1], route.to),
            ] {
                if !layout.rect_of(end).is_some_and(|rect| on_edge(point, rect)) {
                    faults.push(Fault::RouteMisses {
                        from: from.clone(),
                        to: to.clone(),
                        end: end.to_string(),
                    });
                }
            }
        }
        for side in layout.sides {
            if !has(side.from, side.to) {
                let (from, to) = own(side.from, side.to);
                faults.push(Fault::SideWithNoArrow { from, to });
            }
        }
        faults
    }

    fn arrows_and_words(&self) -> Vec<Fault> {
        let drawn = &self.0.arrows;
        let solid: Vec<(&str, Rect)> = self
            .0
            .layout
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
            let to = arrow.ends.1;
            for other in &drawn[number + 1..] {
                if same_line(&arrow.points, &other.points) {
                    faults.push(Fault::OneLine {
                        a: Move::of(arrow),
                        b: Move::of(other),
                    });
                }
            }
            for (id, rect) in &solid {
                if Some(*id) != arrow.ends.0 && *id != to && crosses(&arrow.points, *rect) {
                    faults.push(Fault::RunsThrough {
                        arrow: Move::of(arrow),
                        state: id.to_string(),
                    });
                }
            }
        }
        for (number, (arrow, rect)) in labels.iter().enumerate() {
            for (id, solid) in &solid {
                if meets(*rect, *solid) {
                    faults.push(Fault::WordsOverBox {
                        words: said(arrow),
                        arrow: Move::of(arrow),
                        state: id.to_string(),
                    });
                }
            }
            for other in drawn.iter().filter(|other| !std::ptr::eq(*other, *arrow)) {
                if crosses(&other.points, *rect) {
                    faults.push(Fault::WordsOverArrow {
                        words: said(arrow),
                        arrow: Move::of(other),
                    });
                }
            }
            for (other, rival) in &labels[number + 1..] {
                if meets(*rect, *rival) {
                    faults.push(Fault::WordsOverWords {
                        a: Move::of(arrow),
                        b: Move::of(other),
                    });
                }
            }
        }
        faults
    }

    /// The words of every move an arrow stands for are the same (unless the layout says which), and every drawn move
    /// has an arrow.
    fn covered(&self) -> Vec<Fault> {
        let all = moves(self.0.table);
        let mut faults = Vec::new();
        for arrow in self.0.arrows.iter() {
            let said: Vec<_> = arrow
                .covers
                .iter()
                .filter_map(|pair| all.iter().find(|m| (m.0, m.1) == *pair))
                .map(|m| &m.2)
                .collect();
            let chosen = arrow
                .ends
                .0
                .is_some_and(|from| self.0.layout.say(from, arrow.ends.1).is_some());
            if !chosen && said.windows(2).any(|two| two[0] != two[1]) {
                faults.push(Fault::DifferentWords(Move::of(arrow)));
            }
        }
        for (from, to, _) in &all {
            if !self
                .0
                .arrows
                .iter()
                .any(|arrow| arrow.covers.contains(&(*from, *to)))
            {
                faults.push(Fault::NoArrow(Move(
                    name(*from).to_string(),
                    to.to_string(),
                )));
            }
        }
        faults
    }
}
