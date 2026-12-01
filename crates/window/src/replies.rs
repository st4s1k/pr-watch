use crate::myprs::Piece;
use eframe::egui::{Id, RichText, Ui};
use prw_ui::inline::{InlineText, Piece as UiPiece};
use prw_ui::theme;
use prw_ui::widgets;
use serde_json::Value;
use std::fmt::Write as _;

pub struct Replies;

impl Replies {
    pub fn thread(ui: &mut Ui, thread: &Value) {
        if !thread.is_object() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        let older = thread["older"].as_array().filter(|lines| !lines.is_empty());
        if let Some(older) = older {
            let earlier = thread["earlier"].as_str().unwrap_or("");
            let id = ui.make_persistent_id(("earlier-replies", older[0]["key"].as_str()));
            if Self::toggle(ui, id, earlier, earlier) {
                for line in older {
                    Self::line(ui, line);
                }
            }
        }
        for line in thread["newest"].as_array().into_iter().flatten() {
            Self::line(ui, line);
        }
        let wait = &thread["wait"];
        if wait.is_object() {
            let since = wait["since"].as_str().unwrap_or("");
            let mut said = format!("waiting for the review's answer since {since}");
            if let Some(why) = wait["why"].as_str().filter(|why| !why.is_empty()) {
                let _ = write!(said, " · {why}");
            }
            ui.label(RichText::new(said).color(t.muted));
        }
    }

    pub fn line(ui: &mut Ui, line: &Value) {
        if !line.is_object() {
            return;
        }
        let t = theme::tokens(ui.ctx());
        let who = line["who"].as_str().unwrap_or("");
        let at = line["at"].as_str().unwrap_or("");
        let head = [who, at]
            .into_iter()
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        if !head.is_empty() {
            ui.label(
                RichText::new(head)
                    .font(theme::semibold(theme::BODY))
                    .color(t.muted),
            );
        }
        for part in line["parts"].as_array().into_iter().flatten() {
            Self::part(ui, part);
        }
    }

    fn part(ui: &mut Ui, part: &Value) {
        let t = theme::tokens(ui.ctx());
        match part["kind"].as_str().unwrap_or("") {
            "text" => {
                InlineText::draw(ui, &Self::pieces(&part["pieces"]), t.text);
            }
            "list" => Self::list(ui, part),
            "code" => Self::code(ui, part["text"].as_str().unwrap_or("")),
            "diff" => {
                let line = part["line"].as_str().unwrap_or("");
                let id = ui.make_persistent_id(("unfold", part["key"].as_str()));
                if Self::toggle(ui, id, &format!("{line} · Show"), &format!("{line} · Hide")) {
                    Self::code(ui, part["text"].as_str().unwrap_or(""));
                }
            }
            _ => {}
        }
    }

    fn list(ui: &mut Ui, part: &Value) {
        let t = theme::tokens(ui.ctx());
        let start = part["start"].as_i64();
        for (at, item) in part["items"].as_array().into_iter().flatten().enumerate() {
            let marker = match start {
                Some(first) => format!("{}.", first + i64::try_from(at).unwrap_or(i64::MAX)),
                None => "•".to_string(),
            };
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(marker).color(t.muted));
                InlineText::draw(ui, &Self::pieces(item), t.text);
            });
        }
    }

    fn code(ui: &mut Ui, text: &str) {
        let t = theme::tokens(ui.ctx());
        if !text.is_empty() {
            InlineText::draw(ui, &[UiPiece::Code(text.to_owned())], t.text);
        }
    }

    fn pieces(raw: &Value) -> Vec<UiPiece> {
        serde_json::from_value::<Vec<Piece>>(raw.clone())
            .map(|wire| wire.iter().map(Piece::to_ui).collect())
            .unwrap_or_default()
    }

    fn toggle(ui: &mut Ui, id: Id, closed: &str, open: &str) -> bool {
        let shown = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let words = if shown { open } else { closed };
        let now = if widgets::link(ui, words, false).clicked() {
            !shown
        } else {
            shown
        };
        if now != shown {
            ui.data_mut(|d| d.insert_temp(id, now));
        }
        now
    }
}
