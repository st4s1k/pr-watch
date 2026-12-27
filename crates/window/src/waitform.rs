use crate::minepress::MinePress;
use crate::myprs::Card;
use crate::prw::CardAction;
use eframe::egui::{Context, Id, RichText, Ui};
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};

const WHO_MAX: usize = 60;
const WHAT_MAX: usize = 300;
const LINK_MAX: usize = 2000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    Set,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitForm {
    key: String,
    repo: String,
    number: prw_types::PrNumber,
    ticket: String,
    pub who: String,
    pub what: String,
    pub link: String,
    pub story: bool,
    fresh: bool,
}

impl WaitForm {
    pub fn new(card: &Card) -> Self {
        WaitForm {
            key: card.key.clone(),
            repo: card.repo.clone(),
            number: card.number,
            ticket: card.wait_ticket.clone(),
            who: String::new(),
            what: String::new(),
            link: String::new(),
            story: false,
            fresh: true,
        }
    }

    pub fn filled(&self) -> bool {
        !self.who.trim().is_empty() && !self.what.trim().is_empty()
    }

    pub fn show(ctx: &Context, slot: &mut Option<WaitForm>) -> Option<CardAction> {
        let form = slot.as_mut()?;
        let modal = Dialog::modal(ctx, Id::unique("prw-wait-form")).show(ctx, |ui| form.body(ui));
        form.fresh = false;
        let answer = match modal.inner {
            Answer::Waiting if modal.should_close() => Answer::Cancel,
            answer => answer,
        };
        match answer {
            Answer::Waiting => None,
            Answer::Cancel => {
                *slot = None;
                None
            }
            Answer::Set => slot.take().map(|form| CardAction::Mine {
                key: form.key,
                repo: form.repo,
                number: form.number,
                press: MinePress::WaitSet {
                    ticket: form.ticket,
                    who: form.who,
                    what: form.what,
                    link: form.link.trim().to_string(),
                    story: form.story,
                },
            }),
        }
    }

    fn body(&mut self, ui: &mut Ui) -> Answer {
        let t = theme::tokens(ui.ctx());
        ui.set_max_width(Dialog::max_width(ui, theme::DIALOG_WIDTH));
        ui.label(RichText::new("Waits for someone").font(semibold(theme::HEADING)));
        ui.add_space(theme::ROW_GAP);
        ui.label(
            RichText::new("The PRs it holds show it, and Merge holds them until you clear it.")
                .color(t.muted),
        );
        ui.add_space(theme::SECTION_GAP);
        let fresh = std::mem::take(&mut self.fresh);
        Self::field(ui, "Who", "A name", &mut self.who, WHO_MAX, fresh);
        Self::field(
            ui,
            "What",
            "What you wait to hear",
            &mut self.what,
            WHAT_MAX,
            false,
        );
        Self::field(
            ui,
            "Link",
            "https://\u{2026} (optional)",
            &mut self.link,
            LINK_MAX,
            false,
        );
        ui.add_space(theme::ROW_GAP);
        ui.scope(|ui| {
            prw_ui::widgets::radio_ink(ui, !self.story);
            ui.radio_value(
                &mut self.story,
                false,
                RichText::new("This PR and the ones on it"),
            );
        });
        ui.scope(|ui| {
            prw_ui::widgets::radio_ink(ui, self.story);
            ui.radio_value(
                &mut self.story,
                true,
                RichText::new(format!("The whole story {}", self.ticket)),
            );
        });
        ui.add_space(theme::SECTION_GAP);
        let foot = Foot {
            cancel: Some(Press::boxed("Cancel")),
            presses: &[Press::main("Set").enabled(self.filled())],
            first: false,
        };
        match foot.show(ui) {
            Pressed::Press(_) => Answer::Set,
            Pressed::Cancel => Answer::Cancel,
            Pressed::Waiting => Answer::Waiting,
        }
    }

    fn field(ui: &mut Ui, name: &str, hint: &str, value: &mut String, max: usize, focus: bool) {
        let t = theme::tokens(ui.ctx());
        let label = ui.label(RichText::new(name).color(t.muted));
        let edit = ui.add(
            prw_ui::controls::field(value)
                .hint_text(hint)
                .char_limit(max)
                .desired_width(f32::INFINITY),
        );
        let edit = edit.labelled_by(label.id);
        if focus {
            edit.request_focus();
        }
        ui.add_space(theme::TIGHT_GAP);
    }
}
