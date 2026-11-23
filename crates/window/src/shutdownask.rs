// The question the top bar's Power asks before Shut down (DECISIONS "Every dangerous action asks first"): the same words and
// answers as the menu-bar panel's (`PanelAsk`), as a question over the window. A review that runs is named, and the answers
// are to let it finish or to stop it. Cancel, Escape and a click outside send nothing. The answer gives what the panel's own
// would give back, so `PanelState` does the rest.
use crate::panelstate::{PanelAsk, PanelGo, PanelState};
use eframe::egui::{Context, Id, Modal, RichText};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::question;
use prw_ui::theme::{self, semibold};

/// The question over the window while the panel's state holds one for Shut down, or for Quit while the panel is shut (the icon's menu asks it; an open panel asks it in place).
pub struct ShutdownAsk;

impl ShutdownAsk {
    /// Draws the question while one stands, and gives back the answer pressed: a yes (what is done about a review that runs)
    /// or Cancel.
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
