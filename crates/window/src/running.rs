use crate::ask::Ask;
use crate::inplace::InPlace;
use crate::myprs::{Card, FoldPress, Run, RunState, RunStep};
use crate::openterminal::OpenTerminal;
use crate::pending::{Listed, Pending};
use crate::prw::CardAction;
use crate::sessions::Watch;
use eframe::egui::{text::LayoutJob, Label, RichText, TextFormat, Ui};
use prw_types::AskFor;
use prw_ui::controls;
use prw_ui::stepbar::{step_bar, Seg};
use prw_ui::theme;
use prw_ui::widgets;

#[derive(Clone, Copy)]
pub struct PrOf<'a> {
    pub key: &'a str,
    pub repo: &'a str,
    pub number: prw_types::PrNumber,
    pub pending: &'a Pending,
    pub list: Listed,
}

impl<'a> PrOf<'a> {
    pub fn of(card: &'a Card, pending: &'a Pending) -> Self {
        PrOf {
            key: &card.key,
            repo: &card.repo,
            number: card.number,
            pending,
            list: Listed::MyPrs,
        }
    }
}

pub struct Running;

impl Running {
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

    pub fn press_line(
        ui: &mut Ui,
        on: &PrOf<'_>,
        presses: &[FoldPress],
        asking: &mut Option<Ask>,
    ) -> Option<CardAction> {
        let mut sent = None;
        for press in presses {
            let action = CardAction::Press {
                key: on.key.to_string(),
                repo: on.repo.to_string(),
                number: on.number,
                word: press.word.clone(),
                auto: false,
                ask: AskFor::Full,
            };
            let place = InPlace::listed(on.pending, &action, on.list);
            let pressed = !place.draw(ui) && {
                let response = match press.ask {
                    Some(_) => widgets::stop_link(ui, &press.words),
                    None => widgets::link(ui, &press.words, false),
                };
                response.on_hover_text(&press.tip).clicked()
            };
            place.reason(ui);
            if pressed {
                match &press.ask {
                    Some(ask) => {
                        *asking = Some(Ask::new(&ask.title, &ask.sub, &press.words, action));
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

    fn row(ui: &mut Ui, step: &RunStep) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let (colour, filled, tail) = match step.state {
            RunState::Done => (t.green, true, ""),
            RunState::Now => (t.blue, true, "working"),
            RunState::Held => (t.amber, true, "paused"),
            RunState::Skip | RunState::Wait => (t.faint, false, ""),
        };
        let name = if filled { t.text } else { t.faint };
        ui.horizontal_top(|ui| {
            ui.set_min_height(theme::ROW);
            controls::line_dot(ui, colour, filled);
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
                ui.add(Label::new(job).wrap());
            }
        });
    }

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
