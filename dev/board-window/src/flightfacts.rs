use crate::cards::{part, Head};
use crate::cells::Cells;
use crate::parts::quiet;
use crate::read::Lane;
use crate::reader::items::{Priority, Size};
use crate::reader::parts::{head_of, same_item};
use crate::reader::queue::QueueRow;
use crate::theme::TEXT3;
use crate::Board;
use eframe::egui::Ui;
use egui_commonmark::CommonMarkViewer;

#[derive(Debug, PartialEq)]
pub struct Facts {
    pub priority: Priority,
    pub size: String,
    pub kind: String,
    pub takes: String,
}

pub struct FlightFacts;

impl FlightFacts {
    pub fn queue_row<'a>(l: &'a Lane, item: &str) -> Option<&'a QueueRow> {
        let said = Self::head_said(item);
        l.queue
            .rows
            .iter()
            .find(|x| same_item(item, &x.title) || said == head_of(&x.title))
    }

    fn head_said(item: &str) -> &str {
        let numbered =
            |(at, _): &(usize, &str)| item[at + 7..].starts_with(|c: char| c.is_ascii_digit());
        item.match_indices(", part ")
            .filter(numbered)
            .last()
            .map_or(item, |(at, _)| &item[..at])
    }

    pub fn of(x: &QueueRow) -> Facts {
        Facts {
            priority: x.priority,
            size: x.size.map_or("–", Size::word).to_string(),
            kind: x.kind.as_ref().map_or("", |k| k.word()).to_string(),
            takes: x.takes(),
        }
    }

    pub fn text_key(lane: &str, id: &str) -> String {
        format!("{lane} IN FLIGHT TEXT {id}")
    }

    pub fn shut_at_first_sight(b: &mut Board, key: &str) {
        if b.later_seen.insert(key.to_string()) && !b.touched.contains_key(key) {
            b.folded.insert(key.to_string());
        }
    }

    pub fn takes(ui: &mut Ui, x: &QueueRow) {
        quiet(ui, x.takes(), TEXT3);
    }

    pub fn text(ui: &mut Ui, b: &mut Board, lane: &str, x: &QueueRow) {
        if x.md.is_empty() {
            return;
        }
        let key = Self::text_key(lane, &x.id);
        Self::shut_at_first_sight(b, &key);
        part(
            ui,
            b,
            true,
            Head::new(&key, "Text"),
            |_, _| {},
            |ui, b| {
                ui.style_mut().wrap_mode = Some(eframe::egui::TextWrapMode::Wrap);
                CommonMarkViewer::new().show(ui, &mut b.marks, &Cells::line_breaks(&x.md));
            },
        );
    }
}
