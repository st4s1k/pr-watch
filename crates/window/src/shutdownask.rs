use crate::panelstate::{PanelAsk, PanelGo, PanelState};
use eframe::egui::{Context, Id, Modal, RichText};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::question;
use prw_ui::theme::{self, semibold};

pub struct ShutdownAsk;

impl ShutdownAsk {
    pub fn show(ctx: &Context, state: &PanelState) -> Option<PanelGo> {
        let ask = state
            .asking
            .filter(|ask| *ask == PanelAsk::Shutdown || !state.open)?;
        let answer = state.answer.as_ref()?;
        let (title, sub) = ask.words(answer);
        let modal = Modal::new(Id::unique("prw-shutdown-ask")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.set_max_width(theme::ASK_WIDTH);
            ui.label(RichText::new(title).font(semibold(theme::HEADING)));
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(sub).color(t.muted));
            ui.add_space(theme::SECTION_GAP);
            let mut go = None;
            ui.horizontal_wrapped(|ui| {
                question::framed(ui);
                for (words, press, danger) in ask.choices(answer) {
                    let pressed = if danger {
                        controls::plain_button(
                            ui,
                            Icon::Power.image(theme::ICON),
                            &words,
                            Kind::Danger,
                        )
                    } else {
                        ui.button(&words)
                    };
                    if pressed.clicked() {
                        go = Some(press);
                    }
                }
            });
            go
        });
        match modal.inner {
            None if modal.should_close() => Some(PanelGo::Cancel),
            go => go,
        }
    }
}
