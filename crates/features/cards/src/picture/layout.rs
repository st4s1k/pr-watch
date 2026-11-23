//! Where a table is drawn: a place for each state, the groups several states share, a start dot for a move from no
//! state, a route for an arrow that a straight line would draw across a box. Nothing is laid out by itself: `check`
//! lists what a layout gets wrong, so it is corrected by hand and tested. A state added to a table needs its place here.

use std::fmt::Write;

use prw_core::html::Html;
use prw_core::table::{Owner, StateDef, TableDef};
use serde_json::{json, Value};

use super::geometry::{first_note, num, Pt, Rect};
use crate::map::kind;

/// A state's box: its place, and the extra lines under the owner. `owner`: the owner's words where the table's own
/// would not say it; `end`: a state that ends something (a ring inside); `dashed`: a state nothing moves into.
#[derive(Clone, Copy)]
pub struct Place {
    pub id: &'static str,
    pub rect: Rect,
    pub owner: Option<&'static str>,
    pub notes: &'static [&'static str],
    pub end: bool,
    pub dashed: bool,
}

pub const fn place(id: &'static str, x: f64, y: f64, w: f64, h: f64) -> Place {
    Place {
        id,
        rect: (x, y, w, h),
        owner: None,
        notes: &[],
        end: false,
        dashed: false,
    }
}

impl Place {
    /// The line under a box's title: the layout's own words, else the state's owner; none for a state nobody holds.
    pub fn owner_line(&self, state: &StateDef) -> Option<String> {
        self.owner
            .map(str::to_string)
            .or_else(|| (state.owner != Owner::Nobody).then(|| state.owner.word()))
    }

    /// The state's box as SVG, with its title, owner line and notes, onto `out`; nothing for a state the table lacks.
    pub fn draw(&self, out: &mut String, part: &str, table: &TableDef) {
        let Some(state) = table.state(self.id) else {
            return;
        };
        let (x, y, w, h) = self.rect;
        let owner = self.owner_line(state);
        let name = Html::escape(state.word);
        let mut classes = format!("b {}", class(state.owner));
        if self.dashed {
            classes.push_str(" dashed");
        }
        if self.end {
            classes.push_str(" end");
        }
        let _ = write!(
            out,
            "<g class=\"{classes}\" data-state=\"{part}:{name}\" data-id=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\"/>",
            state.id, num(x), num(y), num(w), num(h)
        );
        if self.end {
            let _ = write!(
                out,
                "<rect class=\"inner\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\"/>",
                num(x + 4.0),
                num(y + 4.0),
                num(w - 8.0),
                num(h - 8.0)
            );
        }
        let _ = write!(
            out,
            "<text class=\"t\" x=\"{}\" y=\"{}\">{name}</text>",
            num(x + 12.0),
            num(y + 23.0)
        );
        if let Some(owner) = &owner {
            let _ = write!(
                out,
                "<text class=\"s o\" x=\"{}\" y=\"{}\">{}</text>",
                num(x + 12.0),
                num(y + 42.0),
                Html::escape(owner)
            );
        }
        for (number, note) in self.notes.iter().enumerate() {
            let at = y + first_note(owner.is_some()) + 16.0 * number as f64;
            let _ = write!(
                out,
                "<text class=\"s\" x=\"{}\" y=\"{}\">{}</text>",
                num(x + 12.0),
                num(at),
                Html::escape(note)
            );
        }
        out.push_str("</g>");
    }

    /// The state's box as data for the native window: where it stands, its words and the kind of its owner; none for a
    /// state the table lacks. `id` is the page's `data-state`, `part:word`.
    pub fn scene(&self, part: &str, table: &TableDef) -> Option<Value> {
        let state = table.state(self.id)?;
        let (x, y, w, h) = self.rect;
        Some(json!({
            "id": format!("{part}:{}", state.word), "x": x, "y": y, "w": w, "h": h, "title": state.word,
            "owner": self.owner_line(state), "notes": self.notes, "kind": kind(state.owner),
            "dashed": self.dashed, "end": self.end,
        }))
    }

    pub const fn owner(self, words: &'static str) -> Place {
        Place {
            owner: Some(words),
            ..self
        }
    }

    pub const fn notes(self, notes: &'static [&'static str]) -> Place {
        Place { notes, ..self }
    }

    pub const fn end(self) -> Place {
        Place { end: true, ..self }
    }

    pub const fn dashed(self) -> Place {
        Place {
            dashed: true,
            ..self
        }
    }
}

/// States drawn together in a dashed frame with a name over it. A move that all its members make to one state is one
/// arrow from the group; with `out`, so is one that one state takes from all of them.
pub struct Group {
    pub name: &'static str,
    pub rect: Rect,
    pub members: &'static [&'static str],
    pub out: bool,
}

/// An arrow's points, where a straight line would cross a box; `from` and `to` are a state or a group.
pub struct Route {
    pub from: &'static str,
    pub to: &'static str,
    pub points: &'static [Pt],
}

/// The side an arrow's words go to where the usual one has no room: +1 right of a vertical arrow, below a horizontal
/// one; -1 left of it, above it.
pub struct Side {
    pub from: &'static str,
    pub to: &'static str,
    pub sign: i32,
}

/// The words of an arrow, where the event's own would not fit or say more than the boxes do; empty: none.
pub struct Say {
    pub from: &'static str,
    pub to: &'static str,
    pub words: &'static str,
}

/// A move between a state and a state of a group, drawn to or from the group's frame: it comes back to where the PR
/// was, or to its first state. `from`, `to` (one of them a state of the group) and the group's name.
pub struct Land {
    pub from: &'static str,
    pub to: &'static str,
    pub group: &'static str,
}

pub struct Layout {
    pub boxes: &'static [Place],
    pub groups: &'static [Group],
    /// The dot of the move into a state from no state.
    pub starts: &'static [(&'static str, Pt)],
    pub routes: &'static [Route],
    pub sides: &'static [Side],
    pub lands: &'static [Land],
    pub says: &'static [Say],
    /// The part of the surface the picture shows.
    pub view: Rect,
}

impl Layout {
    pub fn rect_of(&self, name: &str) -> Option<Rect> {
        self.groups
            .iter()
            .find(|group| group.name == name)
            .map(|group| group.rect)
            .or_else(|| {
                self.boxes
                    .iter()
                    .find(|one| one.id == name)
                    .map(|one| one.rect)
            })
    }

    /// The group whose frame the move from `from` to `to` is drawn to, if it is drawn to one.
    pub fn landing(&self, from: &str, to: &str) -> Option<&'static str> {
        self.lands
            .iter()
            .find(|land| land.from == from && land.to == to)
            .map(|land| land.group)
    }

    pub fn in_group(&self, group: &str, state: &str) -> bool {
        self.groups
            .iter()
            .any(|one| one.name == group && one.members.contains(&state))
    }

    pub fn say(&self, from: &str, to: &str) -> Option<&'static str> {
        self.says
            .iter()
            .find(|say| say.from == from && say.to == to)
            .map(|say| say.words)
    }

    pub fn route(&self, from: &str, to: &str) -> Option<&'static [Pt]> {
        self.routes
            .iter()
            .find(|route| route.from == from && route.to == to)
            .map(|route| route.points)
    }

    pub fn side(&self, from: &str, to: &str) -> Option<i32> {
        self.sides
            .iter()
            .find(|side| side.from == from && side.to == to)
            .map(|side| side.sign)
    }

    pub fn start(&self, to: &str) -> Option<Pt> {
        self.starts
            .iter()
            .find(|(state, _)| *state == to)
            .map(|(_, at)| *at)
    }
}

/// An owner's colour class.
fn class(owner: Owner) -> &'static str {
    match kind(owner) {
        "session" => "ses",
        "app" => "code",
        "you" => "you",
        "github" => "hold",
        _ => "stop",
    }
}
