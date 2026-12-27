use crate::panelstate::{PanelAsk, PanelGo, PanelState};
use eframe::egui::{Context, Id, RichText};
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{self, Foot, Press, Pressed};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, semibold};

pub struct ShutdownAsk;

impl ShutdownAsk {
    pub fn show(ctx: &Context, state: &PanelState) -> Option<PanelGo> {
        let ask = state
            .asking
            .filter(|ask| *ask == PanelAsk::Shutdown || !state.open)?;
        let answer = state.answer.as_ref()?;
        let (title, sub) = ask.words(answer);
        let modal = Dialog::modal(ctx, Id::unique("prw-shutdown-ask")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.set_max_width(Dialog::max_width(ui, theme::ASK_WIDTH));
            ui.label(RichText::new(title).font(semibold(theme::HEADING)));
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(sub).color(t.muted));
            ui.add_space(theme::SECTION_GAP);
            let mut choices = ask.choices(answer);
            choices.retain(|(_, _, danger)| *danger);
            let presses: Vec<Press> = choices
                .iter()
                .map(|(words, _, _)| Press::danger(words).icon(Icon::Power.image(theme::ICON)))
                .collect();
            let foot = Foot {
                cancel: Some(Press::boxed("Cancel")),
                presses: &presses,
                first: dialogfoot::newly_shown(ui, "shutdown"),
            };
            match foot.show(ui) {
                Pressed::Waiting => None,
                Pressed::Cancel => Some(PanelGo::Cancel),
                Pressed::Press(at) => choices.get(at).map(|(_, go, _)| go.clone()),
            }
        });
        match modal.inner {
            None if modal.should_close() => Some(PanelGo::Cancel),
            go => go,
        }
    }
}
