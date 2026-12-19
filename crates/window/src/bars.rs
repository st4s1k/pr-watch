use crate::app::App;
use crate::iconrails::IconRails;
use crate::mainview::MainView;
use crate::notices::Notices;
use crate::statusbar::StatusBar;
use crate::tool::Tool;
use crate::topbar::TopBar;
use eframe::egui::{Color32, Frame, Panel, Stroke, Ui};
use prw_ui::theme::{self, Tone};
use std::borrow::Cow;

pub struct Bars<'a> {
    pub app: &'a mut App,
}

impl Bars<'_> {
    pub(crate) fn scope_chrome(ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let v = ui.visuals_mut();
        v.override_text_color = Some(t.on_chrome);
        v.weak_text_color = Some(t.on_chrome_muted);
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.hovered.bg_fill = t.chrome_hover;
        v.widgets.hovered.weak_bg_fill = t.chrome_hover;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.active.bg_fill = t.chrome_active;
        v.widgets.active.weak_bg_fill = t.chrome_active;
        v.widgets.active.bg_stroke = Stroke::NONE;
        v.widgets.open.bg_fill = t.chrome_active;
        v.widgets.open.weak_bg_fill = t.chrome_active;
        v.widgets.open.bg_stroke = Stroke::NONE;
        for state in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            state.fg_stroke.color = t.on_chrome;
        }
    }

    pub fn top(&mut self, ui: &mut Ui) {
        TopBar { app: self.app }.show(ui);
    }

    pub fn notices(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let go = {
            let Some(answer) = self.app.state.panel.answer.as_ref() else {
                return;
            };
            let notices = Notices {
                answer,
                plus_installing: self.app.state.panel.plus_installing(),
                plus_error: self.app.state.panel.plus_install_error(),
            };
            if !notices.any() {
                return;
            }
            Panel::top("notices")
                .frame(Frame::new().fill(theme::tokens(ui.ctx()).bg))
                .show_separator_line(false)
                .show(ui, |ui| notices.ui(ui))
                .inner
        };
        if let Some(go) = go {
            let now = ui.ctx().input(|i| i.time);
            self.app.panel_go(go, ui.ctx(), now);
        }
    }

    pub fn left_icons(&mut self, ui: &mut Ui) {
        IconRails { app: self.app }.left(ui);
    }

    pub fn right_icons(&mut self, ui: &mut Ui) {
        IconRails { app: self.app }.right(ui);
    }

    pub fn view_label_and_badge(
        &self,
        view: MainView,
    ) -> (Cow<'static, str>, Option<(String, Tone)>) {
        IconRails::view_label_and_badge_of(self.app, view)
    }

    pub fn tool_label_and_badge(&self, tool: Tool) -> (Cow<'static, str>, Option<(String, Tone)>) {
        IconRails::tool_label_and_badge_of(self.app, tool)
    }

    pub fn status(&mut self, ui: &mut Ui) {
        StatusBar { app: self.app }.show(ui);
    }
}
