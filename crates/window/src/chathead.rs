use crate::headsession::HeadSession;
use eframe::egui::{Label, RichText, Ui};
use prw_core::clock;
use prw_ui::theme;
use prw_ui::widgets;

pub struct ChatHead<'a> {
    pub sessions: &'a [HeadSession],
    pub chat: &'a str,
}

impl ChatHead<'_> {
    pub const SHOWN: usize = 4;
    pub const NONE: &'static str = "No session on this card yet";

    pub fn show(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        if self.sessions.is_empty() {
            ui.label(RichText::new(Self::NONE).color(t.muted));
            return;
        }
        let id = ui.make_persistent_id(("chat-head", self.chat));
        let open = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false));
        let now = clock::now();
        let shown = if open {
            self.sessions.len()
        } else {
            Self::SHOWN
        };
        for one in self.sessions.iter().take(shown) {
            Self::row(ui, one, now);
        }
        let more = self.sessions.len().saturating_sub(Self::SHOWN);
        if more == 0 {
            return;
        }
        let words = if open {
            "Fewer".to_string()
        } else {
            format!("{more} more")
        };
        if widgets::link(ui, &words, false).clicked() {
            ui.data_mut(|data| data.insert_temp(id, !open));
        }
    }

    fn row(ui: &mut Ui, one: &HeadSession, now: i64) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            ui.label(
                RichText::new(&one.name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            let state = one.now_words(now);
            let ink = if one.busy { t.green } else { t.muted };
            ui.label(RichText::new(state).color(ink));
            ui.label(RichText::new(one.since_words()).color(t.muted));
            if !one.branch.is_empty() {
                ui.add(Label::new(RichText::new(&one.branch).color(t.faint)).truncate());
            }
        });
    }
}
