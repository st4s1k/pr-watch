use crate::app::App;
use crate::checksteps::CheckSteps;
use crate::errors::Severity;
use crate::keys::Act;
use crate::mainview::MainView;
use crate::notices::Notices;
use crate::pane::Pane;
use crate::panel::PanelAnswer;
use crate::panelstate::PanelGo;
use crate::queue::QueueBar;
use crate::slot::Slot;
use crate::thememenu::ThemeMenu;
use crate::tool::Tool;
use crate::updateline::UpdateSpot;
use eframe::egui::{
    self, Align, Color32, Frame, Layout, Margin, Panel, Popup, Pos2, Rect, Response, RichText,
    Role, Sense, Stroke, Ui, Vec2,
};
use prw_core::clock;
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;
use std::borrow::Cow;
use std::fmt::Write;

pub struct Bars<'a> {
    pub app: &'a mut App,
}

impl Bars<'_> {
    fn scope_chrome(ui: &mut Ui) {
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
    }

    pub fn top(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let frame = Frame::new()
            .fill(t.chrome)
            .inner_margin(Margin::symmetric(theme::BAR_PAD_X, theme::BAR_PAD_Y));
        Panel::top("top_bar")
            .exact_size(theme::BAR)
            .frame(frame)
            .show_separator_line(false)
            .show(ui, |ui| {
                Self::scope_chrome(ui);
                ui.horizontal_centered(|ui| {
                    self.status_chip(ui);
                    self.interval(ui);
                    self.check_now(ui);
                    self.update_spot(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.top_icons(ui);
                    });
                });
            });
    }

    fn status_chip(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let panel = &self.app.state.panel;
        let now = clock::now();
        if let Some(wait) = panel
            .answer
            .as_ref()
            .and_then(|answer| answer.state.next_change(now))
        {
            ui.ctx().request_repaint_after(wait);
        }
        let (text, colour) = match (&panel.answer, &panel.lost) {
            (Some(answer), _) => (
                Self::chip_words(answer, now),
                t.on_chrome_tone(answer.state.tone.tone()),
            ),
            (None, Some(why)) => (why.clone(), t.on_chrome_tone(Tone::Red)),
            (None, None) => ("Starting\u{2026}".to_string(), t.on_chrome_muted),
        };
        controls::dot(ui, colour, true);
        let words = RichText::new(text)
            .font(theme::semibold(theme::BODY))
            .color(t.on_chrome);
        let checking = self.app.is_checking();
        let menu = ui.menu_button(words, |ui| {
            let answer = self.app.state.panel.answer.as_ref()?;
            Some(
                CheckSteps {
                    check: &answer.check,
                    checking,
                }
                .ui(ui),
            )
        });
        if menu.inner.flatten() == Some(true) {
            self.app.act(Act::CheckNow);
        }
    }

    fn chip_words(answer: &PanelAnswer, now: i64) -> String {
        let mut words = answer.state.words(now);
        if let Some(since) = &answer.state.since {
            words.push_str(" since ");
            words.push_str(since);
        }
        Self::step_tail(answer, &mut words);
        words
    }

    fn step_tail(answer: &PanelAnswer, words: &mut String) {
        let steps = &answer.check.steps;
        let running = steps.iter().position(|step| step.state == "running");
        if let (Some(at), "Checking") = (running, answer.state.text.as_str()) {
            let _ = write!(words, " \u{b7} step {} of {}", at + 1, steps.len());
        }
    }

    fn interval(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let Some(answer) = self.app.state.panel.answer.as_ref().filter(|a| !a.off) else {
            return;
        };
        let chevron = |ui: &Ui, rect: Rect, open: bool| widgets::caret(ui, rect.center(), open);
        let picked = controls::dropdown_with(
            ui,
            "Every",
            &answer.every(),
            &answer.presets,
            &[],
            Some("How often PR Watch checks GitHub"),
            &Barred::default(),
            chevron,
        );
        let seconds = picked.and_then(|words| answer.seconds_of(&words));
        if let Some(seconds) = seconds {
            let now = ui.ctx().input(|i| i.time);
            self.app.panel_go(PanelGo::Every(seconds), ui.ctx(), now);
        }
    }

    fn version(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let Some(version) = self
            .app
            .state
            .panel
            .answer
            .as_ref()
            .map(|a| a.version.as_str())
            .filter(|v| !v.is_empty())
        else {
            return;
        };
        let button =
            prw_ui::controls::button(RichText::new(version).color(t.on_chrome_muted).monospace())
                .frame(false)
                .min_size(egui::vec2(theme::NO_GAP, theme::STATUS));
        let response = ui.add(button);
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, "What's new"));
        if widgets::tooltip(response, &format!("What's new in version {version}")).clicked() {
            let version = version.to_owned();
            self.app.open_whats_new(&version);
        }
    }

    fn check_now(&mut self, ui: &mut Ui) -> Response {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let button = prw_ui::controls::button(
            RichText::new("Check now")
                .color(t.green)
                .font(theme::semibold(theme::CHECK_NOW_TEXT)),
        )
        .fill(t.green_wash)
        .stroke(Stroke::new(theme::KIT_STROKE, t.green_edge))
        .min_size(egui::vec2(theme::NO_GAP, theme::STATUS));
        let response = ui.add_enabled(!self.app.is_checking(), button);
        if response.clicked() {
            self.app.act(Act::CheckNow);
        }
        response
    }

    fn update_spot(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let state = &mut self.app.state.update;
        if state
            .answer
            .as_ref()
            .is_some_and(|line| UpdateSpot { line }.ui(ui))
        {
            state.open();
        }
    }

    fn top_icons(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let off = self.app.state.panel.answer.as_ref().is_some_and(|a| a.off);
        let power = widgets::icon_button(
            ui,
            Icon::Power,
            if off { "Power on" } else { "Shut down" },
            false,
        );
        ui.painter().rect(
            power.rect,
            theme::corner(),
            t.red_wash,
            Stroke::new(theme::KIT_STROKE, t.red_edge),
            egui::StrokeKind::Inside,
        );
        Icon::Power.paint(
            ui,
            Rect::from_center_size(power.rect.center(), Vec2::splat(theme::POWER_ICON)),
            t.red,
        );
        if power.clicked() {
            let now = ui.ctx().input(|i| i.time);
            self.app.panel_go(PanelGo::Power, ui.ctx(), now);
        }
        ui.separator();
        if widgets::icon_button_tip(ui, Icon::Comment, "Ask", "Ask: a clean chat", false).clicked()
        {
            self.app.ask();
        }
        if widgets::icon_button(ui, Icon::Gear, "Settings", false).clicked() {
            self.app.focus_pane(Pane::Settings);
        }
        self.bell(ui);
        self.theme_button(ui);
    }

    fn bell(&mut self, ui: &mut Ui) {
        let on = self.app.state.panel.answer.as_ref().and_then(|answer| {
            answer
                .switches
                .iter()
                .find(|switch| switch.id == "notify")
                .map(|switch| switch.on)
        });
        let icon = if on == Some(true) {
            Icon::Bell
        } else {
            Icon::BellOff
        };
        let tip = match on {
            Some(true) => {
                "Notifications on: click to turn them off (a critical error always notifies)"
            }
            _ => "Notifications off: click to turn them on",
        };
        let response = widgets::icon_button_tip(ui, icon, "Notifications", tip, on == Some(true));
        if let (true, Some(on)) = (response.clicked(), on) {
            let now = ui.ctx().input(|i| i.time);
            let go = PanelGo::Switch {
                id: "notify".into(),
                on: !on,
            };
            self.app.panel_go(go, ui.ctx(), now);
        }
    }

    fn theme_button(&mut self, ui: &mut Ui) {
        let response = widgets::icon_button(ui, Icon::Moon, "Theme", false);
        let look = &self.app.state.settings.appearance.look;
        let asked = Popup::menu(&response)
            .show(|ui| ThemeMenu { look }.ui(ui))
            .and_then(|shown| shown.inner);
        if let Some(next) = asked {
            self.app.keep_look(next);
        }
    }

    pub fn notices(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let go = {
            let Some(answer) = self.app.state.panel.answer.as_ref() else {
                return;
            };
            let notices = Notices { answer };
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

    fn icon_bar_frame(ui: &Ui) -> Frame {
        Frame::new()
            .fill(theme::tokens(ui.ctx()).side)
            .inner_margin(Margin::symmetric(
                theme::ICON_BAR_PAD_X,
                theme::ICON_BAR_PAD_Y,
            ))
    }

    fn tool_at(&self, slot: Slot, at: usize) -> Option<Tool> {
        self.app.frame.slot(slot).tools.get(at).copied()
    }

    fn tool_groups(&mut self, ui: &mut Ui, top: Slot, bottom: Slot) {
        crate::profile_fn!();
        for at in 0..self.app.frame.slot(top).tools.len() {
            if let Some(tool) = self.tool_at(top, at) {
                self.tool_button(ui, top, tool);
            }
        }
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            for at in (0..self.app.frame.slot(bottom).tools.len()).rev() {
                if let Some(tool) = self.tool_at(bottom, at) {
                    self.tool_button(ui, bottom, tool);
                }
            }
        });
    }

    pub fn left_icons(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let bar = Panel::left("icon_bar")
            .exact_size(theme::ACTS)
            .frame(Self::icon_bar_frame(ui))
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::ICON_BAR_GAP;
                for view in MainView::shown(self.app.state.jira_signed_in) {
                    self.view_button(ui, *view);
                }
                ui.separator();
                self.tool_groups(ui, Slot::LeftTop, Slot::LeftBottom);
            });
        self.app
            .tool_drag
            .saw_bar(Slot::LeftTop, Slot::LeftBottom, bar.response.rect);
    }

    pub fn right_icons(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let bar = Panel::right("right_icon_bar")
            .exact_size(theme::ACTS)
            .frame(Self::icon_bar_frame(ui))
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::ICON_BAR_GAP;
                self.tool_groups(ui, Slot::RightTop, Slot::RightBottom);
            });
        self.app
            .tool_drag
            .saw_bar(Slot::RightTop, Slot::RightBottom, bar.response.rect);
    }

    fn view_button(&mut self, ui: &mut Ui, view: MainView) {
        let picked = self.app.on_screen(view.pane());
        let (name, badge) = self.view_label_and_badge(view);
        if Self::draw_icon_button(ui, view.icon(), &name, picked, badge, Sense::click()).clicked() {
            self.app.set_view(view);
        }
    }

    fn view_label_and_badge(&self, view: MainView) -> (Cow<'static, str>, Option<(String, Tone)>) {
        let waiting = match view {
            MainView::MyTickets => self
                .app
                .state
                .tickets
                .answer
                .as_ref()
                .map_or(0, |answer| answer.waiting),
            MainView::Reviews | MainView::MyPrs => 0,
        };
        if waiting > 0 {
            (
                Cow::Owned(format!("{}: {waiting} waiting", view.pane().title())),
                Some((waiting.to_string(), Tone::Amber)),
            )
        } else {
            (Cow::Borrowed(view.pane().title()), None)
        }
    }

    fn tool_button(&mut self, ui: &mut Ui, slot: Slot, tool: Tool) {
        let picked = self.app.on_screen(tool.pane());
        let (name, badge) = self.tool_label_and_badge(tool);
        let response = Self::draw_icon_button(
            ui,
            tool.icon(),
            &name,
            picked,
            badge,
            Sense::click_and_drag(),
        );
        self.app.tool_drag.saw_button(slot, tool, &response);
        if response.clicked() {
            self.app.toggle_tool(tool);
        }
    }

    fn tool_label_and_badge(&self, tool: Tool) -> (Cow<'static, str>, Option<(String, Tone)>) {
        let plain = Cow::Borrowed(tool.pane().title());
        match tool {
            Tool::Sessions => match &self.app.state.sessions.answer {
                Some(answer) if answer.rogue > 0 => (
                    Cow::Owned(answer.count_name()),
                    Some((answer.rogue.to_string(), Tone::Red)),
                ),
                Some(answer) if answer.live > 0 => (
                    Cow::Owned(answer.count_name()),
                    Some((answer.live.to_string(), Tone::Muted)),
                ),
                _ => (plain, None),
            },
            Tool::Errors => {
                let open = self.app.state.errors.open();
                let worst = self
                    .app
                    .state
                    .errors
                    .worst()
                    .map_or(Tone::Amber, Severity::tone);
                if open > 0 {
                    (
                        Cow::Owned(format!("Errors: {open} open")),
                        Some((open.to_string(), worst)),
                    )
                } else {
                    (plain, None)
                }
            }
            Tool::Repos
            | Tool::Detail
            | Tool::ReviewQueue
            | Tool::Chat
            | Tool::Logs
            | Tool::Activity
            | Tool::Recent => (plain, None),
            #[cfg(feature = "dev")]
            Tool::BuildUsage
            | Tool::Runners
            | Tool::BuildSettings
            | Tool::Jobs
            | Tool::Sources
            | Tool::BuildNotifications
            | Tool::BuildErrors
            | Tool::BuildSessions
            | Tool::Released
            | Tool::Lanes
            | Tool::Topics
            | Tool::Digs => (plain, None),
        }
    }

    fn draw_icon_button(
        ui: &mut Ui,
        icon: Icon,
        name: &str,
        picked: bool,
        badge: Option<(String, Tone)>,
        sense: Sense,
    ) -> Response {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(theme::TOOL_BUTTON), sense);
        response.widget_info(|| egui::WidgetInfo::selected(Role::Button, true, picked, name));
        if picked || response.hovered() {
            ui.painter().rect_filled(
                rect,
                theme::corner(),
                if picked { t.raised } else { t.hover },
            );
        }
        icon.paint(
            ui,
            Rect::from_center_size(rect.center(), Vec2::splat(theme::TOOL_ICON)),
            if picked { t.text } else { t.muted },
        );
        if let Some((text, tone)) = badge {
            let badge_rect = Rect::from_min_size(
                rect.right_top() + egui::vec2(theme::BADGE_INSET_X, theme::BADGE_INSET_Y),
                Vec2::splat(theme::BADGE_SIDE),
            );
            widgets::badge(ui, badge_rect, &text, tone);
        }
        widgets::tooltip(response, name)
    }

    pub fn status(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let frame = Frame::new()
            .fill(t.chrome)
            .inner_margin(Margin::symmetric(theme::BAR_PAD_X, theme::BAR_PAD_Y));
        Panel::bottom("status_bar")
            .exact_size(theme::STATUS)
            .frame(frame)
            .show_separator_line(true)
            .show(ui, |ui| {
                Self::scope_chrome(ui);
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::STATUS_GAP;
                    self.failure(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.version(ui);
                        let answer = self.app.state.queue.answer.as_ref();
                        let bars = answer.into_iter().flat_map(|a| a.queues.iter().rev());
                        let mut pressed = false;
                        for queue in bars {
                            pressed |= Self::queue_item(ui, &queue.bar).clicked();
                        }
                        if pressed {
                            self.app.set_view(MainView::Reviews);
                            self.app.focus_pane(Pane::Queue);
                        }
                    });
                });
            });
    }

    fn failure(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let red = t.on_chrome_tone(Tone::Red);
        let Some(words) = self.app.said.words() else {
            if let Some(waiting) = self.app.said.waiting() {
                ui.label(
                    RichText::new(waiting)
                        .size(theme::STATUS_TEXT)
                        .color(t.on_chrome_muted),
                );
            }
            return;
        };
        let words = RichText::new(words).size(theme::STATUS_TEXT).color(red);
        ui.label(words);
        let close = prw_ui::controls::button(RichText::new("\u{d7}").color(red))
            .frame(false)
            .min_size(egui::vec2(theme::NO_GAP, theme::STATUS));
        let response = ui.add(close);
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, "Close the failure"));
        if widgets::tooltip(response, "Close").clicked() {
            self.app.said.close();
        }
    }

    fn queue_item(ui: &mut Ui, bar: &QueueBar) -> Response {
        let t = theme::tokens(ui.ctx());
        let font = theme::regular(theme::STATUS_TEXT);
        let galley = ui
            .painter()
            .layout_no_wrap(bar.words.clone(), font, t.on_chrome_muted);
        let dot_box = theme::MARK_BOX / 2.0;
        let width = galley.size().x + theme::SMALL_GAP + dot_box;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::STATUS), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, &bar.words));
        let words = if response.hovered() {
            t.on_chrome
        } else {
            t.on_chrome_muted
        };
        let at = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, words);
        let dot = Pos2::new(rect.right() - dot_box / 2.0, rect.center().y);
        widgets::dot(ui, dot, t.on_chrome_tone(bar.tone.tone()));
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}
