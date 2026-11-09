//! A table's map: its states at a layout's places and its arrows, drawn (`svg`) and, in tests, checked (`faults`).
use prw_core::table::TableDef;

use super::arrows::Arrows;
use super::layout::Layout;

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
}
