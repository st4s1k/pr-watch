use crate::ask::Ask;
use crate::cardquestion::CardQuestions;
use crate::detail::criterion;
use crate::folds::Folds;
use crate::inplace::InPlace;
use crate::myprs::PlanCriterion;
use crate::openterminal::OpenTerminal;
use crate::pending::{Control, Intent, Pending};
use crate::prw::{CardAction, TicketPress};
use crate::rowactions::{RowAction, Show};
use crate::sessions::Watch;
use crate::ticketasks::TicketAsks;
use crate::tickets::{TicketRow, Work, WorkPart};
use eframe::egui::{
    Align, Color32, Label, Layout, Pos2, Rect, Response, RichText, Role, Sense, Ui, UiBuilder,
    Vec2, WidgetInfo,
};
use prw_types::StateVersion;
use prw_ui::controls;
use prw_ui::stepbar::{step_bar, step_parts, Seg};
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

type Ink = fn(&Palette) -> Color32;

const BAR: &str = "Ticket steps";

const AUTO: &str = "Fully automatic";
const MARK_W: f32 = 8.0;
const MARK_H: f32 = 4.0;

const PARTS: [(&str, Seg, Ink, bool); 3] = [
    ("done", Seg::Done, |t| t.green, false),
    ("run", Seg::Now, |t| t.blue, true),
    ("you", Seg::Held, |t| t.amber, true),
];

fn seg_of(part: &WorkPart) -> Seg {
    PARTS
        .iter()
        .find(|(state, ..)| *state == part.state)
        .map_or(Seg::Wait, |(_, seg, ..)| *seg)
}

fn name_of(part: &WorkPart, t: &Palette) -> RichText {
    match PARTS.iter().find(|(state, ..)| *state == part.state) {
        Some((state, _, ink, bold)) => {
            let words = if *state == "done" {
                format!("{} ✓", part.name)
            } else {
                part.name.clone()
            };
            let words = RichText::new(words).color(ink(t));
            if *bold {
                words.font(theme::semibold(theme::BODY))
            } else {
                words
            }
        }
        None => RichText::new(&part.name).color(t.faint),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pressed {
    Action(usize),
    Auto(bool),
    Watch(Watch),
    Ticket(CardAction),
    Show(Show),
}

pub struct CardDrawn {
    pub pressed: Option<Pressed>,
    pub plan_rect: Option<Rect>,
}

pub struct TicketCardView<'a> {
    pub row: &'a TicketRow,
    pub version: StateVersion,
    pub depth: u8,
    pub actions: &'a [RowAction<'a>],
    pub pending: &'a Pending,
}

impl TicketCardView<'_> {
    pub fn show(
        &self,
        ui: &mut Ui,
        asking: &mut Option<Ask>,
        folds: &mut Folds,
        asks: &mut TicketAsks,
    ) -> CardDrawn {
        crate::profile_fn!();
        let mut pressed = None;
        let mut plan_rect = None;
        ui.add_space(theme::ROW_GAP);
        ui.horizontal_top(|ui| {
            ui.add_space(theme::PAD + f32::from(self.depth + 1) * theme::TREE_STEP);
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width() - theme::PAD);
                ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
                let asked = self.row.card.as_ref().and_then(|card| {
                    let questions = CardQuestions {
                        row: self.row,
                        version: self.version,
                        pending: self.pending,
                    };
                    questions.show(ui, card, folds, asks)
                });
                self.wait_line(ui);
                if self.row.card.is_some() {
                    let fold_key = Folds::ticket_part(&self.row.key, "plan");
                    let mut open = folds.open(&fold_key, false);
                    let (rect, response) = Self::plan_line(ui, self.row, &mut open);
                    if response.clicked() {
                        folds.keep(&fold_key, open);
                    }
                    plan_rect = Some(rect);
                    if open {
                        let opened = ui
                            .horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                                ui.add_space(theme::TREE_STEP);
                                ui.vertical(|ui| self.opened_plan(ui, asking)).inner
                            })
                            .inner;
                        pressed = asked.or(opened);
                    } else {
                        pressed = asked;
                    }
                } else {
                    if let Some(work) = &self.row.work {
                        Self::steps(ui, work);
                    }
                    let foot = self.foot(ui, asking);
                    pressed = asked.or(foot);
                }
            });
        });
        ui.add_space(theme::ROW_GAP);
        CardDrawn { pressed, plan_rect }
    }

    fn opened_plan(&self, ui: &mut Ui, asking: &mut Option<Ask>) -> Option<Pressed> {
        ui.spacing_mut().item_spacing.x = theme::GAP.x;
        if let Some(work) = &self.row.work {
            Self::steps(ui, work);
        }
        self.plan(ui);
        let auto = self.flow(ui);
        let foot = self.foot(ui, asking);
        auto.map(Pressed::Auto).or(foot)
    }

    fn plan_line(ui: &mut Ui, row: &TicketRow, open: &mut bool) -> (Rect, Response) {
        let t = theme::tokens(ui.ctx());
        let criteria = row
            .card
            .as_ref()
            .map_or(&[][..], |card| card.criteria.as_slice());
        let label = match criteria.len() {
            0 => "Plan".to_string(),
            1 => "Plan \u{b7} 1 item".to_string(),
            n => format!("Plan \u{b7} {n} items"),
        };
        let (rect, response) = ui.allocate_exact_size(
            eframe::egui::vec2(ui.available_width(), theme::SUB_ROW),
            Sense::click(),
        );
        if response.clicked() {
            *open = !*open;
        }
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, *open, &label));
        if response.hovered() || theme::forced_hover(ui.ctx()) {
            ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
        }
        widgets::caret(
            ui,
            Pos2::new(rect.left() + theme::CARET / 2.0, rect.center().y),
            *open,
        );
        let mut x = rect.left() + theme::CARET + theme::TIGHT_GAP;
        let label_galley =
            ui.painter()
                .layout_no_wrap(label, theme::semibold(theme::SUB_TEXT), t.text);
        let label_w = label_galley.size().x;
        ui.painter().galley(
            Pos2::new(x, rect.center().y - label_galley.size().y / 2.0),
            label_galley,
            t.text,
        );
        x += label_w + theme::SMALL_GAP;
        let summary = Self::progress_summary(criteria, row.work.as_ref());
        if !summary.is_empty() && x < rect.right() {
            let room = (rect.right() - x).max(theme::NO_GAP);
            let sum_galley =
                widgets::truncated(ui, summary, theme::regular(theme::SUB_TEXT), t.muted, room);
            let sum_w = sum_galley.size().x;
            ui.painter().galley(
                Pos2::new(x, rect.center().y - sum_galley.size().y / 2.0),
                sum_galley,
                t.muted,
            );
            x += sum_w + theme::SMALL_GAP;
        }
        let marks = Self::progress_marks(criteria, row.work.as_ref(), t);
        for colour in marks {
            if x + MARK_W > rect.right() {
                break;
            }
            let pill = Rect::from_min_size(
                Pos2::new(x, rect.center().y - MARK_H / 2.0),
                Vec2::new(MARK_W, MARK_H),
            );
            ui.painter()
                .rect_filled(pill, theme::STEP_BAR_CORNER, colour);
            x += MARK_W + theme::STEP_BAR_GAP;
        }
        (rect, response)
    }

    pub(crate) fn progress_summary(criteria: &[PlanCriterion], work: Option<&Work>) -> String {
        if !criteria.is_empty() {
            let done = criteria.iter().filter(|c| c.status == "done").count();
            let testing = criteria
                .iter()
                .filter(|c| c.status == "test written")
                .count();
            let mut parts = Vec::new();
            if done > 0 {
                parts.push(format!("{done} done"));
            }
            if testing > 0 {
                parts.push(format!("{testing} testing"));
            }
            return parts.join(" \u{b7} ");
        }
        let Some(work) = work else {
            return String::new();
        };
        let done = work.parts.iter().filter(|p| p.state == "done").count();
        if done > 0 {
            format!("{done} of {} steps", work.parts.len())
        } else {
            String::new()
        }
    }

    fn progress_marks(
        criteria: &[PlanCriterion],
        work: Option<&Work>,
        t: &Palette,
    ) -> Vec<Color32> {
        if !criteria.is_empty() {
            return criteria
                .iter()
                .map(|c| match c.status.as_str() {
                    "done" => t.green,
                    "test written" => t.blue,
                    _ => t.edge,
                })
                .collect();
        }
        work.map(|w| {
            w.parts
                .iter()
                .map(|part| match part.state.as_str() {
                    "done" => t.green,
                    "run" => t.blue,
                    "you" => t.amber,
                    _ => t.edge,
                })
                .collect()
        })
        .unwrap_or_default()
    }

    fn wait_line(&self, ui: &mut Ui) {
        let Some(card) = self
            .row
            .card
            .as_ref()
            .filter(|card| !card.say.is_empty() && !card.href.is_empty())
        else {
            return;
        };
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::STATUS_DOT_GAP;
            controls::dot(ui, t.muted, true);
            let response = ui.add(
                eframe::egui::Label::new(
                    RichText::new(&card.say)
                        .font(theme::regular(theme::SUB_TEXT))
                        .color(t.muted),
                )
                .sense(Sense::click()),
            );
            let response = widgets::tooltip(response, &card.href);
            if response.clicked() {
                ui.ctx()
                    .open_url(eframe::egui::OpenUrl::new_tab(&card.href));
            }
        });
    }

    pub(crate) fn steps(ui: &mut Ui, work: &Work) {
        let t = theme::tokens(ui.ctx());
        let segs: Vec<Seg> = work.parts.iter().map(seg_of).collect();
        let bar = step_bar(ui, BAR, &segs).rect;
        let size = Vec2::new(bar.width(), theme::CONTROL_HIGH);
        let (names, _) = ui.allocate_exact_size(size, Sense::hover());
        for (place, part) in step_parts(names, work.parts.len()).zip(&work.parts) {
            let room = place.width() + theme::STEP_BAR_GAP - theme::SMALL_GAP;
            let place = place.with_max_x(place.left() + room.max(theme::NO_GAP));
            let place = UiBuilder::new()
                .max_rect(place)
                .layout(Layout::left_to_right(Align::Center));
            ui.new_child(place)
                .add(Label::new(name_of(part, t)).truncate());
        }
    }

    fn plan(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let Some(card) = &self.row.card else {
            return;
        };
        CardQuestions::heading(ui, "Plan");
        for item in &card.criteria {
            criterion(ui, item);
        }
        if card.criteria.is_empty() && !card.empty.is_empty() {
            ui.label(RichText::new(&card.empty).color(t.muted));
        }
    }

    fn flow(&self, ui: &mut Ui) -> Option<bool> {
        let card = self.row.card.as_ref()?;
        Self::auto_switch(ui, &self.row.key, card.prs.full, self.pending)
    }

    pub(crate) fn auto_switch(
        ui: &mut Ui,
        key: &str,
        full: bool,
        pending: &Pending,
    ) -> Option<bool> {
        let t = theme::tokens(ui.ctx());
        let mut on = match pending.intent(&Control::TicketAuto, key) {
            Some(Intent::On(on)) => on,
            _ => full,
        };
        let waits = pending.waits(&Control::TicketAuto, key);
        let mut pressed = None;
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new(AUTO).color(t.muted));
            let switch = widgets::pending(ui, waits, |ui| {
                widgets::switch(ui, &mut on, AUTO).labelled_by(label.id)
            });
            if switch.changed() {
                pressed = Some(on);
            }
        });
        if let Some(why) = pending.reason(&Control::TicketAuto, key) {
            widgets::refused(ui, why);
        }
        pressed
    }

    fn session(&self) -> Option<&Watch> {
        self.row.card.as_ref().and_then(|card| card.term.as_ref())
    }

    fn foot(&self, ui: &mut Ui, asking: &mut Option<Ask>) -> Option<Pressed> {
        let stop = self.row.stop
            && self.row.stop_ask.is_some()
            && !self.actions.iter().any(RowAction::is_stop);
        let session = self.session();
        let providers: Vec<_> = self
            .row
            .card
            .as_ref()
            .filter(|card| card.both_providers)
            .map(|card| {
                card.sessions
                    .iter()
                    .filter(|s| !s.cli_name.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if !stop && session.is_none() && self.actions.is_empty() && providers.is_empty() {
            return None;
        }
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            let mut pressed = None;
            if stop {
                self.stop(ui, asking);
            }
            if let Some(shown) = session.and_then(|session| (OpenTerminal { session }).show(ui)) {
                pressed = Some(Pressed::Watch(shown));
            }
            for (n, action) in self.actions.iter().enumerate() {
                if action.worded().show(ui, self.pending) {
                    pressed = Some(Pressed::Action(n));
                }
            }
            if !providers.is_empty() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::NO_GAP;
                    for (idx, chip) in providers.iter().enumerate() {
                        if idx > 0 {
                            ui.label(RichText::new(" → ").color(t.faint));
                        }
                        let tip = if chip.cli_why.is_empty() {
                            &chip.cli_name
                        } else {
                            &chip.cli_why
                        };
                        ui.label(RichText::new(&chip.cli_name).color(t.muted))
                            .on_hover_text(tip);
                    }
                });
            }
            pressed
        })
        .inner
    }

    fn stop(&self, ui: &mut Ui, asking: &mut Option<Ask>) {
        let Some(ask) = &self.row.stop_ask else {
            return;
        };
        let action = CardAction::Ticket {
            key: self.row.key.clone(),
            version: Some(self.version),
            press: TicketPress::Stop,
        };
        let place = InPlace::of(self.pending, &action);
        if !place.draw(ui) && widgets::stop_link(ui, "Stop").clicked() {
            *asking = Some(Ask::new(&ask.title, &ask.sub, "Stop", action));
        }
        place.reason(ui);
    }
}
