use crate::cards::{part, Head};
use crate::markdown::Markdown;
use crate::reader::items::{Priority, Size};
use crate::reader::parts::head_of;
use crate::reader::queue::QueueRow;
use crate::snapshot::Lane;
use crate::Board;
use eframe::egui::Ui;
use prw_ui::theme;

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
        l.queue.rows.iter().find(|x| {
            crate::reader::queue::matches_in_flight(item, &x.title) || said == head_of(&x.title)
        })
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
        if !x.has_estimate() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        let label = ui.label(eframe::egui::RichText::new(x.takes()).color(t.faint));
        if let Some(hover) = x
            .estimate
            .as_ref()
            .and_then(crate::reader::estimate::Estimate::hover)
        {
            label.on_hover_text(hover);
        }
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
            &Head::new(&key, "Text"),
            |_, _| {},
            |ui, b| {
                Markdown::show(ui, &mut b.marks, &x.md);
            },
        );
    }
}
