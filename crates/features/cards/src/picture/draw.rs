//! A table's picture as one SVG: each state a rounded box coloured by its owner, each move an arrow with its words.
//! The picture holds no colour of its own: its class names are coloured by `rules`, under the page's `.smap svg`,
//! with the page's theme.
use std::fmt::Write;

use prw_core::html::escape;
use prw_core::table::{Owner, TableDef};

use super::arrows::Arrow;
use super::geometry::{Label, LINE};
use super::layout::Place;
use super::map::Map;
use crate::map::kind;

/// Where the page puts the picture.
const SCOPE: &str = ".smap svg";

/// The class rules, with no colour of their own: every colour is a variable the page sets (ui/statemap/mapdiagram.css).
const RULES: &str = ".bg { fill: var(--surface); }
.b rect { stroke-width: 1.5; }
.ses rect { fill: var(--accent-soft); stroke: var(--accent); }
.code rect { fill: var(--code-soft); stroke: var(--code); }
.you rect { fill: var(--you-soft); stroke: var(--you); }
.hold rect { fill: var(--hold-soft); stroke: var(--hold); stroke-dasharray: 5 4; }
.stop rect { fill: var(--stop-soft); stroke: var(--stop); }
.dashed rect { stroke-dasharray: 5 4; }
.end rect.inner { fill: none; stroke: var(--accent); }
.grp { fill: var(--group); stroke: var(--line); stroke-width: 1.2; stroke-dasharray: 3 4; }
.gl { font: 600 13px \"Ubuntu Sans\", \"Segoe UI\", system-ui, sans-serif; fill: var(--muted); }
.t { font: 600 15px \"Ubuntu Sans\", \"Segoe UI\", system-ui, sans-serif; fill: var(--fg); }
.s { font: 11.5px \"Noto Sans\", system-ui, -apple-system, sans-serif; fill: var(--muted); }
.o { font-weight: 500; fill: var(--fg); }
.lbl { font: 11.5px \"Noto Sans\", system-ui, -apple-system, sans-serif; fill: var(--fg); }
.e { fill: none; stroke: var(--line); stroke-width: 1.6; }
.ah, .dot { fill: var(--line); }
";

/// The class rules, each selector under the page's `.smap svg`.
pub fn rules() -> String {
    RULES
        .lines()
        .map(|line| {
            let (selectors, body) = line.split_once(" {").unwrap_or((line, ""));
            let scoped: Vec<String> = selectors
                .split(',')
                .map(|one| format!("{SCOPE} {}", one.trim()))
                .collect();
            format!("{} {{{body}", scoped.join(", "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// An owner's colour class.
pub fn class(owner: Owner) -> &'static str {
    match kind(owner) {
        "session" => "ses",
        "app" => "code",
        "you" => "you",
        "github" => "hold",
        _ => "stop",
    }
}

/// A number as short as it can be: one decimal, none when whole.
fn num(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_string()
}

/// The baseline of a box's first note: under the owner line, or where that line would be with none.
pub fn first_note(owner_line: bool) -> f64 {
    if owner_line {
        58.0
    } else {
        42.0
    }
}

fn draw_box(out: &mut String, part: &str, table: &TableDef, one: &Place) {
    let Some(state) = table.state(one.id) else {
        return;
    };
    let (x, y, w, h) = one.rect;
    let owner = (state.owner != Owner::Nobody).then(|| state.owner.word());
    let name = escape(state.word);
    let mut classes = format!("b {}", class(state.owner));
    if one.dashed {
        classes.push_str(" dashed");
    }
    if one.end {
        classes.push_str(" end");
    }
    let _ = write!(
        out,
        "<g class=\"{classes}\" data-state=\"{part}:{name}\" data-id=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\"/>",
        state.id, num(x), num(y), num(w), num(h)
    );
    if one.end {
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
            escape(owner)
        );
    }
    for (number, note) in one.notes.iter().enumerate() {
        let at = y + first_note(owner.is_some()) + 16.0 * number as f64;
        let _ = write!(
            out,
            "<text class=\"s\" x=\"{}\" y=\"{}\">{}</text>",
            num(x + 12.0),
            num(at),
            escape(note)
        );
    }
    out.push_str("</g>");
}

fn draw_words(out: &mut String, label: &Label) {
    let (x, y) = label.at;
    let turn = if label.rotated {
        format!(" transform=\"rotate(90 {} {})\"", num(x), num(y))
    } else {
        String::new()
    };
    let _ = write!(
        out,
        "<text class=\"lbl\" x=\"{}\" y=\"{}\" text-anchor=\"{}\"{turn}>",
        num(x),
        num(y),
        label.anchor
    );
    for (number, line) in label.lines.iter().enumerate() {
        let dy = if number == 0 { 0.0 } else { LINE };
        let _ = write!(
            out,
            "<tspan x=\"{}\" dy=\"{}\">{}</tspan>",
            num(x),
            num(dy),
            escape(line)
        );
    }
    out.push_str("</text>");
}

fn draw_arrow(out: &mut String, part: &str, table: &TableDef, arrow: &Arrow) {
    let path: Vec<String> = arrow
        .points
        .iter()
        .map(|(x, y)| format!("{} {}", num(*x), num(*y)))
        .collect();
    let word = |id: &str| {
        table
            .state(id)
            .map_or(id.to_string(), |state| state.word.to_string())
    };
    let moves: Vec<String> = arrow
        .covers
        .iter()
        .map(|(from, to)| {
            format!(
                "{}&gt;{}",
                from.map(word).map(|w| escape(&w)).unwrap_or_default(),
                escape(&word(to))
            )
        })
        .collect();
    let _ = write!(
        out,
        "<path class=\"e\" d=\"M{}\" marker-end=\"url(#a)\" data-part=\"{part}\" data-from=\"{}\" data-to=\"{}\" data-moves=\"{}\"/>",
        path.join(" L"),
        arrow.ends.0.unwrap_or_default(),
        arrow.ends.1,
        moves.join(";")
    );
    if let Some(label) = &arrow.label {
        draw_words(out, label);
    }
}

impl Map<'_> {
    /// The picture of the table at the layout's places.
    pub fn svg(&self) -> String {
        let (left, top, width, height) = self.layout.view;
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\" role=\"img\" aria-label=\"{}\">\
             <defs><marker id=\"a\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" \
             orient=\"auto-start-reverse\"><path class=\"ah\" d=\"M0 0 L10 5 L0 10 z\"/></marker></defs>\
             <rect class=\"bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
            num(left), num(top), num(width), num(height), num(width), num(height), escape(self.title),
            num(left), num(top), num(width), num(height)
        );
        for group in self.layout.groups {
            let (x, y, w, h) = group.rect;
            let _ = write!(
                out,
                "<rect class=\"grp\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"14\"/><text class=\"gl\" x=\"{}\" y=\"{}\">{}</text>",
                num(x), num(y), num(w), num(h), num(x), num(y - 8.0), escape(group.name)
            );
        }
        for (_, (x, y)) in self.layout.starts {
            let _ = write!(
                out,
                "<circle class=\"dot\" cx=\"{}\" cy=\"{}\" r=\"5\"/>",
                num(*x),
                num(*y)
            );
        }
        for arrow in self.arrows.iter() {
            draw_arrow(&mut out, self.part, self.table, arrow);
        }
        for one in self.layout.boxes {
            draw_box(&mut out, self.part, self.table, one);
        }
        out.push_str("</svg>");
        out
    }
}
