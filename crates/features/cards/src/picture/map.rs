use prw_core::table::TableDef;
use serde_json::{json, Value};

use super::arrows::Arrows;
use super::geometry::Rect;
use super::layout::Layout;

pub struct Map<'a> {
    pub(super) part: &'a str,
    pub(super) table: &'a TableDef,
    pub(super) layout: &'a Layout,
    pub(super) arrows: Arrows,
}

impl<'a> Map<'a> {
    pub fn from_config(part: &'a str, table: &'a TableDef, layout: &'a Layout) -> Self {
        Map {
            part,
            table,
            layout,
            arrows: Arrows::from_config(table, layout),
        }
    }

    pub fn scene(&self) -> Value {
        let Rect {
            x: left,
            y: top,
            w: width,
            h: height,
        } = self.layout.view;
        let groups: Vec<Value> = self
            .layout
            .groups
            .iter()
            .map(|group| {
                let Rect { x, y, w, h } = group.rect;
                json!({"name": group.name, "x": x, "y": y, "w": w, "h": h})
            })
            .collect();
        let starts: Vec<Value> = self
            .layout
            .starts
            .iter()
            .map(|(_, at)| json!([at.x, at.y]))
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
}
