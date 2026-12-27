use std::time::Duration;

use eframe::egui::{self, Pos2, RichText, Role, Sense, Stroke, Ui, WidgetInfo};
use prw_types::clock;
use prw_ui::controls;
use prw_ui::theme;
use prw_ui::widgets;

use crate::cardouts::Outs;
use crate::myprs::CardStep;

pub const WATCH_TIP: &str = "Watch it work; closing leaves it running";
const DOT_COL: f32 = 14.0;

pub struct LiveLine;

impl LiveLine {
    pub fn show(ui: &mut Ui, steps: &[CardStep], outs: &mut Outs) {
        let Some(step) = steps
            .iter()
            .find(|step| step.is_active() && !step.doing.is_empty())
        else {
            return;
        };
        ui.add_space(theme::ROW_GAP);
        let t = theme::tokens(ui.ctx());
        let (age, ticks) = step.shown_doing_age(clock::now());
        if let Some(wait) = ticks {
            ui.ctx().request_repaint_after(wait);
        }
        let said = step.shown_said();
        let watch = step.watch();
        let font = theme::regular(theme::BODY);
        let avail = (ui.available_width() - DOT_COL).max(theme::NO_GAP);
        let age_text = if age.is_empty() {
            String::new()
        } else {
            format!(" \u{b7} {age}")
        };
        let age_galley = (!age_text.is_empty())
            .then(|| ui.painter().layout_no_wrap(age_text, font.clone(), t.muted));
        let age_w = age_galley.as_ref().map_or(0.0, |g| g.size().x);
        let action_max = (avail - age_w).max(theme::NO_GAP);
        let action_galley = widgets::truncated(ui, &step.doing, font.clone(), t.text, action_max);
        let said_galley =
            said.map(|words| widgets::truncated(ui, words, font.clone(), t.faint, avail));

        let mut tip: Vec<&str> = Vec::new();
        if action_galley.elided {
            tip.push(&step.doing);
        }
        if said_galley.as_ref().is_some_and(|galley| galley.elided) {
            tip.extend(said);
        }

        let row1_h = action_galley.size().y.max(theme::ROW);
        let total_h = match &said_galley {
            Some(galley) => row1_h + theme::TIGHT_GAP + galley.size().y,
            None => row1_h,
        };
        let row1_w = DOT_COL + action_galley.size().x + age_w;
        let total_w = match &said_galley {
            Some(galley) => row1_w.max(DOT_COL + galley.size().x),
            None => row1_w,
        };
        let sense = if watch.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(total_w, total_h), sense);
        let response = if watch.is_some() {
            response.widget_info(|| WidgetInfo::labeled(Role::Link, true, step.doing.as_str()));
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, step.doing.as_str()));
            response
        };
        let hovered = watch.is_some() && (response.hovered() || theme::forced_hover(ui.ctx()));

        let dot_cy = rect.top() + row1_h / 2.0;
        let reduced = theme::reduced_motion(ui.ctx());
        let alpha = controls::breath_alpha(ui.input(|i| i.time), reduced);
        ui.painter().circle_filled(
            Pos2::new(rect.left() + 4.0, dot_cy),
            3.0,
            t.blue.gamma_multiply(alpha),
        );
        if !reduced && ui.is_rect_visible(rect) {
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        }

        let action_pos = Pos2::new(rect.left() + DOT_COL, dot_cy - action_galley.size().y / 2.0);
        let action_w = action_galley.size().x;
        let action_bottom = action_pos.y + action_galley.size().y;
        ui.painter().galley(action_pos, action_galley, t.text);
        if hovered {
            ui.painter().hline(
                action_pos.x..=(action_pos.x + action_w),
                action_bottom,
                Stroke::new(theme::KIT_STROKE, t.text),
            );
        }
        if let Some(galley) = age_galley {
            let age_pos = Pos2::new(action_pos.x + action_w, dot_cy - galley.size().y / 2.0);
            ui.painter().galley(age_pos, galley, t.muted);
        }
        if let Some(galley) = said_galley {
            let said_pos = Pos2::new(
                rect.left() + DOT_COL,
                rect.top() + row1_h + theme::TIGHT_GAP,
            );
            ui.painter().galley(said_pos, galley, t.faint);
        }

        if watch.is_some() {
            tip.push(WATCH_TIP);
        }
        let response = widgets::tooltip(response, &tip.join("\n"));
        if response.clicked() {
            *outs.watch = watch;
        }
    }

    pub fn step_fact(ui: &mut Ui, step: &CardStep, outs: &mut Outs) {
        let t = theme::tokens(ui.ctx());
        let (fact, ticks) = step.shown_fact(clock::now());
        if let Some(wait) = ticks {
            ui.ctx().request_repaint_after(wait);
        }
        if fact.is_empty() {
            return;
        }
        if let Some(watch) = step.watch() {
            let font = theme::regular(theme::BODY);
            let galley = widgets::truncated(
                ui,
                &fact,
                font,
                t.blue,
                ui.available_width().max(theme::NO_GAP),
            );
            let tip = if galley.elided {
                format!("{fact}\n{WATCH_TIP}")
            } else {
                WATCH_TIP.to_string()
            };
            let size = egui::vec2(galley.size().x, galley.size().y.max(theme::ROW));
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Link, true, fact.as_str()));
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            let hovered = response.hovered() || theme::forced_hover(ui.ctx());
            let pos = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
            let width = galley.size().x;
            let bottom = pos.y + galley.size().y;
            ui.painter().galley(pos, galley, t.blue);
            if hovered {
                ui.painter().hline(
                    pos.x..=(pos.x + width),
                    bottom,
                    Stroke::new(theme::KIT_STROKE, t.blue),
                );
            }
            let response = widgets::tooltip(response, &tip);
            if response.clicked() {
                *outs.watch = Some(watch);
            }
            return;
        }
        if step.is_active() {
            ui.label(RichText::new(fact).color(t.blue));
        } else if step.url.is_empty() {
            ui.label(RichText::new(fact).color(t.muted));
        } else {
            controls::web_link(ui, &fact, &step.url);
        }
    }
}
