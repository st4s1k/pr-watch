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
    self, Align, Frame, Layout, Margin, Panel, Popup, Pos2, Rect, Response, RichText, Role, Sense,
    Stroke, Ui, Vec2,
};
use prw_core::clock;
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;

pub struct Bars<'a> {
    pub app: &'a mut App,
}

impl Bars<'_> {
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
                ui.horizontal_centered(|ui| {
                    self.view_menu(ui);
                    self.help_menu(ui);
                    self.status_chip(ui);
                    self.interval(ui);
                    self.check_now(ui);
                    self.update_spot(ui);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.top_icons(ui)
                    });
                });
            });
    }

    fn help_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Help", |ui| {
            if ui.button("Welcome").clicked() {
                self.app.show_welcome();
                ui.close();
            }
        });
    }

    fn view_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("View", |ui| {
            if ui.button("Reset layout").clicked() {
                self.app.reset_layout();
                ui.close();
            }
            ui.separator();
            let jira = self.app.state.jira_signed_in;
            for pane in Pane::ALL
                .iter()
                .copied()
                .filter(|pane| pane.in_view_menu(jira))
            {
                let shown = self.app.on_screen(pane);
                if ui
                    .add_enabled(!shown, egui::Button::new(format!("Show {}", pane.title())))
                    .clicked()
                {
                    self.app.focus_pane(pane);
                    ui.close();
                }
            }
        });
    }

    fn status_chip(&mut self, ui: &mut Ui) {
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
                format!(
                    "{}{}{}",
                    answer.state.words(now),
                    answer
                        .state
                        .since
                        .as_ref()
                        .map_or(String::new(), |since| format!(" since {since}")),
                    Self::step_tail(answer)
                ),
                answer.state.tone.tone().colour(t),
            ),
            (None, Some(why)) => (why.clone(), t.red),
            (None, None) => ("Starting\u{2026}".to_string(), t.muted),
        };
        controls::dot(ui, colour, true);
        let words = RichText::new(text).font(theme::semibold(theme::BODY));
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

    fn step_tail(answer: &PanelAnswer) -> String {
        let steps = &answer.check.steps;
        match steps.iter().position(|step| step.state == "running") {
            Some(at) if answer.state.text == "Checking" => {
                format!(" \u{b7} step {} of {}", at + 1, steps.len())
            }
            _ => String::new(),
        }
    }

    fn interval(&mut self, ui: &mut Ui) {
        let Some(answer) = self.app.state.panel.answer.as_ref().filter(|a| !a.off) else {
            return;
        };
        let options: Vec<String> = answer.presets.iter().map(|p| p.text.clone()).collect();
        let chevron = |ui: &Ui, rect: Rect, open: bool| widgets::caret(ui, rect.center(), open);
        let picked = controls::dropdown_with(
            ui,
            "Every",
            &answer.every(),
            &options,
            &[],
            Some("How often PR Watch checks GitHub"),
            &Barred::default(),
            chevron,
        );
        let seconds = picked.and_then(|words| {
            answer
                .presets
                .iter()
                .find(|preset| preset.text == words)
                .map(|preset| preset.seconds)
        });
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
            .map(|a| a.version.clone())
            .filter(|v| !v.is_empty())
        else {
            return;
        };
        let button = egui::Button::new(RichText::new(&version).color(t.muted).monospace())
            .frame(false)
            .min_size(egui::vec2(theme::NO_GAP, theme::STATUS));
        let response = ui.add(button);
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, "What's new"));
        if response
            .on_hover_text(format!("What's new in version {version}"))
            .clicked()
        {
            self.app.open_whats_new(&version);
        }
    }

    fn check_now(&mut self, ui: &mut Ui) -> Response {
        let t = theme::tokens(ui.ctx());
        let button = egui::Button::new(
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
        let response = widgets::icon_button(ui, icon, "Notifications", on == Some(true));
        let response = response.on_hover_text(match on {
            Some(true) => {
                "Notifications on: click to turn them off (a critical error always notifies)"
            }
            _ => "Notifications off: click to turn them on",
        });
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
        let look = self.app.state.settings.appearance.look.clone();
        let asked = Popup::menu(&response)
            .show(|ui| ThemeMenu { look: &look }.ui(ui))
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

    fn tool_groups(&mut self, ui: &mut Ui, top: Slot, bottom: Slot) {
        let upper = self.app.frame.slot(top).tools.clone();
        for tool in upper {
            self.tool_button(ui, tool);
        }
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            let lower = self.app.frame.slot(bottom).tools.clone();
            for tool in lower.into_iter().rev() {
                self.tool_button(ui, tool);
            }
        });
    }

    pub fn left_icons(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        Panel::left("icon_bar")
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
    }

    pub fn right_icons(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        Panel::right("right_icon_bar")
            .exact_size(theme::ACTS)
            .frame(Self::icon_bar_frame(ui))
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::ICON_BAR_GAP;
                self.tool_groups(ui, Slot::RightTop, Slot::RightBottom);
            });
    }

    fn view_button(&mut self, ui: &mut Ui, view: MainView) {
        let picked = self.app.on_screen(view.pane());
        let (name, badge) = self.view_label_and_badge(view);
        if self
            .draw_icon_button(ui, view.icon(), &name, picked, badge)
            .clicked()
        {
            self.app.set_view(view);
        }
    }

    fn view_label_and_badge(&self, view: MainView) -> (String, Option<(String, Tone)>) {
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
                format!("{}: {waiting} waiting", view.pane().title()),
                Some((waiting.to_string(), Tone::Amber)),
            )
        } else {
            (view.pane().title().to_string(), None)
        }
    }

    fn tool_button(&mut self, ui: &mut Ui, tool: Tool) {
        let picked = self.app.on_screen(tool.pane());
        let (name, badge) = self.tool_label_and_badge(tool);
        if self
            .draw_icon_button(ui, tool.icon(), &name, picked, badge)
            .clicked()
        {
            self.app.toggle_tool(tool);
        }
    }

    fn tool_label_and_badge(&self, tool: Tool) -> (String, Option<(String, Tone)>) {
        match tool {
            Tool::Repos => (
                tool.pane().title().to_string(),
                Some(("2".to_string(), Tone::Amber)),
            ),
            Tool::Sessions => match &self.app.state.sessions.answer {
                Some(answer) if answer.rogue > 0 => (
                    answer.count_name(),
                    Some((answer.rogue.to_string(), Tone::Red)),
                ),
                Some(answer) if answer.live > 0 => (
                    answer.count_name(),
                    Some((answer.live.to_string(), Tone::Muted)),
                ),
                _ => (tool.pane().title().to_string(), None),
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
                        format!("Errors: {open} open"),
                        Some((open.to_string(), worst)),
                    )
                } else {
                    (tool.pane().title().to_string(), None)
                }
            }
            Tool::Detail
            | Tool::ReviewQueue
            | Tool::Chat
            | Tool::Logs
            | Tool::Activity
            | Tool::Recent => (tool.pane().title().to_string(), None),
        }
    }

    fn draw_icon_button(
        &self,
        ui: &mut Ui,
        icon: Icon,
        name: &str,
        picked: bool,
        badge: Option<(String, Tone)>,
    ) -> Response {
        let t = theme::tokens(ui.ctx());
        let (rect, response) =
            ui.allocate_exact_size(Vec2::splat(theme::TOOL_BUTTON), Sense::click());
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
        response.on_hover_text(name)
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
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::STATUS_GAP;
                    if !self.app.said.is_empty() {
                        ui.label(
                            RichText::new(self.app.said.as_str())
                                .size(theme::STATUS_TEXT)
                                .color(t.muted),
                        );
                    }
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

    fn queue_item(ui: &mut Ui, bar: &QueueBar) -> Response {
        let t = theme::tokens(ui.ctx());
        let font = theme::regular(theme::STATUS_TEXT);
        let galley = ui
            .painter()
            .layout_no_wrap(bar.words.clone(), font, t.muted);
        let dot_box = theme::MARK_BOX / 2.0;
        let width = galley.size().x + theme::SMALL_GAP + dot_box;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::STATUS), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, &bar.words));
        let words = if response.hovered() { t.text } else { t.muted };
        let at = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, words);
        let dot = Pos2::new(rect.right() - dot_box / 2.0, rect.center().y);
        widgets::dot(ui, dot, bar.tone.tone().colour(t));
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}
