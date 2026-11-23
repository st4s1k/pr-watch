//! A table's moves as arrows: each drawn move one arrow, a move that all of a group's states make (or take) one arrow
//! of the group, a move from no state a short arrow from a start dot.
use std::fmt::Write;

use prw_core::html::Html;
use prw_core::table::TableDef;

use super::geometry::{self, num, Label, Pt};
use super::layout::Layout;

/// A state, or None for "no state yet".
pub type End = Option<&'static str>;
type Pair = (End, &'static str);
/// An arrow before it is placed: its ends, the moves it covers and its words.
type Found = (End, &'static str, Vec<Pair>, String);

pub struct Arrow {
    pub ends: Pair,
    /// The moves the arrow stands for.
    pub covers: Vec<Pair>,
    pub points: Vec<Pt>,
    pub label: Option<Label>,
}

impl Arrow {
    /// The arrow as data for the native window: its points, its words and the moves it stands for, each `part:from>to`
    /// as the kept moves are named (a move from no state has an empty `from`).
    pub fn scene(&self, part: &str, table: &TableDef) -> serde_json::Value {
        let word = |id: &str| table.state(id).map_or(id, |state| state.word).to_string();
        let moves: Vec<String> = self
            .covers
            .iter()
            .map(|(from, to)| format!("{part}:{}>{}", from.map(word).unwrap_or_default(), word(to)))
            .collect();
        serde_json::json!({
            "points": self.points.iter().map(|(x, y)| [x, y]).collect::<Vec<_>>(), "moves": moves,
            "label": self.label.as_ref().map(Label::scene),
        })
    }

    /// The arrow as an SVG path onto `out`, with the moves it covers, and its words.
    pub fn draw(&self, out: &mut String, part: &str, table: &TableDef) {
        let path: Vec<String> = self
            .points
            .iter()
            .map(|(x, y)| format!("{} {}", num(*x), num(*y)))
            .collect();
        let word = |id: &str| {
            table
                .state(id)
                .map_or(id.to_string(), |state| state.word.to_string())
        };
        let moves: Vec<String> = self
            .covers
            .iter()
            .map(|(from, to)| {
                format!(
                    "{}&gt;{}",
                    from.map(word).map(|w| Html::escape(&w)).unwrap_or_default(),
                    Html::escape(&word(to))
                )
            })
            .collect();
        let _ = write!(
            out,
            "<path class=\"e\" d=\"M{}\" marker-end=\"url(#a)\" data-part=\"{part}\" data-from=\"{}\" data-to=\"{}\" data-moves=\"{}\"/>",
            path.join(" L"),
            self.ends.0.unwrap_or_default(),
            self.ends.1,
            moves.join(";")
        );
        if let Some(label) = &self.label {
            label.draw(out);
        }
    }
}

/// Each drawn move once, in the table's order: (from, to, its words). Two events between the same states are one move
/// with both words.
pub fn moves(table: &TableDef) -> Vec<(End, &'static str, String)> {
    let mut found: Vec<(End, &'static str, String)> = Vec::new();
    for row in table
        .rows
        .iter()
        .filter(|row| row.drawn && row.from != Some(row.to))
    {
        let words = row.event.replace('_', " ");
        let words = if table
            .state(row.to)
            .is_some_and(|to| to.word.to_lowercase() == words)
        {
            String::new() // the box it points at says it
        } else {
            words
        };
        match found
            .iter_mut()
            .find(|(from, to, _)| *from == row.from && *to == row.to)
        {
            Some((_, _, said)) => {
                if !said.is_empty() && !words.is_empty() {
                    said.push_str(", ");
                }
                said.push_str(&words);
            }
            None => found.push((row.from, row.to, words)),
        }
    }
    found
}

/// The ends a move is drawn between: a move that lands on a group is drawn to (or, from a member, out of) its frame.
fn landed(layout: &Layout, from: End, to: &'static str) -> Pair {
    let Some(state) = from else { return (from, to) };
    match layout.landing(state, to) {
        Some(group) if layout.in_group(group, state) => (Some(group), to),
        Some(group) => (from, group),
        None => (from, to),
    }
}

/// (from, to, the moves it covers, words): the moves that all the states of a group make to one state, or take from
/// one (a group with `out`), are one arrow from or to the group; a move from no state into every member is the
/// group's one start.
fn between(table: &TableDef, layout: &Layout) -> Vec<Found> {
    let all = moves(table);
    let said = |pair: &Pair| {
        all.iter()
            .find(|(from, to, _)| (*from, *to) == *pair)
            .map(|m| m.2.clone())
    };
    let mut done: Vec<Pair> = Vec::new();
    let mut found = Vec::new();
    for group in layout.groups {
        let others = std::iter::once(None).chain(table.states.iter().map(|state| Some(state.id)));
        for other in others.filter(|other| !other.is_some_and(|id| group.members.contains(&id))) {
            let into: Vec<Pair> = group
                .members
                .iter()
                .map(|member| (other, *member))
                .collect();
            let mut ways = vec![(into, (other, group.name))];
            if let (Some(id), true) = (other, group.out) {
                ways.push((
                    group
                        .members
                        .iter()
                        .map(|member| (Some(*member), id))
                        .collect(),
                    (Some(group.name), id),
                ));
            }
            for (pairs, ends) in ways {
                let words = said(&pairs[0]).unwrap_or_default();
                let chosen = ends
                    .0
                    .is_some_and(|from| layout.say(from, ends.1).is_some());
                if pairs.iter().all(|pair| {
                    !done.contains(pair) && said(pair).is_some_and(|one| chosen || one == words)
                }) {
                    done.extend(pairs.iter().copied());
                    found.push((ends.0, ends.1, pairs, words));
                }
            }
        }
    }
    fold_groups(layout, &mut found);
    for (from, to, words) in all
        .iter()
        .filter(|(from, to, _)| !done.contains(&(*from, *to)))
    {
        let ends = landed(layout, *from, to);
        match found.iter_mut().find(|(f, t, _, _)| (*f, *t) == ends) {
            Some((_, _, covers, _)) => covers.push((*from, *to)), // two moves to one frame: one arrow
            None => found.push((ends.0, ends.1, vec![(*from, *to)], words.clone())),
        }
    }
    found
}

/// A group's arrows to every member of another group, all with the same words, are one arrow to that group.
fn fold_groups(layout: &Layout, found: &mut Vec<Found>) {
    for from in layout.groups {
        for to in layout.groups.iter().filter(|to| to.name != from.name) {
            let mut at: Vec<usize> = to
                .members
                .iter()
                .filter_map(|member| {
                    found
                        .iter()
                        .position(|(f, t, _, _)| *f == Some(from.name) && t == member)
                })
                .collect();
            at.sort_unstable();
            let words = at.first().map(|first| found[*first].3.clone());
            if at.is_empty()
                || at.len() != to.members.len()
                || at.iter().any(|i| Some(&found[*i].3) != words.as_ref())
            {
                continue;
            }
            let covers: Vec<Pair> = at.iter().flat_map(|i| found[*i].2.clone()).collect();
            found[at[0]] = (Some(from.name), to.name, covers, words.unwrap_or_default());
            for i in at.iter().skip(1).rev() {
                found.remove(*i);
            }
        }
    }
}

/// Every arrow of a map.
pub struct Arrows(Vec<Arrow>);

impl std::ops::Deref for Arrows {
    type Target = [Arrow];

    fn deref(&self) -> &[Arrow] {
        &self.0
    }
}

impl Arrows {
    /// Every arrow of the table, as the layout places its ends; one whose end has no place is left out.
    pub fn from_config(table: &TableDef, layout: &Layout) -> Arrows {
        Arrows(arrows(table, layout))
    }
}

fn arrows(table: &TableDef, layout: &Layout) -> Vec<Arrow> {
    let found = between(table, layout);
    let ends: Vec<Pair> = found.iter().map(|(from, to, _, _)| (*from, *to)).collect();
    let mut drawn = Vec::new();
    for (from, to, covers, said) in found {
        let words = from
            .and_then(|from| layout.say(from, to))
            .map_or(said, str::to_string);
        let routed = from.and_then(|from| layout.route(from, to));
        let paired = from.is_some_and(|from| ends.contains(&(Some(to), from)));
        let mut sign = from.and_then(|from| layout.side(from, to));
        let points = match (routed, from) {
            (Some(points), _) => points.to_vec(),
            (None, None) => {
                let (Some(box_), Some(dot)) = (layout.rect_of(to), layout.start(to)) else {
                    continue;
                };
                let edge = geometry::clip(box_, geometry::center(box_), dot);
                vec![geometry::toward(dot, edge, 5.0), edge]
            }
            (None, Some(from)) => {
                let (Some(a), Some(b)) = (layout.rect_of(from), layout.rect_of(to)) else {
                    continue;
                };
                sign = sign.or(Some(geometry::side(a, b)));
                geometry::straight(a, b, sign.unwrap_or(1), paired)
            }
        };
        let labelled = (paired || from.is_some_and(|from| layout.side(from, to).is_some()))
            .then_some(sign)
            .flatten();
        let label = geometry::label(&points, &words, labelled, routed.is_some());
        drawn.push(Arrow {
            ends: (from, to),
            covers,
            points,
            label,
        });
    }
    drawn
}
