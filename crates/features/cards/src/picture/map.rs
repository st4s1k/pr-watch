//! A table's map: its states at a layout's places and its arrows, drawn (`svg`) and, in tests, checked (`Check`). The
//! picture is one SVG: each state a rounded box coloured by its owner, each move an arrow with its words. It holds no
//! colour of its own: its class names are coloured by `rules`, under the page's `.smap svg`, with the page's theme.
use std::fmt::Write;

use prw_core::html::Html;
use prw_core::table::TableDef;
use serde_json::{json, Value};

use super::arrows::Arrows;
use super::geometry::num;
use super::layout::Layout;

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

pub struct Map<'a> {
    /// The page's name for the picture (`data-state="pr:Fixing"`).
    pub(super) part: &'a str,
    /// The words for a screen reader.
    pub(super) title: &'a str,
    pub(super) table: &'a TableDef,
    pub(super) layout: &'a Layout,
    pub(super) arrows: Arrows,
}

impl<'a> Map<'a> {
    pub fn from_config(
        part: &'a str,
        title: &'a str,
        table: &'a TableDef,
        layout: &'a Layout,
    ) -> Self {
        Map {
            part,
            title,
            table,
            layout,
            arrows: Arrows::from_config(table, layout),
        }
    }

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

    /// The picture as data for the native window, which draws it itself: {"part", "view": [x, y, w, h], "groups":
    /// [{"name", x, y, w, h}], "starts": [[x, y]], "boxes", "arrows"}.
    pub fn scene(&self) -> Value {
        let (left, top, width, height) = self.layout.view;
        let groups: Vec<Value> = self
            .layout
            .groups
            .iter()
            .map(|group| {
                let (x, y, w, h) = group.rect;
                json!({"name": group.name, "x": x, "y": y, "w": w, "h": h})
            })
            .collect();
        let starts: Vec<Value> = self
            .layout
            .starts
            .iter()
            .map(|(_, (x, y))| json!([x, y]))
            .collect();
        let boxes: Vec<Value> = self
            .layout
            .boxes
            .iter()
            .filter_map(|one| one.scene(self.part, self.table))
            .collect();
        let arrows: Vec<Value> = self
            .arrows
            .iter()
            .map(|one| one.scene(self.part, self.table))
            .collect();
        json!({"part": self.part, "view": [left, top, width, height], "groups": groups, "starts": starts,
            "boxes": boxes, "arrows": arrows})
    }

    /// The picture of the table at the layout's places.
    pub fn svg(&self) -> String {
        let (left, top, width, height) = self.layout.view;
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\" role=\"img\" aria-label=\"{}\">\
             <defs><marker id=\"a\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" \
             orient=\"auto-start-reverse\"><path class=\"ah\" d=\"M0 0 L10 5 L0 10 z\"/></marker></defs>\
             <rect class=\"bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
            num(left), num(top), num(width), num(height), num(width), num(height), Html::escape(self.title),
            num(left), num(top), num(width), num(height)
        );
        for group in self.layout.groups {
            let (x, y, w, h) = group.rect;
            let _ = write!(
                out,
                "<rect class=\"grp\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"14\"/><text class=\"gl\" x=\"{}\" y=\"{}\">{}</text>",
                num(x), num(y), num(w), num(h), num(x), num(y - 8.0), Html::escape(group.name)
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
            arrow.draw(&mut out, self.part, self.table);
        }
        for one in self.layout.boxes {
            one.draw(&mut out, self.part, self.table);
        }
        out.push_str("</svg>");
        out
    }
}
