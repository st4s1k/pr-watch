use crate::statuses::StatusesState;
use crate::toolparts;
use crate::tools::ToolAsk;
use eframe::egui::Ui;
use prw_ui::theme;
use prw_ui::widgets;

pub struct StatusesSection<'a> {
    pub state: &'a StatusesState,
}

impl StatusesSection<'_> {
    pub fn ui(&self, ui: &mut Ui, asks: &mut Vec<ToolAsk>) {
        let Some(answer) = self.state.feed.answer.as_ref() else {
            toolparts::unread(ui, self.state.feed.failed.as_deref());
            return;
        };
        if !answer.error.is_empty() {
            toolparts::red(ui, &answer.error);
            ui.add_space(theme::ROW_GAP);
        }
        ui.horizontal_wrapped(|ui| {
            toolparts::muted(ui, &answer.line);
            let reading = self.state.is_reading();
            ui.add_enabled_ui(!reading, |ui| {
                if widgets::link(ui, if reading { "Reading…" } else { "Read again" }, false)
                    .clicked()
                {
                    asks.push(ToolAsk::StatusesAgain);
                }
            });
        });
    }
}
