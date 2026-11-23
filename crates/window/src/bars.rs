// The three bars around the tiles: the top bar (View and Help menus, status, Check now, icons), the icon bar that picks
// the sidebar's view, and the status bar. They are fixed; only what is inside the tiles can be moved.
use crate::app::App;
use crate::checksteps::CheckSteps;
use crate::errors::Severity;
use crate::keys::Act;
use crate::notices::Notices;
use crate::pane::Pane;
use crate::panel::PanelAnswer;
use crate::panelstate::PanelGo;
use crate::queue::QueueBar;
use crate::state::SidebarView;
use crate::thememenu::ThemeMenu;
use crate::updateline::UpdateSpot;
use eframe::egui::{
    self, Align, Frame, Layout, Margin, Panel, Popup, Pos2, Rect, Response, RichText, Role, Sense,
    Stroke, Ui, Vec2,
};
use prw_ui::controls::{self, Barred};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;

/// The bars, over the app they act on
pub struct Bars<'a> {
    pub app: &'a mut App,
}

impl Bars<'_> {
    pub fn top(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let frame = Frame::new()
            .fill(t.chrome)
            .inner_margin(Margin::symmetric(10, 0));
        Panel::top("top_bar")
            .exact_size(theme::BAR)
            .frame(frame)
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("PR Watch").font(theme::semibold(theme::BODY)));
                    self.version(ui);
                    ui.label(RichText::new("Sample data").color(t.muted));
                    ui.separator();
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

    /// Help: Welcome, which brings the Welcome tab back and reads what is missing again
    fn help_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Help", |ui| {
            if ui.button("Welcome").clicked() {
                self.app.show_welcome();
                ui.close();
            }
        });
    }

    /// View: Reset layout, and a row to bring back each pane that was closed (Welcome has its own place in Help, My
    /// tickets only shows while Jira is signed in)
    fn view_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("View", |ui| {
            if ui.button("Reset layout").clicked() {
                self.app.reset_layout();
                ui.close();
            }
            ui.separator();
            let jira = self.app.state.jira_signed_in;
            for pane in Pane::ALL.into_iter().filter(|pane| pane.in_view_menu(jira)) {
                let shown = self.app.tree.tiles.find_pane(&pane).is_some();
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

    /// The state `prw` gives ("2 min ago", "Shut down since 21:50", "Checking · step 2 of 4") with a dot in its colour. It opens the
    /// check's steps.
    fn status_chip(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let panel = &self.app.state.panel;
        let (text, colour) = match (&panel.answer, &panel.lost) {
            (Some(answer), _) => (
                format!(
                    "{}{}{}",
                    answer.state.text,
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
            (None, None) => ("Starting…".to_string(), t.muted),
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

    /// " · step 2 of 4" while a check runs.
    fn step_tail(answer: &PanelAnswer) -> String {
        let steps = &answer.check.steps;
        match steps.iter().position(|step| step.state == "running") {
            Some(at) if answer.state.text == "Checking" => {
                format!(" · step {} of {}", at + 1, steps.len())
            }
            _ => String::new(),
        }
    }

    /// The check interval's choices, as the panel gives them: manual, 1 min and so on; the one in force shows.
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

    /// The version this copy runs; a press opens What's new.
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
        let button =
            egui::Button::new(RichText::new(&version).color(t.muted).monospace()).frame(false);
        let response = ui.add(button);
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, "What's new"));
        if response
            .on_hover_text(format!("What's new in version {version}"))
            .clicked()
        {
            self.app.open_whats_new(&version);
        }
    }

    /// The "Check now" button: a green wash with a green edge. It runs a check of everything now, as Cmd/Ctrl+R does,
    /// and waits while one runs.
    fn check_now(&mut self, ui: &mut Ui) -> Response {
        let t = theme::tokens(ui.ctx());
        let button = egui::Button::new(
            RichText::new("Check now")
                .color(t.green)
                .font(theme::semibold(12.5)),
        )
        .fill(t.green_wash)
        .stroke(Stroke::new(1.0, t.green_edge))
        .min_size(egui::vec2(0.0, 24.0));
        let response = ui.add_enabled(!self.app.is_checking(), button);
        if response.clicked() {
            self.app.act(Act::CheckNow);
        }
        response
    }

    /// The update line, or the Update button, when `prw` says a release is found; a press opens its dialog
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
            Stroke::new(1.0, t.red_edge),
            egui::StrokeKind::Inside,
        );
        Icon::Power.paint(
            ui,
            Rect::from_center_size(power.rect.center(), Vec2::splat(14.0)),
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
        let bottom_shown = self
            .app
            .tree
            .tiles
            .find_pane(&Pane::Recent)
            .is_some_and(|id| self.app.tree.is_visible(id));
        if widgets::icon_button(ui, Icon::BottomPanel, "Bottom panel", bottom_shown).clicked() {
            self.app.toggle_bottom();
        }
    }

    /// The bell: Notifications on or off, as the panel's own switch; it lights while they are on, and is crossed while they are off.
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

    /// The theme button: the mode and the theme of each side, kept at once.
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

    /// The notices under the top bar, when there are any: a pause note and a banner.
    pub fn notices(&mut self, ui: &mut Ui) {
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

    /// The icon bar: it picks what the sidebar shows
    pub fn icons(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let frame = Frame::new()
            .fill(t.side)
            .inner_margin(Margin::symmetric(5, 6));
        Panel::left("icon_bar")
            .exact_size(theme::ACTS)
            .frame(frame)
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let open = self.app.state.errors.open();
                let worst = self.app.state.errors.worst();
                for view in SidebarView::shown(self.app.state.jira_signed_in)
                    .iter()
                    .copied()
                {
                    let picked = self.app.state.sidebar == view;
                    let name = if view == SidebarView::Errors && open > 0 {
                        format!("Errors: {open} open")
                    } else {
                        view.title().to_string()
                    };
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, picked, name.as_str())
                    });
                    if picked || response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            theme::corner(),
                            if picked { t.raised } else { t.hover },
                        );
                    }
                    view.icon().paint(
                        ui,
                        Rect::from_center_size(rect.center(), Vec2::splat(theme::ICON + 2.0)),
                        if picked { t.text } else { t.muted },
                    );
                    let (count, tone) = match view {
                        SidebarView::Repos => ("2".to_string(), Tone::Amber),
                        SidebarView::Errors if open > 0 => {
                            (open.to_string(), worst.map_or(Tone::Amber, Severity::tone))
                        }
                        SidebarView::Errors
                        | SidebarView::MyPrs
                        | SidebarView::MyTickets
                        | SidebarView::Activity => (String::new(), Tone::Plain),
                    };
                    if !count.is_empty() {
                        let badge = Rect::from_min_size(
                            rect.right_top() + egui::vec2(-9.0, -3.0),
                            egui::vec2(13.0, 13.0),
                        );
                        widgets::badge(ui, badge, &count, tone);
                    }
                    if response.on_hover_text(view.title()).clicked() {
                        self.app.state.sidebar = view;
                        self.app.focus_pane(Pane::Sidebar);
                    }
                }
            });
    }

    pub fn status(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let frame = Frame::new()
            .fill(t.chrome)
            .inner_margin(Margin::symmetric(10, 0));
        Panel::bottom("status_bar")
            .exact_size(theme::STATUS)
            .frame(frame)
            .show_separator_line(true)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    if !self.app.said.is_empty() {
                        ui.label(
                            RichText::new(self.app.said.as_str())
                                .size(theme::STATUS_TEXT)
                                .color(t.muted),
                        );
                    }
                    if Self::status_item(ui, Some(Icon::BottomPanel), "Logs", "Logs", None)
                        .clicked()
                    {
                        self.app.focus_pane(Pane::Logs);
                    }
                    if Self::status_item(ui, Some(Icon::Activity), "Activity", "Activity", None)
                        .clicked()
                    {
                        self.app.focus_pane(Pane::Activity);
                    }
                    let (count, name) = match &self.app.state.sessions.answer {
                        Some(answer) if answer.rogue > 0 => {
                            (Some((answer.rogue, Tone::Red)), answer.count_name())
                        }
                        Some(answer) if answer.live > 0 => {
                            (Some((answer.live, Tone::Muted)), answer.count_name())
                        }
                        _ => (None, "Sessions".to_string()),
                    };
                    if Self::status_item(ui, Some(Icon::Repos), "Sessions", &name, count).clicked()
                    {
                        self.app.focus_pane(Pane::Sessions);
                    }
                    let open = self.app.state.errors.open();
                    let worst = self
                        .app
                        .state
                        .errors
                        .worst()
                        .map_or(Tone::Amber, Severity::tone);
                    let count = (open > 0).then_some((open, worst));
                    let name = if open > 0 {
                        format!("Errors: {open} open")
                    } else {
                        "Errors".to_string()
                    };
                    if Self::status_item(ui, Some(Icon::Warning), "Errors", &name, count).clicked()
                    {
                        self.app.focus_pane(Pane::Errors);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let answer = self.app.state.queue.answer.as_ref();
                        let bars = answer.into_iter().flat_map(|a| a.queues.iter().rev());
                        let mut pressed = false;
                        for queue in bars {
                            pressed |= Self::queue_item(ui, &queue.bar).clicked();
                        }
                        if pressed {
                            self.app.focus_pane(Pane::Queue);
                        }
                    });
                });
            });
    }

    /// One item of the status bar: a small icon, its words, and a count in its tone when there is one. `name` is what a
    /// screen reader says of it.
    fn status_item(
        ui: &mut Ui,
        icon: Option<Icon>,
        text: &str,
        name: &str,
        count: Option<(usize, Tone)>,
    ) -> Response {
        let t = theme::tokens(ui.ctx());
        let font = theme::regular(theme::STATUS_TEXT);
        let galley = ui.painter().layout_no_wrap(text.to_owned(), font, t.muted);
        let width = 16.0 + galley.size().x + if count.is_some() { 22.0 } else { 0.0 };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::STATUS), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        let colour = match count {
            _ if response.hovered() => t.text,
            Some((_, tone)) => tone.colour(t),
            None => t.muted,
        };
        if let Some(icon) = icon {
            icon.paint(
                ui,
                Rect::from_center_size(
                    Pos2::new(rect.left() + 6.0, rect.center().y),
                    Vec2::splat(12.0),
                ),
                colour,
            );
        }
        let text_pos = Pos2::new(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0);
        let x_end = text_pos.x + galley.size().x;
        ui.painter().galley(text_pos, galley, colour);
        if let Some((open, tone)) = count {
            let badge = Rect::from_min_size(
                Pos2::new(x_end + 5.0, rect.center().y - 7.0),
                egui::vec2(14.0, 14.0),
            );
            widgets::badge(ui, badge, &open.to_string(), tone);
        }
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    /// A queue's state at the right of the status bar, as `prw` words it: the words, then a dot in the colour of its tone. A
    /// click shows the Review queue.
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
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &bar.words));
        let words = if response.hovered() { t.text } else { t.muted };
        let at = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, words);
        let dot = Pos2::new(rect.right() - dot_box / 2.0, rect.center().y);
        widgets::dot(ui, dot, bar.tone.tone().colour(t));
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}
