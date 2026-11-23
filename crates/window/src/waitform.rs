// Waits for someone: the small form of a PR that waits for an answer outside GitHub (a question on Slack, a decision to come).
// Who, what, an optional link, and what it holds: this PR and the ones on it, or the whole story. Set is there once who and what
// are filled. The PRs it holds show it and Merge holds them until the mark is cleared. Cancel, Escape and a click outside set
// nothing. Set gives the press to send.
use crate::minepress::MinePress;
use crate::myprs::Card;
use crate::prw::CardAction;
use eframe::egui::{Align, Context, Id, Layout, Modal, RichText, TextEdit, Ui};
use prw_ui::question;
use prw_ui::theme::{self, semibold};
use prw_ui::widgets;

/// The most a name and a line of words take, as the page's form takes them.
const WHO_MAX: usize = 60;
const WHAT_MAX: usize = 300;
const LINK_MAX: usize = 2000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Waiting,
    Set,
    Cancel,
}

/// The form of one PR's wait while it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitForm {
    key: String,
    repo: String,
    number: u32,
    ticket: String,
    pub who: String,
    pub what: String,
    pub link: String,
    /// Whether the mark holds the whole story, not this PR and the ones on it.
    pub story: bool,
    /// Not drawn yet: the first field takes the focus in its first frame only.
    fresh: bool,
}

impl WaitForm {
    /// The form for `card`, whose ticket `prw` named.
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

    /// Whether Set can be pressed: who and what are there.
    pub fn filled(&self) -> bool {
        !self.who.trim().is_empty() && !self.what.trim().is_empty()
    }

    /// Draws the form while one is open. Set closes it and gives back the press to send; Cancel, Escape and a click outside
    /// close it and send nothing.
    pub fn show(ctx: &Context, slot: &mut Option<WaitForm>) -> Option<CardAction> {
        let form = slot.as_mut()?;
        let modal = Modal::new(Id::unique("prw-wait-form")).show(ctx, |ui| form.body(ui));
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
        ui.set_max_width(theme::DIALOG_WIDTH);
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
        ui.radio_value(
            &mut self.story,
            false,
            RichText::new("This PR and the ones on it"),
        );
        ui.radio_value(
            &mut self.story,
            true,
            RichText::new(format!("The whole story {}", self.ticket)),
        );
        ui.add_space(theme::SECTION_GAP);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let set = ui
                .add_enabled_ui(self.filled(), |ui| widgets::main_button(ui, "Set"))
                .inner;
            question::framed(ui);
            let cancel = ui.button("Cancel");
            match (set.clicked(), cancel.clicked()) {
                (true, _) => Answer::Set,
                (_, true) => Answer::Cancel,
                _ => Answer::Waiting,
            }
        })
        .inner
    }

    /// One labelled line, cut at `max` characters.
    fn field(ui: &mut Ui, name: &str, hint: &str, value: &mut String, max: usize, focus: bool) {
        let t = theme::tokens(ui.ctx());
        let label = ui.label(RichText::new(name).color(t.muted));
        let edit = ui.add(
            TextEdit::singleline(value)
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
