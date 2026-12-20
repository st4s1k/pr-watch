use crate::myprs::{Piece, PieceView, ReplyLine, ReplyPart, ReplyThread};
use eframe::egui::{Id, RichText, Ui};
use prw_ui::inline::{InlineText, Piece as UiPiece};
use prw_ui::theme;
use prw_ui::widgets;
use std::fmt::Write as _;

pub struct Replies;

impl Replies {
    pub fn thread(ui: &mut Ui, thread: Option<&ReplyThread>) {
        let Some(thread) = thread else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        if let Some(first_older) = thread.older.first() {
            let id = ui.make_persistent_id(("earlier-replies", first_older.key.as_str()));
            if Self::toggle(ui, id, &thread.earlier, &thread.earlier) {
                for line in &thread.older {
                    Self::line(ui, Some(line));
                }
            }
        }
        for line in &thread.newest {
            Self::line(ui, Some(line));
        }
        if let Some(wait) = &thread.wait {
            let mut said = format!("waiting for the review's answer since {}", wait.since);
            if !wait.why.is_empty() {
                let _ = write!(said, " · {}", wait.why);
            }
            ui.label(RichText::new(said).color(t.muted));
        }
    }

    pub fn line(ui: &mut Ui, line: Option<&ReplyLine>) {
        let Some(line) = line else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        let head = [line.who.as_str(), line.at.as_str()]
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
        for part in &line.parts {
            Self::part(ui, part);
        }
    }

    fn part(ui: &mut Ui, part: &ReplyPart) {
        let t = theme::tokens(ui.ctx());
        match part {
            ReplyPart::Text { pieces } => {
                InlineText::draw(ui, &Self::pieces(pieces), t.text);
            }
            ReplyPart::List { start, items } => Self::list(ui, *start, items),
            ReplyPart::Code { text } => Self::code(ui, text),
            ReplyPart::Diff { line, text, key } => {
                let id = ui.make_persistent_id(("unfold", key.as_str()));
                if Self::toggle(ui, id, &format!("{line} · Show"), &format!("{line} · Hide")) {
                    Self::code(ui, text);
                }
            }
        }
    }

    fn list(ui: &mut Ui, start: Option<i64>, items: &[Vec<Piece>]) {
        let t = theme::tokens(ui.ctx());
        for (at, item) in items.iter().enumerate() {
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

    fn pieces(pieces: &[Piece]) -> Vec<UiPiece> {
        pieces.iter().map(PieceView::to_ui).collect()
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
