use crate::errors::{Severity, SeverityUi};
use crate::pane::Pane;
use crate::state::State;
use crate::ticketlist::TicketsState;
use eframe::egui::{
    Atoms, Color32, Frame, Id, Popup, PopupCloseBehavior, RichText, Role, ScrollArea, Sense, Shape,
    Stroke, Ui, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette, Tone};

const POPUP_WIDTH: f32 = 480.0;
const NAMES: [&str; 3] = ["Errors", "Sessions", "Jira"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub name: &'static str,
    pub words: String,
    pub count: usize,
    pub tone: Tone,
    pub pane: Pane,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StripWidths {
    pub fixed: f32,
    pub strip_sep: f32,
    pub status: f32,
    pub dev_switch: f32,
    pub dev_label: f32,
    pub load_text: f32,
    pub load_cells: f32,
    pub load_cores: f32,
    pub done: f32,
    pub mode: f32,
    pub update: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DevFit {
    pub switch: bool,
    pub label: bool,
    pub mode: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadFit {
    pub text: bool,
    pub cells: bool,
    pub cores: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StripFit {
    pub status: bool,
    pub dev: DevFit,
    pub load: LoadFit,
    pub done: bool,
    pub update: bool,
}

impl StripFit {
    pub fn fit(room: f32, w: StripWidths) -> Self {
        let mut out = Self::default();
        let mut used = w.fixed;
        if used + w.strip_sep + w.status <= room {
            used += w.strip_sep + w.status;
            out.status = true;
        } else {
            return out;
        }
        if w.dev_switch > 0.0 {
            if used + w.dev_switch <= room {
                used += w.dev_switch;
                out.dev.switch = true;
            } else {
                return out;
            }
        }
        if used + w.load_text <= room {
            used += w.load_text;
            out.load.text = true;
        } else {
            return out;
        }
        if w.dev_label > 0.0 {
            if used + w.dev_label <= room {
                used += w.dev_label;
                out.dev.label = true;
            } else {
                return out;
            }
        }
        if used + w.load_cells <= room {
            used += w.load_cells;
            out.load.cells = true;
        } else {
            return out;
        }
        if w.done > 0.0 {
            if used + w.done <= room {
                used += w.done;
                out.done = true;
            } else {
                return out;
            }
        }
        if w.mode > 0.0 {
            if used + w.mode <= room {
                used += w.mode;
                out.dev.mode = true;
            } else {
                return out;
            }
        }
        if w.update > 0.0 {
            if used + w.update <= room {
                used += w.update;
                out.update = true;
            } else {
                return out;
            }
        }
        if used + w.load_cores <= room {
            out.load.cores = true;
        }
        out
    }
}

pub fn problems(state: &State) -> Vec<Problem> {
    let mut out = Vec::new();
    let open = state.errors.open();
    if open > 0 {
        let worst = state.errors.worst();
        let tone = worst.map_or(Tone::Amber, Severity::tone);
        let words = match worst {
            Some(Severity::Critical) => format!("{open} open, the worst critical"),
            Some(Severity::Error) => format!("{open} open, the worst an error"),
            Some(Severity::Warning) => format!("{open} open, the worst a warning"),
            Some(Severity::Info) => format!("{open} open, the worst info"),
            None => format!("{open} open"),
        };
        out.push(Problem {
            name: "Errors",
            words,
            count: open,
            tone,
            pane: Pane::Errors,
        });
    }
    let stuck = state.sessions.answer().map_or(0, |a| a.rogue);
    if stuck > 0 {
        out.push(Problem {
            name: "Sessions",
            words: format!("{stuck} stuck"),
            count: stuck,
            tone: Tone::Red,
            pane: Pane::Sessions,
        });
    }
    if let Some(rest) = state
        .tickets
        .answer
        .as_ref()
        .and_then(|t| TicketsState::jira_did_not_answer(&t.last_read))
    {
        let words = if rest.is_empty() {
            "did not answer".into()
        } else {
            format!("did not answer {rest}")
        };
        out.push(Problem {
            name: "Jira",
            words,
            count: 1,
            tone: Tone::Amber,
            pane: Pane::Tickets,
        });
    }
    out
}

fn tone_rank(tone: Tone) -> u8 {
    match tone {
        Tone::Red => 5,
        Tone::Amber => 4,
        Tone::Muted => 3,
        Tone::Blue => 2,
        Tone::Green => 1,
        Tone::Plain | Tone::Violet | Tone::Teal => 0,
    }
}

pub fn summary(state: &State, dev: Option<(usize, Tone)>) -> (usize, Tone) {
    let mut count = 0;
    let mut worst = Tone::Plain;
    let open = state.errors.open();
    if open > 0 {
        let tone = state.errors.worst().map_or(Tone::Amber, Severity::tone);
        count += open;
        if tone_rank(tone) > tone_rank(worst) {
            worst = tone;
        }
    }
    let stuck = state.sessions.answer().map_or(0, |a| a.rogue);
    if stuck > 0 {
        count += stuck;
        if tone_rank(Tone::Red) > tone_rank(worst) {
            worst = Tone::Red;
        }
    }
    if state
        .tickets
        .answer
        .as_ref()
        .and_then(|t| TicketsState::jira_did_not_answer(&t.last_read))
        .is_some()
    {
        count += 1;
        if tone_rank(Tone::Amber) > tone_rank(worst) {
            worst = Tone::Amber;
        }
    }
    if let Some((dev_count, dev_tone)) = dev {
        count += dev_count;
        if tone_rank(dev_tone) > tone_rank(worst) {
            worst = dev_tone;
        }
    }
    (count, worst)
}

pub fn count_and_tone(problems: &[Problem], dev: Option<(usize, Tone)>) -> (usize, Tone) {
    let mut count: usize = problems.iter().map(|p| p.count).sum();
    let mut worst = Tone::Plain;
    for problem in problems {
        if tone_rank(problem.tone) > tone_rank(worst) {
            worst = problem.tone;
        }
    }
    if let Some((dev_count, dev_tone)) = dev {
        count += dev_count;
        if tone_rank(dev_tone) > tone_rank(worst) {
            worst = dev_tone;
        }
    }
    (count, worst)
}

pub struct StatusButton;

impl StatusButton {
    pub fn button_label(count: usize) -> String {
        if count == 0 {
            "Status".into()
        } else {
            format!("Status {count}")
        }
    }

    pub fn width(ui: &Ui, count: usize) -> f32 {
        let s = ui.spacing();
        let id = Id::unique("status-btn-word-w");
        let word_w = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or_else(|| {
            let w = prw_ui::parts::text_width(ui.ctx(), "Status", theme::regular(theme::BODY));
            ui.ctx().data_mut(|d| d.insert_temp(id, w));
            w
        });
        let mut w = theme::ICON_BOX + s.icon_spacing + word_w + 2.0 * s.button_padding.x;
        if count > 0 {
            let count_id = Id::unique("status-btn-count-w");
            let count_w = ui
                .ctx()
                .data(|d| d.get_temp::<(usize, f32)>(count_id))
                .filter(|(k, _)| *k == count)
                .map_or_else(
                    || {
                        let cw = prw_ui::parts::text_width(
                            ui.ctx(),
                            &count.to_string(),
                            theme::semibold(theme::BODY),
                        );
                        ui.ctx().data_mut(|d| d.insert_temp(count_id, (count, cw)));
                        cw
                    },
                    |(_, cw)| cw,
                );
            w += s.icon_spacing + count_w;
        }
        w
    }

    fn popup_id() -> Id {
        Id::unique("top-bar-status-popup")
    }

    fn mark(tone: Tone) -> Icon {
        match tone {
            Tone::Red => Icon::Failed,
            Tone::Amber => Icon::Warning,
            Tone::Muted => Icon::Pending,
            Tone::Plain | Tone::Green | Tone::Blue | Tone::Violet | Tone::Teal => Icon::Fine,
        }
    }

    fn chrome_colour(t: &Palette, tone: Tone) -> Color32 {
        match tone {
            Tone::Red => t.on_chrome_tone(Tone::Red),
            Tone::Amber => t.on_chrome_tone(Tone::Amber),
            Tone::Muted => t.on_chrome_tone(Tone::Muted),
            Tone::Plain | Tone::Green | Tone::Blue | Tone::Violet | Tone::Teal => {
                t.on_chrome_tone(Tone::Green)
            }
        }
    }

    pub fn show(
        ui: &mut Ui,
        state: &State,
        count: usize,
        tone: Tone,
        mut dev_rows: Option<&mut dyn FnMut(&mut Ui)>,
    ) -> Option<Pane> {
        let t = theme::tokens(ui.ctx());
        let open = Popup::is_id_open(ui.ctx(), Self::popup_id());
        let tone_colour = Self::chrome_colour(t, tone);
        let text_colour = if count == 0 { t.on_chrome } else { tone_colour };
        let mut atoms = Atoms::new((
            Self::mark(tone).image(theme::ICON_BOX).tint(tone_colour),
            RichText::new("Status").color(text_colour),
        ));
        if count > 0 {
            atoms.push_right(
                RichText::new(count.to_string())
                    .font(theme::semibold(theme::BODY))
                    .color(text_colour),
            );
        }
        let button = prw_ui::controls::toggle_face(atoms, open, t);
        let r = ui.add(button);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, Self::button_label(count)));
        if !open && !r.clicked() {
            return None;
        }
        let ctx = ui.ctx().clone();
        let mut picked = None;
        Popup::from_toggle_button_response(&r)
            .id(Self::popup_id())
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .gap(f32::from(theme::RADIUS))
            .frame(
                Frame::popup(&ctx.global_style())
                    .fill(t.panel)
                    .stroke(Stroke::new(theme::KIT_STROKE, t.hair))
                    .inner_margin(theme::PAD_MARGIN),
            )
            .show(|ui| {
                ui.set_max_width(POPUP_WIDTH);
                ui.spacing_mut().item_spacing.y = theme::TIGHT_GAP;
                let max_height = (ctx.content_rect().height() - 80.0).clamp(160.0, 520.0);
                ScrollArea::vertical()
                    .max_height(max_height)
                    .auto_shrink([true, true])
                    .show(ui, |ui| {
                        let problems = problems(state);
                        if let Some(draw_dev) = dev_rows.as_mut() {
                            ui.label(
                                RichText::new("PR Watch")
                                    .font(theme::semibold(theme::GROUP_TEXT))
                                    .color(t.muted),
                            );
                            picked = Self::draw_problems(ui, &problems);
                            ui.add_space(theme::SECTION_GAP);
                            ui.label(
                                RichText::new("Dev tools")
                                    .font(theme::semibold(theme::GROUP_TEXT))
                                    .color(t.muted),
                            );
                            draw_dev(ui);
                        } else {
                            picked = Self::draw_problems(ui, &problems);
                        }
                    });
            });
        picked
    }

    fn draw_problems(ui: &mut Ui, problems: &[Problem]) -> Option<Pane> {
        let t = theme::tokens(ui.ctx());
        if problems.is_empty() {
            ui.label(RichText::new("Nothing needs a look").color(t.muted));
            return None;
        }
        let name_w = NAMES
            .iter()
            .map(|n| prw_ui::parts::text_width(ui.ctx(), n, theme::regular(theme::BODY)))
            .fold(theme::NO_GAP, f32::max);
        let mut picked = None;
        for problem in problems {
            if Self::draw_row(ui, problem, name_w).clicked() {
                ui.close();
                picked = Some(problem.pane);
            }
        }
        picked
    }

    fn draw_row(ui: &mut Ui, problem: &Problem, name_w: f32) -> eframe::egui::Response {
        let t = theme::tokens(ui.ctx());
        let colour = problem.tone.colour(t);
        let fill_slot = ui.painter().add(Shape::Noop);
        let inner = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::PAD;
            ui.add(Self::mark(problem.tone).image(theme::ICON_BOX).tint(colour));
            ui.horizontal(|ui| {
                ui.set_width(name_w);
                ui.label(RichText::new(problem.name).color(t.muted));
            });
            ui.label(
                RichText::new(&problem.words)
                    .font(theme::semibold(theme::BODY))
                    .color(colour),
            );
            prw_ui::parts::fill(ui);
        });
        let row = ui.interact(
            inner.response.rect,
            inner.response.id.with("press"),
            Sense::click(),
        );
        row.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("{}: {}", problem.name, problem.words),
            )
        });
        if row.hovered() || theme::forced_hover(ui.ctx()) {
            ui.painter().set(
                fill_slot,
                Shape::rect_filled(inner.response.rect, theme::corner(), t.hover),
            );
        }
        row
    }
}
