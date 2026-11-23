// The Review row of an opened My PRs card while its review runs: the thin bar of nine parts, the nine step rows `prw`
// names (Next check, Queue, Get code, Lock, Ticket, Code, Find, Comments, Verdict) and the presses beside them, Pause
// (Resume once paused) and Stop, then Open terminal while the review has a session. The window draws what `prw` gives
// (`ReviewRun`, in the cards' crate); a press that asks first, Stop, sets the question and sends nothing until it is
// answered. They need no network: they press `prw`. Open terminal presses nothing: it asks the window to show the
// session's screen.
use crate::ask::Ask;
use crate::myprs::{Card, CardReview, RunState, RunStep};
use crate::openterminal::OpenTerminal;
use crate::prw::CardAction;
use crate::sessions::Watch;
use eframe::egui::{text::LayoutJob, RichText, TextFormat, Ui};
use prw_ui::controls;
use prw_ui::stepbar::{step_bar, Seg};
use prw_ui::theme;
use prw_ui::widgets;

/// The Review row of a card whose review runs.
pub struct Running;

impl Running {
    /// The title, the bar, the nine rows and the presses. A press sends at once unless `prw` gave it a question: that
    /// goes into `asking` and the red button of the question sends it. Open terminal sets `watch`.
    pub fn show(
        ui: &mut Ui,
        card: &Card,
        review: &CardReview,
        asking: &mut Option<Ask>,
        watch: &mut Option<Watch>,
    ) -> Option<CardAction> {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.set_min_height(theme::HEAD_ROW);
            ui.label(
                RichText::new("Review")
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
        });
        if review.steps.is_empty() {
            return None;
        }
        let segs: Vec<Seg> = review.steps.iter().map(Self::seg).collect();
        step_bar(ui, "Review steps", &segs);
        ui.add_space(theme::ROW_GAP);
        for step in &review.steps {
            Self::row(ui, step);
        }
        ui.add_space(theme::ROW_GAP);
        Self::presses(ui, card, review, asking, watch)
    }

    fn seg(step: &RunStep) -> Seg {
        match step.state {
            RunState::Done => Seg::Done,
            RunState::Now => Seg::Now,
            RunState::Held => Seg::Held,
            RunState::Skip => Seg::Skip,
            RunState::Wait => Seg::Wait,
        }
    }

    /// One step: its dot, its name, its words, and "working" or "paused" after the words of the step that runs.
    fn row(ui: &mut Ui, step: &RunStep) {
        let t = theme::tokens(ui.ctx());
        let (colour, filled, tail) = match step.state {
            RunState::Done => (t.green, true, ""),
            RunState::Now => (t.blue, true, "working"),
            RunState::Held => (t.amber, true, "paused"),
            RunState::Skip => (t.dim, false, ""),
            RunState::Wait => (t.faint, false, ""),
        };
        let name = if filled { t.text } else { t.faint };
        ui.horizontal(|ui| {
            ui.set_min_height(theme::ROW);
            controls::dot(ui, colour, filled);
            ui.label(RichText::new(&step.name).color(name));
            let (said, font) = (step.words.as_str(), theme::regular(theme::BODY));
            let mut job = LayoutJob::default();
            job.append(said, 0.0, TextFormat::simple(font.clone(), t.muted));
            if !tail.is_empty() {
                let joined = if said.is_empty() {
                    tail.to_string()
                } else {
                    format!(" · {tail}")
                };
                job.append(&joined, 0.0, TextFormat::simple(font, colour));
            }
            if !job.is_empty() {
                ui.label(job);
            }
        });
    }

    /// Pause or Resume, then Stop (a press that asks first is the red one), then Open terminal while the review has a
    /// session.
    fn presses(
        ui: &mut Ui,
        card: &Card,
        review: &CardReview,
        asking: &mut Option<Ask>,
        watch: &mut Option<Watch>,
    ) -> Option<CardAction> {
        let mut sent = None;
        ui.horizontal(|ui| {
            ui.set_min_height(theme::ROW);
            for press in &review.presses {
                let response = match press.ask {
                    Some(_) => widgets::stop_link(ui, &press.words),
                    None => widgets::link(ui, &press.words, false),
                };
                if response.on_hover_text(&press.tip).clicked() {
                    let action = CardAction::Press {
                        key: card.key.clone(),
                        repo: card.repo.clone(),
                        number: card.number,
                        word: press.word.clone(),
                    };
                    match &press.ask {
                        Some(ask) => {
                            *asking = Some(Ask::new(&ask.title, &ask.sub, &press.words, action))
                        }
                        None => sent = Some(action),
                    }
                }
            }
            if let Some(session) = &review.session {
                if let Some(shown) = (OpenTerminal { session }).show(ui) {
                    *watch = Some(shown);
                }
            }
        });
        sent
    }
}
