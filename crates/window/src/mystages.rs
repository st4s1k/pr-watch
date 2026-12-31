use crate::cardouts::Outs;
use crate::liveline::LiveLine;
use crate::myprs::CardStep;
use eframe::egui::{Frame, Margin, RichText, Stroke, Ui};
use prw_types::clock;
use prw_ui::theme;
use prw_ui::{controls, parts, widgets};

const ARROW: &str = "\u{2192}";
const BETWEEN: &str = " \u{b7} ";

pub struct MyStages<'a> {
    pub steps: &'a [CardStep],
}

enum SubPiece<'a> {
    Text(String),
    Step(&'a CardStep),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StageState {
    Done,
    Stuck,
    Run,
    You,
    Waits,
    Wait,
    Other,
}

impl StageState {
    fn of(word: &str) -> Self {
        match word {
            "done" => Self::Done,
            "stuck" => Self::Stuck,
            "run" => Self::Run,
            "you" => Self::You,
            "waits" => Self::Waits,
            "wait" => Self::Wait,
            _ => Self::Other,
        }
    }

    fn is_current(self) -> bool {
        matches!(self, Self::Run | Self::Stuck | Self::You | Self::Waits)
    }

    fn dot_style(self, t: &theme::Palette) -> (eframe::egui::Color32, bool) {
        match self {
            Self::Done => (t.green, true),
            Self::Stuck => (t.red, true),
            Self::Run => (t.blue, true),
            Self::You => (t.amber, true),
            Self::Waits => (t.amber, false),
            Self::Wait | Self::Other => (t.muted, false),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StageKind {
    Review,
    Fix,
    Push,
    Other,
}

impl StageKind {
    fn of(name: &str) -> Self {
        match name {
            "Review" => Self::Review,
            "Fix" => Self::Fix,
            "Push" => Self::Push,
            _ => Self::Other,
        }
    }

    fn labelled_summary(self, clean: &str) -> String {
        match self {
            Self::Review => format!("Review {clean}"),
            Self::Fix
                if matches!(clean, "yours" | "stuck")
                    || clean.starts_with("idle ")
                    || clean.starts_with("with ")
                    || clean.starts_with("told ") =>
            {
                format!("Fix {clean}")
            }
            Self::Fix | Self::Push | Self::Other => clean.to_string(),
        }
    }
}

impl<'a> MyStages<'a> {
    pub fn show(&self, ui: &mut Ui, outs: &mut Outs) {
        let t = theme::tokens(ui.ctx());
        let now = clock::now();
        let facts: Vec<String> = self
            .steps
            .iter()
            .map(|step| {
                let (fact, ticks) = step.shown_fact(now);
                if let Some(wait) = ticks {
                    ui.ctx().request_repaint_after(wait);
                }
                fact
            })
            .collect();
        let current = self.current_index();
        let text_size = theme::MAP_SMALL;
        let arrow_font = theme::regular(text_size);
        let arrow_w = parts::text_width(ui.ctx(), ARROW, arrow_font.clone());
        let arrow_room = theme::TIGHT_GAP * 2.0 + arrow_w;
        Frame::new()
            .fill(t.card)
            .stroke(Stroke::new(theme::KIT_STROKE, t.edge))
            .corner_radius(theme::corner())
            .inner_margin(Margin::symmetric(theme::SMALL_MARGIN, theme::SMALL_MARGIN))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
                    let last = self.steps.len().saturating_sub(1);
                    for (at, (step, fact)) in self.steps.iter().zip(&facts).enumerate() {
                        let state = StageState::of(&step.state);
                        let label = Self::step_label(step, fact);
                        let is_current = current == Some(at);
                        let font = if is_current {
                            theme::semibold(text_size)
                        } else {
                            theme::regular(text_size)
                        };
                        let text_colour = if state == StageState::Wait {
                            t.muted
                        } else {
                            t.text
                        };
                        let wide = theme::DOT_BOX.x
                            + theme::TIGHT_GAP
                            + parts::text_width(ui.ctx(), &label, font.clone());
                        let arrow_wide = if at == last { 0.0 } else { arrow_room };
                        if at > 0 && ui.available_size_before_wrap().x < wide + arrow_wide {
                            ui.end_row();
                        }
                        let (dot_colour, filled) = state.dot_style(t);
                        let tip = Self::step_tip(step, fact);
                        let drawn = ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
                            if step.is_active() {
                                controls::breathing_dot(ui, dot_colour);
                            } else {
                                controls::dot(ui, dot_colour, filled);
                            }
                            ui.label(RichText::new(&label).font(font).color(text_colour));
                        });
                        if !tip.is_empty() {
                            widgets::tooltip(drawn.response, &tip);
                        }
                        if at < last {
                            ui.label(RichText::new(ARROW).font(arrow_font.clone()).color(t.faint));
                        }
                    }
                });
                let parts = self.summary_parts(&facts, current);
                if !parts.is_empty() {
                    ui.add_space(theme::TIGHT_GAP);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                        for (at, piece) in parts.into_iter().enumerate() {
                            if at > 0 {
                                ui.label(
                                    RichText::new(BETWEEN)
                                        .font(theme::regular(text_size))
                                        .color(t.faint),
                                );
                            }
                            match piece {
                                SubPiece::Text(words) => {
                                    ui.label(
                                        RichText::new(words)
                                            .font(theme::regular(text_size))
                                            .color(t.muted),
                                    );
                                }
                                SubPiece::Step(step) => {
                                    LiveLine::step_fact(ui, step, outs);
                                }
                            }
                        }
                    });
                }
            });
        LiveLine::show(ui, self.steps, outs);
    }

    fn current_index(&self) -> Option<usize> {
        self.steps
            .iter()
            .position(|step| step.is_active() || StageState::of(&step.state).is_current())
            .or_else(|| {
                self.steps
                    .iter()
                    .position(|step| StageState::of(&step.state) != StageState::Done)
            })
    }

    fn step_label(step: &CardStep, fact: &str) -> String {
        if let Some(badge) = Self::count_badge(step, fact) {
            format!("{} ({badge})", step.name)
        } else {
            step.name.clone()
        }
    }

    fn count_badge(step: &CardStep, fact: &str) -> Option<String> {
        let kind = StageKind::of(&step.name);
        for segment in fact.split(BETWEEN).map(str::trim) {
            if kind == StageKind::Review {
                if let Some(num) = segment
                    .strip_suffix(" found")
                    .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                {
                    if num != "0" {
                        return Some(num.to_string());
                    }
                }
            }
            if kind == StageKind::Fix {
                if let Some((a, b)) = segment.split_once(" of ") {
                    let digits = |s: &str| !s.is_empty() && s.bytes().all(|ch| ch.is_ascii_digit());
                    if digits(a) && digits(b) {
                        return Some(format!("{a}/{b}"));
                    }
                }
            }
        }
        None
    }

    fn strip_count(step: &CardStep, fact: &str) -> String {
        let kind = StageKind::of(&step.name);
        let kept: Vec<&str> = fact
            .split(BETWEEN)
            .map(str::trim)
            .filter(|segment| !segment.is_empty())
            .filter(|segment| {
                if kind == StageKind::Review {
                    let is_found = segment
                        .strip_suffix(" found")
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
                    if is_found {
                        return false;
                    }
                }
                if kind == StageKind::Fix {
                    if let Some((a, b)) = segment.split_once(" of ") {
                        let digits =
                            |s: &str| !s.is_empty() && s.bytes().all(|ch| ch.is_ascii_digit());
                        if digits(a) && digits(b) {
                            return false;
                        }
                    }
                }
                true
            })
            .collect();
        kept.join(BETWEEN)
    }

    fn step_tip(step: &CardStep, fact: &str) -> String {
        if fact.is_empty() {
            step.name.clone()
        } else {
            format!("{}{BETWEEN}{fact}", step.name)
        }
    }

    fn summary_parts(&self, facts: &[String], current: Option<usize>) -> Vec<SubPiece<'a>> {
        let mut out = Vec::new();
        let review_done = self
            .steps
            .first()
            .filter(|step| {
                StageKind::of(&step.name) == StageKind::Review
                    && StageState::of(&step.state) == StageState::Done
            })
            .and_then(|step| facts.first().map(|fact| (step, fact)));
        if let Some((step, fact)) = review_done {
            let clean = Self::strip_count(step, fact);
            let without_nothing: Vec<&str> = clean
                .split(BETWEEN)
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("nothing found"))
                .collect();
            if !without_nothing.is_empty() {
                out.push(SubPiece::Text(format!(
                    "Reviewed {}",
                    without_nothing.join(BETWEEN)
                )));
            } else if !clean.is_empty() && current.is_none() {
                out.push(SubPiece::Text(clean));
            }
        }

        if let Some(at) = current {
            let step = &self.steps[at];
            let fact = &facts[at];
            if step.watch().is_some() || !step.url.is_empty() || step.is_active() {
                if !fact.is_empty() {
                    out.push(SubPiece::Step(step));
                }
            } else {
                let clean = Self::strip_count(step, fact);
                let kind = StageKind::of(&step.name);
                let push_yours = kind == StageKind::Fix
                    && clean == "yours"
                    && self.steps.get(at + 1).is_some_and(|next| {
                        StageKind::of(&next.name) == StageKind::Push
                            && StageState::of(&next.state) == StageState::You
                    });
                if push_yours {
                    out.push(SubPiece::Text("yours to fix & push".to_string()));
                } else if !clean.is_empty() {
                    out.push(SubPiece::Text(kind.labelled_summary(&clean)));
                }
            }
        } else if let Some((last, fact)) = self.steps.last().zip(facts.last()) {
            if StageState::of(&last.state) == StageState::Done
                && !fact.is_empty()
                && StageKind::of(&last.name) != StageKind::Review
            {
                out.push(SubPiece::Text(fact.clone()));
            }
        }
        out
    }
}
