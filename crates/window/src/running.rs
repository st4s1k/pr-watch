// The Review row of an opened My PRs card while its review runs: the thin bar of nine parts, the nine step rows `prw`
// names (Next check, Queue, Get code, Lock, Ticket, Code, Find, Comments, Verdict) and the presses beside them, Pause
// (Resume once paused) and Stop, then Open terminal while the review has a session. The window draws what `prw` gives
// (`ReviewRun`, in the cards' crate); a press that asks first, Stop, sets the question and sends nothing until it is
// answered. They need no network: they press `prw`. Open terminal presses nothing: it asks the window to show the
// session's screen.
use crate::ask::Ask;
use crate::myprs::{Card, FoldPress, Run, RunState, RunStep};
use crate::openterminal::OpenTerminal;
use crate::prw::CardAction;
use crate::sessions::Watch;
use eframe::egui::{text::LayoutJob, RichText, TextFormat, Ui};
use prw_ui::controls;
use prw_ui::stepbar::{step_bar, Seg};
use prw_ui::theme;
use prw_ui::widgets;

/// The PR a running review belongs to: what a press beside its steps names.
pub struct PrOf<'a> {
    pub key: &'a str,
    pub repo: &'a str,
    pub number: u32,
}

impl<'a> PrOf<'a> {
    pub fn of(card: &'a Card) -> Self {
        PrOf {
            key: &card.key,
            repo: &card.repo,
            number: card.number,
        }
    }
}

/// The steps of a review that runs, under the Review row of a My PRs card or on its own under a PR reviews card.
pub struct Running;

impl Running {
    /// The Review row of a My PRs card: its title, then the steps (`body`).
    pub fn show(
        ui: &mut Ui,
        on: PrOf<'_>,
        run: &Run,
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
        Self::body(ui, on, run, asking, watch)
    }

    /// The bar, the nine rows and the presses. A press sends at once unless `prw` gave it a question: that goes into
    /// `asking` and the red button of the question sends it. Open terminal sets `watch`. Nothing while no step is known.
    pub fn body(
        ui: &mut Ui,
        on: PrOf<'_>,
        run: &Run,
        asking: &mut Option<Ask>,
        watch: &mut Option<Watch>,
    ) -> Option<CardAction> {
        if run.steps.is_empty() {
            return None;
        }
        let segs: Vec<Seg> = run.steps.iter().map(Self::seg).collect();
        step_bar(ui, "Review steps", &segs);
        ui.add_space(theme::ROW_GAP);
        for step in &run.steps {
            Self::row(ui, step);
        }
        ui.add_space(theme::ROW_GAP);
        Self::presses(ui, on, run, asking, watch)
    }

    /// The presses `prw` gave a running review, each a link in the line `ui` lays out: a red word for one that asks first
    /// (Stop). A press that asks sets `asking`, and the red button of the question sends it; any other is returned, to be
    /// sent. A card and a Review queue row draw them alike.
    pub fn press_line(
        ui: &mut Ui,
        on: &PrOf<'_>,
        presses: &[FoldPress],
        asking: &mut Option<Ask>,
    ) -> Option<CardAction> {
        let mut sent = None;
        for press in presses {
            let response = match press.ask {
                Some(_) => widgets::stop_link(ui, &press.words),
                None => widgets::link(ui, &press.words, false),
            };
            if response.on_hover_text(&press.tip).clicked() {
                let action = CardAction::Press {
                    key: on.key.to_string(),
                    repo: on.repo.to_string(),
                    number: on.number,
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
        sent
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
        crate::profile_fn!();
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
        on: PrOf<'_>,
        run: &Run,
        asking: &mut Option<Ask>,
        watch: &mut Option<Watch>,
    ) -> Option<CardAction> {
        let mut sent = None;
        ui.horizontal(|ui| {
            ui.set_min_height(theme::ROW);
            sent = Self::press_line(ui, &on, &run.presses, asking);
            if let Some(session) = &run.session {
                if let Some(shown) = (OpenTerminal { session }).show(ui) {
                    *watch = Some(shown);
                }
            }
        });
        sent
    }
}
