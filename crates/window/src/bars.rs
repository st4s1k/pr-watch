use crate::app::App;
use crate::checksteps::CheckSteps;
use crate::errors::Severity;
use crate::intervalmenu::IntervalMenu;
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
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align, Color32, Frame, Layout, Margin, Panel, Popup, Pos2, Rect, Response, RichText,
    Role, Sense, Stroke, Ui, Vec2,
};
use prw_types::clock;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::stripebutton::{StripeButton, StripeColours};
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, ChromeLook};
use std::borrow::Cow;
use std::fmt::Write;

pub struct Bars<'a> {
    pub app: &'a mut App,
}

#[cfg(feature = "dev")]
const DEV_CHAT: &str = "Dev chat";

#[cfg(feature = "dev")]
const DEV_ZONE_PAD: f32 = 8.0;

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
                #[cfg(feature = "dev")]
                let dev_summary = self.dev_status_summary();
                #[cfg(not(feature = "dev"))]
                let dev_summary = None;
                let (count, tone) = crate::status::summary(&self.app.state, dev_summary);
                let now = clock::now();
                let (chip_text, chip_colour) =
                    match (&self.app.state.panel.answer, &self.app.state.panel.lost) {
                        (Some(answer), _) => (
                            Self::chip_words(answer, now),
                            t.on_chrome_tone(answer.state.tone.tone()),
                        ),
                        (None, Some(why)) => (why.clone(), t.on_chrome_tone(Tone::Red)),
                        (None, None) => ("Starting\u{2026}".to_string(), t.on_chrome_muted),
                    };
                let (fit, chip_max_w) = self.strip_fit(ui, &chip_text, count);
                let app = std::cell::RefCell::new(&mut *self.app);
                let mut chip_text = Some(chip_text);
                let mut open_pane = None;
                egui::containers::Sides::new()
                    .height(theme::BAR)
                    .shrink_left()
                    .show(
                        ui,
                        |ui| {
                            let mut guard = app.borrow_mut();
                            let mut bars = Bars { app: *guard };
                            bars.status_chip(
                                ui,
                                now,
                                chip_text.take().unwrap_or_default(),
                                chip_colour,
                                chip_max_w,
                            );
                            bars.interval(ui);
                            bars.check_now(ui);
                            if fit.update {
                                bars.update_spot(ui);
                            }
                        },
                        |ui| {
                            let mut guard = app.borrow_mut();
                            let mut bars = Bars { app: *guard };
                            open_pane = bars.top_icons(ui, count, tone, fit);
                        },
                    );
                if let Some(pane) = open_pane {
                    self.app.focus_pane(pane);
                }
            });
    }

    fn status_chip(
        &mut self,
        ui: &mut Ui,
        now: i64,
        text: String,
        colour: Color32,
        max_text_width: f32,
    ) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let panel = &self.app.state.panel;
        if let Some(wait) = panel
            .answer
            .as_ref()
            .and_then(|answer| answer.state.next_change(now))
        {
            ui.ctx().request_repaint_after(wait);
        }
        controls::dot(ui, colour, true);
        let raw_w = Self::cached_text_width(
            ui.ctx(),
            egui::Id::unique("top-bar-chip-w"),
            &text,
            theme::semibold(theme::BODY),
        );
        let truncated = raw_w > max_text_width;
        let chip = if truncated {
            let mut job = LayoutJob::simple_singleline(
                text.clone(),
                theme::semibold(theme::BODY),
                t.on_chrome,
            );
            job.wrap = TextWrapping {
                max_width: max_text_width,
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('\u{2026}'),
            };
            let galley = ui.painter().layout_job(job);
            let button = controls::hand_button(ui, galley);
            widgets::tooltip(button, &text)
        } else {
            let words = RichText::new(text)
                .font(theme::semibold(theme::BODY))
                .color(t.on_chrome);
            controls::hand_button(ui, words)
        };
        let checking = self.app.is_checking();
        let menu = Popup::menu(&chip).show(|ui| {
            let answer = self.app.state.panel.answer.as_ref()?;
            Some(
                CheckSteps {
                    check: &answer.check,
                    checking,
                }
                .ui(ui),
            )
        });
        if menu.and_then(|shown| shown.inner) == Some(true) {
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
        let go = IntervalMenu { answer }.ui(ui);
        if let Some(go) = go {
            let now = ui.ctx().input(|i| i.time);
            self.app.panel_go(go, ui.ctx(), now);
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
        let response = ui
            .scope(|ui| {
                ui.spacing_mut().interact_size.y = theme::STATUS;
                ui.style_mut().override_text_style = Some(egui::TextStyle::Monospace);
                controls::word_button(ui, version, t.on_chrome_muted)
            })
            .inner;
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, "What's new"));
        if widgets::tooltip(response, &format!("What's new in version {version}")).clicked() {
            let version = version.to_owned();
            self.app.open_whats_new(&version);
        }
    }

    fn cli_source(&self, ui: &mut Ui) {
        let Some(cli) = self
            .app
            .state
            .panel
            .answer
            .as_ref()
            .map(|a| &a.cli_source)
            .filter(|c| !c.label.is_empty())
        else {
            return;
        };
        Self::source_label(ui, &cli.label, &cli.hover);
    }

    #[cfg(feature = "dev")]
    fn dev_source(&self, ui: &mut Ui) {
        if !self.app.frame.dev_tools_on() {
            return;
        }
        let Some(builds) = self.app.state.dev_panes.builds_source() else {
            return;
        };
        Self::source_label(ui, &builds.label, &builds.hover);
    }

    #[cfg(feature = "dev")]
    fn usage_line(&mut self, ui: &mut Ui, max_width: f32) {
        if !self.app.frame.dev_tools_on() || max_width <= 0.0 {
            return;
        }
        let read_on = self.app.state.usage.answer.as_ref().is_none_or(|a| a.read);
        let Some(line) = self.app.state.dev_panes.claude_usage_line(read_on) else {
            return;
        };
        if line.draw_within(ui, max_width).is_some_and(|r| r.clicked()) {
            self.app.focus_pane(Pane::Usage);
        }
    }

    fn source_label(ui: &mut Ui, label: &str, hover: &[String]) {
        let t = theme::tokens(ui.ctx());
        let response = ui.add(
            egui::Label::new(
                RichText::new(label)
                    .size(theme::STATUS_TEXT)
                    .color(t.on_chrome_muted),
            )
            .sense(Sense::hover()),
        );
        if !hover.is_empty() {
            widgets::tooltip(response, &hover.join("\n"));
        }
    }

    fn check_now(&mut self, ui: &mut Ui) -> Response {
        crate::profile_fn!();
        let words = RichText::new("Check now").font(theme::semibold(theme::CHECK_NOW_TEXT));
        let response = controls::green_chrome_button(ui, words, !self.app.is_checking());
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

    fn power_look(t: &Palette, off: bool) -> ChromeLook {
        if off {
            let green = t.on_chrome_tone(Tone::Green);
            ChromeLook {
                ink: green,
                fill: Color32::TRANSPARENT,
                edge: green,
                hover_ink: green,
            }
        } else {
            ChromeLook {
                ink: t.red,
                fill: t.red_wash,
                edge: t.red_edge,
                hover_ink: t.on_chrome_tone(Tone::Red),
            }
        }
    }

    fn top_icons(
        &mut self,
        ui: &mut Ui,
        count: usize,
        tone: Tone,
        fit: crate::status::StripFit,
    ) -> Option<Pane> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let off = self.app.state.panel.answer.as_ref().is_some_and(|a| a.off);
        let name = if off { "Power on" } else { "Shut down" };
        let power = widgets::chrome_icon_button(ui, Icon::Power, name, &Self::power_look(t, off));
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
        #[cfg(feature = "dev")]
        self.dev_switch(ui, fit.dev);
        #[cfg(feature = "dev")]
        let dev = self
            .app
            .frame
            .dev_tools_on()
            .then_some(&self.app.state.dev_panes);
        #[cfg(feature = "dev")]
        {
            Self::top_strip(ui, &self.app.state, count, tone, fit, dev)
        }
        #[cfg(not(feature = "dev"))]
        {
            Self::top_strip(ui, &self.app.state, count, tone, fit)
        }
    }

    #[cfg(feature = "dev")]
    fn dev_status_summary(&self) -> Option<(usize, Tone)> {
        if self.app.frame.dev_tools_on() {
            return self.app.state.dev_panes.status_summary();
        }
        None
    }

    fn standard_load_reading() -> prw_ui::loadreading::Reading {
        prw_ui::loadreading::Reading::read_with(
            prw_types::computer::Computer::command_output,
            None,
            |name| prw_core::cli::Cli::parse(name).is_some(),
        )
    }

    fn cached_text_width(
        ctx: &egui::Context,
        slot: egui::Id,
        words: &str,
        font: egui::FontId,
    ) -> f32 {
        let key = egui::Id::unique(words);
        ctx.data(|d| d.get_temp::<(egui::Id, f32)>(slot))
            .filter(|(k, _)| *k == key)
            .map_or_else(
                || {
                    let w = prw_ui::parts::text_width(ctx, words, font);
                    ctx.data_mut(|d| d.insert_temp(slot, (key, w)));
                    w
                },
                |(_, w)| w,
            )
    }

    fn strip_fit(
        &self,
        ui: &Ui,
        chip_words: &str,
        status_count: usize,
    ) -> (crate::status::StripFit, f32) {
        let gap = ui.spacing().item_spacing.x;
        let btn_pad = 2.0 * ui.spacing().button_padding.x;
        let sep_w = theme::SMALL_GAP + gap;
        let raw_chip_w = Self::cached_text_width(
            ui.ctx(),
            egui::Id::unique("top-bar-chip-w"),
            chip_words,
            theme::semibold(theme::BODY),
        );
        let chip_overhead = theme::STATUS_DOT_BOX + gap + btn_pad + theme::CARET + gap;
        let interval_w = self
            .app
            .state
            .panel
            .answer
            .as_ref()
            .filter(|a| !a.off)
            .map_or(0.0, |a| {
                let pill = a.interval_pill();
                let icon_w = if a.after_hours.is_some() {
                    theme::ICON + gap
                } else {
                    0.0
                };
                Self::cached_text_width(
                    ui.ctx(),
                    egui::Id::unique("top-bar-interval-w"),
                    &pill,
                    theme::regular(theme::BODY),
                ) + icon_w
                    + btn_pad
                    + theme::CARET
                    + gap
            });
        let check_id = egui::Id::unique("top-bar-check-w");
        let check_w = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(check_id))
            .unwrap_or_else(|| {
                let w = prw_ui::parts::text_width(
                    ui.ctx(),
                    "Check now",
                    theme::semibold(theme::CHECK_NOW_TEXT),
                );
                ui.ctx().data_mut(|d| d.insert_temp(check_id, w));
                w
            })
            + btn_pad
            + gap;
        let icons_w = 4.0 * theme::ICON_BUTTON.x + 5.0 * gap + sep_w + theme::BAR_GAP;
        #[cfg(feature = "dev")]
        let (dev_switch_w, dev_label_w) = {
            let dev_id = egui::Id::unique("top-bar-dev-w");
            let w = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(dev_id))
                .unwrap_or_else(|| {
                    let w = prw_ui::parts::text_width(
                        ui.ctx(),
                        "Dev tools",
                        theme::regular(theme::BODY),
                    );
                    ui.ctx().data_mut(|d| d.insert_temp(dev_id, w));
                    w
                });
            (theme::SWITCH_WIDTH + gap, w + gap)
        };
        #[cfg(not(feature = "dev"))]
        let (dev_switch_w, dev_label_w) = (0.0, 0.0);
        let margins = 2.0 * f32::from(theme::BAR_PAD_X);
        let room = ui.available_width();
        let chip_max_w =
            (room - margins - interval_w - check_w - icons_w - chip_overhead).max(80.0);
        let chip_w = raw_chip_w.min(chip_max_w) + chip_overhead;
        #[cfg(feature = "dev")]
        let done_w = if self.app.frame.dev_tools_on() && self.app.state.dev_panes.has_board_read() {
            self.app.state.dev_panes.done_width(ui) + theme::WIDE_GAP
        } else {
            0.0
        };
        #[cfg(not(feature = "dev"))]
        let done_w = 0.0;
        let update_w = self
            .app
            .state
            .update
            .answer
            .as_ref()
            .map_or(0.0, |line| UpdateSpot { line }.min_width(ui) + gap);
        let widths = crate::status::StripWidths {
            fixed: margins + chip_w + interval_w + check_w + icons_w,
            strip_sep: sep_w,
            status: crate::status::StatusButton::width(ui, status_count) + gap,
            dev_switch: dev_switch_w,
            dev_label: dev_label_w,
            load_text: prw_ui::loadmeter::text_width(ui.ctx()) + theme::WIDE_GAP,
            load_cells: prw_ui::loadmeter::cells_width() + gap,
            load_cores: prw_ui::loadmeter::cores_width(ui.ctx()),
            done: done_w,
            update: update_w,
        };
        (crate::status::StripFit::fit(room, widths), chip_max_w)
    }

    #[cfg(feature = "dev")]
    fn dev_switch(&mut self, ui: &mut Ui, dev: crate::status::DevFit) {
        if !dev.switch {
            return;
        }
        let t = theme::tokens(ui.ctx());
        let mut on = self.app.frame.dev_tools_on();
        let sw = widgets::switch_on_chrome(ui, &mut on, "Dev tools");
        let response = if dev.label {
            let label = ui.label(RichText::new("Dev tools").color(t.on_chrome));
            sw.labelled_by(label.id)
        } else {
            widgets::tooltip(sw, "Dev tools")
        };
        if response.changed() {
            self.app.frame.set_dev_tools(on);
        }
    }

    fn top_strip(
        ui: &mut Ui,
        state: &crate::state::State,
        count: usize,
        tone: Tone,
        fit: crate::status::StripFit,
        #[cfg(feature = "dev")] dev: Option<&crate::devpanes::DevPanes>,
    ) -> Option<Pane> {
        if !fit.status && !fit.load.text && !fit.done {
            return None;
        }
        ui.separator();
        if fit.load.text {
            let shown = prw_ui::loadmeter::MeterShow {
                cores: fit.load.cores,
                cells: fit.load.cells,
            };
            let colours = prw_ui::loadmeter::MeterColours::from_palette(theme::tokens(ui.ctx()));
            #[cfg(feature = "dev")]
            let (show_builds, read_reading): (
                bool,
                fn() -> prw_ui::loadreading::Reading,
            ) = if dev.is_some() {
                (true, crate::devpanes::DevPanes::load_reading)
            } else {
                (false, Self::standard_load_reading)
            };
            #[cfg(not(feature = "dev"))]
            let (show_builds, read_reading): (
                bool,
                fn() -> prw_ui::loadreading::Reading,
            ) = (false, Self::standard_load_reading);
            prw_ui::loadmeter::show_with(
                ui,
                shown,
                colours,
                prw_ui::loadmeter::MeterSource {
                    show_builds,
                    read_reading,
                    run_command: prw_types::computer::Computer::command_output,
                },
            );
        }
        #[cfg(feature = "dev")]
        if fit.done {
            if let Some(dev_panes) = dev.filter(|d| d.has_board_read()) {
                if fit.load.text {
                    ui.add_space(theme::WIDE_GAP);
                }
                dev_panes.draw_done(ui);
            }
        }
        if !fit.status {
            return None;
        }
        if fit.load.text || fit.done {
            ui.add_space(theme::WIDE_GAP);
        }
        #[cfg(feature = "dev")]
        if let Some(dev_panes) = dev.filter(|d| d.has_board_read()) {
            let mut draw_dev = |ui: &mut Ui| dev_panes.draw_status_rows(ui);
            return crate::status::StatusButton::show(ui, state, count, tone, Some(&mut draw_dev));
        }
        crate::status::StatusButton::show(ui, state, count, tone, None)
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

    fn visible_tools(&self, slot: Slot) -> Vec<Tool> {
        let dev_tools = self.app.frame.dev_tools_on();
        self.app
            .frame
            .slot(slot)
            .tools
            .iter()
            .copied()
            .filter(|tool| dev_tools || !tool.is_dev())
            .collect()
    }

    fn stripe_width<'a>(ui: &Ui, open: bool, titles: impl Iterator<Item = &'a str>) -> f32 {
        if !open {
            return theme::TOOL_BUTTON;
        }
        let t = theme::tokens(ui.ctx());
        let font = theme::regular(theme::BODY);
        let widest = std::iter::once("Hide labels")
            .chain(titles)
            .map(|title| {
                ui.painter()
                    .layout_no_wrap(title.to_owned(), font.clone(), t.text)
                    .size()
                    .x
                    .ceil()
            })
            .fold(theme::NO_GAP, f32::max);
        theme::TOOL_BUTTON + theme::STRIPE_LABEL_LEFT + widest + theme::STRIPE_LABEL_RIGHT
    }

    fn draw_fold_button(ui: &mut Ui, is_left: bool, open: bool, width: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let icon = match (is_left, open) {
            (true, true) | (false, false) => Icon::FoldLeft,
            (true, false) | (false, true) => Icon::FoldRight,
        };
        let name = if open { "Hide labels" } else { "Show labels" };
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, theme::TOOL_BUTTON), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(Role::Button, true, name));
        if response.hovered() {
            ui.painter().rect_filled(rect, theme::corner(), t.hover);
        }
        let ink = if response.hovered() { t.text } else { t.faint };
        let icon_box = Rect::from_min_size(rect.min, Vec2::splat(theme::TOOL_BUTTON));
        icon.paint(
            ui,
            Rect::from_center_size(icon_box.center(), Vec2::splat(theme::TOOL_ICON)),
            ink,
        );
        if open {
            let galley =
                ui.painter()
                    .layout_no_wrap(name.to_owned(), theme::regular(theme::BODY), ink);
            let pos = Pos2::new(
                icon_box.right() + theme::STRIPE_LABEL_LEFT,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(pos, galley, ink);
            response.clicked()
        } else {
            widgets::tooltip(response, "Show labels").clicked()
        }
    }

    #[cfg(feature = "dev")]
    fn begin_dev_zone(ui: &mut Ui) -> (egui::layers::ShapeIdx, f32) {
        let bg = ui.painter().add(egui::Shape::Noop);
        let top = ui.cursor().top();
        ui.add_space(DEV_ZONE_PAD);
        (bg, top)
    }

    #[cfg(feature = "dev")]
    fn end_dev_zone(ui: &mut Ui, bg: egui::layers::ShapeIdx, top: f32) {
        let last_bottom = (ui.cursor().top() - ui.spacing().item_spacing.y).max(top + DEV_ZONE_PAD);
        let bottom = last_bottom + DEV_ZONE_PAD;
        let advance = (bottom - ui.cursor().top()).max(0.0);
        if advance > 0.0 {
            ui.add_space(advance);
        }
        let t = theme::tokens(ui.ctx());
        let dark = theme::is_dark(t);
        let pad_x = f32::from(theme::ICON_BAR_PAD_X);
        let bounds = ui.ctx().content_rect();
        let left = (ui.max_rect().left() - pad_x).max(bounds.left());
        let right = (ui.max_rect().right() + pad_x).min(bounds.right());
        let top_fill = t.violet.gamma_multiply(if dark { 0.16 } else { 0.12 });
        let bot_fill = t.violet.gamma_multiply(if dark { 0.06 } else { 0.05 });
        let line_colour = t.violet.gamma_multiply(if dark { 0.35 } else { 0.28 });
        let mut mesh = egui::Mesh::default();
        for (pos, color) in [
            (Pos2::new(left, top), top_fill),
            (Pos2::new(right, top), top_fill),
            (Pos2::new(right, bottom), bot_fill),
            (Pos2::new(left, bottom), bot_fill),
        ] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: egui::epaint::WHITE_UV,
                color,
            });
        }
        mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        let stroke = Stroke::new(1.0, line_colour);
        ui.painter().set(bg, egui::Shape::mesh(mesh));
        ui.painter()
            .line_segment([Pos2::new(left, top), Pos2::new(right, top)], stroke);
        ui.painter()
            .line_segment([Pos2::new(left, bottom), Pos2::new(right, bottom)], stroke);
    }

    fn tool_groups(
        &mut self,
        ui: &mut Ui,
        top: Slot,
        bottom: Slot,
        labels: bool,
        button_width: f32,
        #[cfg(feature = "dev")] mut dev_zone: Option<(egui::layers::ShapeIdx, f32)>,
    ) {
        crate::profile_fn!();
        let top_tools = self.resting_tools(top);
        #[cfg(feature = "dev")]
        let mut dev_started = dev_zone.is_some();
        for (at, &tool) in top_tools.iter().enumerate() {
            #[cfg(feature = "dev")]
            if self.app.frame.dev_tools_on() && !dev_started && tool.is_dev() {
                dev_zone = Some(Self::begin_dev_zone(ui));
                if top == Slot::RightTop {
                    self.dev_chat_button(ui, labels, button_width);
                }
                dev_started = true;
            }
            #[cfg(feature = "dev")]
            if !tool.is_dev() {
                if let Some((bg, ztop)) = dev_zone.take() {
                    Self::end_dev_zone(ui, bg, ztop);
                }
            }
            self.app.tool_drag.gap(ui, top, at, false);
            self.tool_button(ui, top, tool, labels, button_width);
        }
        self.app.tool_drag.gap(ui, top, top_tools.len(), false);
        #[cfg(feature = "dev")]
        if top == Slot::RightTop && self.app.frame.dev_tools_on() && !dev_started {
            dev_zone = Some(Self::begin_dev_zone(ui));
            self.dev_chat_button(ui, labels, button_width);
        }
        #[cfg(feature = "dev")]
        if let Some((bg, ztop)) = dev_zone.take() {
            Self::end_dev_zone(ui, bg, ztop);
        }
        let bottom_tools = self.resting_tools(bottom);
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            self.app.tool_drag.gap(ui, bottom, bottom_tools.len(), true);
            for (at, &tool) in bottom_tools.iter().enumerate().rev() {
                self.tool_button(ui, bottom, tool, labels, button_width);
                self.app.tool_drag.gap(ui, bottom, at, true);
            }
        });
    }

    fn resting_tools(&self, slot: Slot) -> Vec<Tool> {
        let held = self.app.tool_drag.held();
        let mut tools = self.visible_tools(slot);
        tools.retain(|tool| Some(*tool) != held);
        tools
    }

    #[cfg(feature = "dev")]
    fn dev_chat_button(&mut self, ui: &mut Ui, labels: bool, width: f32) {
        let chats = &self.app.state.chats;
        let front = self.app.on_screen(Pane::Chat) && chats.dev_chat_at() == Some(chats.picked);
        let button = StripeButton {
            icon: Icon::DevChat,
            name: DEV_CHAT,
            label: labels.then_some(DEV_CHAT),
            width,
            badge: None,
            colours: StripeColours::violet(theme::tokens(ui.ctx())),
        };
        if button.show(ui, front, Sense::click()).clicked() {
            if front {
                self.app.close_pane(Pane::Chat);
            } else {
                self.app.open_dev_chat();
            }
        }
    }

    pub fn left_icons(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let narrow = ui.ctx().content_rect().width() < theme::RAIL_FOLD;
        let labels = self.app.frame.left_labels && !narrow;
        let dev_tools = self.app.frame.dev_tools_on();
        let views = MainView::shown(self.app.state.jira_signed_in, dev_tools);
        let left_top = self.visible_tools(Slot::LeftTop);
        let left_bottom = self.visible_tools(Slot::LeftBottom);
        let titles: Vec<Cow<'static, str>> = views
            .iter()
            .map(|view| self.view_stripe_label(*view))
            .chain(left_top.iter().map(|tool| self.tool_stripe_label(*tool)))
            .chain(left_bottom.iter().map(|tool| self.tool_stripe_label(*tool)))
            .collect();
        let button_width = Self::stripe_width(ui, labels, titles.iter().map(AsRef::as_ref));
        let panel_width = button_width + 2.0 * f32::from(theme::ICON_BAR_PAD_X);
        let bar = Panel::left("icon_bar")
            .exact_size(panel_width)
            .frame(Self::icon_bar_frame(ui))
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::ICON_BAR_GAP;
                if Self::draw_fold_button(ui, true, labels, button_width) && !narrow {
                    self.app.frame.left_labels = !self.app.frame.left_labels;
                }
                ui.add_space(theme::SMALL_GAP);
                #[cfg(feature = "dev")]
                let mut dev_zone = None;
                for view in views {
                    #[cfg(feature = "dev")]
                    if dev_tools && dev_zone.is_none() && view.is_dev() {
                        dev_zone = Some(Self::begin_dev_zone(ui));
                    }
                    self.view_button(ui, *view, labels, button_width);
                }
                #[cfg(feature = "dev")]
                let next_is_dev = left_top.first().is_some_and(|tool| tool.is_dev());
                #[cfg(feature = "dev")]
                if !next_is_dev {
                    if let Some((bg, ztop)) = dev_zone.take() {
                        Self::end_dev_zone(ui, bg, ztop);
                    }
                    if !left_top.is_empty() && !dev_tools {
                        ui.separator();
                    }
                }
                #[cfg(not(feature = "dev"))]
                if !left_top.is_empty() {
                    ui.separator();
                }
                self.tool_groups(
                    ui,
                    Slot::LeftTop,
                    Slot::LeftBottom,
                    labels,
                    button_width,
                    #[cfg(feature = "dev")]
                    dev_zone,
                );
            });
        self.app
            .tool_drag
            .saw_bar(Slot::LeftTop, Slot::LeftBottom, bar.response.rect);
    }

    pub fn right_icons(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let narrow = ui.ctx().content_rect().width() < theme::RAIL_FOLD;
        let labels = self.app.frame.right_labels && !narrow;
        let right_top = self.visible_tools(Slot::RightTop);
        let right_bottom = self.visible_tools(Slot::RightBottom);
        #[cfg_attr(not(feature = "dev"), allow(unused_mut))]
        let mut titles: Vec<Cow<'static, str>> = right_top
            .iter()
            .map(|tool| self.tool_stripe_label(*tool))
            .chain(
                right_bottom
                    .iter()
                    .map(|tool| self.tool_stripe_label(*tool)),
            )
            .collect();
        #[cfg(feature = "dev")]
        if self.app.frame.dev_tools_on() {
            titles.push(Cow::Borrowed(DEV_CHAT));
        }
        let button_width = Self::stripe_width(ui, labels, titles.iter().map(AsRef::as_ref));
        let panel_width = button_width + 2.0 * f32::from(theme::ICON_BAR_PAD_X);
        let bar = Panel::right("right_icon_bar")
            .exact_size(panel_width)
            .frame(Self::icon_bar_frame(ui))
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = theme::ICON_BAR_GAP;
                if Self::draw_fold_button(ui, false, labels, button_width) && !narrow {
                    self.app.frame.right_labels = !self.app.frame.right_labels;
                }
                ui.add_space(theme::SMALL_GAP);
                self.tool_groups(
                    ui,
                    Slot::RightTop,
                    Slot::RightBottom,
                    labels,
                    button_width,
                    #[cfg(feature = "dev")]
                    None,
                );
            });
        self.app
            .tool_drag
            .saw_bar(Slot::RightTop, Slot::RightBottom, bar.response.rect);
    }

    fn view_stripe_label(&self, view: MainView) -> Cow<'static, str> {
        if view.is_dev() {
            self.view_label_and_badge(view).0
        } else {
            Cow::Borrowed(view.pane().title())
        }
    }

    fn tool_stripe_label(&self, tool: Tool) -> Cow<'static, str> {
        if tool.is_dev() {
            self.tool_label_and_badge(tool).0
        } else {
            Cow::Borrowed(tool.pane().title())
        }
    }

    fn view_button(&mut self, ui: &mut Ui, view: MainView, labels: bool, button_width: f32) {
        let picked = self.app.frame.middle_pane() == view.pane();
        let (name, badge) = self.view_label_and_badge(view);
        let stripe_label = if view.is_dev() {
            name.as_ref()
        } else {
            view.pane().title()
        };
        let t = theme::tokens(ui.ctx());
        let button = StripeButton {
            icon: view.icon(),
            name: &name,
            label: labels.then_some(stripe_label),
            width: button_width,
            badge,
            colours: if view.is_dev() {
                StripeColours::violet(t)
            } else {
                StripeColours::plain(t)
            },
        };
        if button.show(ui, picked, Sense::click()).clicked() {
            self.app.set_view(view);
        }
    }

    #[cfg(feature = "dev")]
    fn dev_badge(
        &self,
        card: Option<prw_dev::panes::DevCard>,
        plain: Cow<'static, str>,
    ) -> (Cow<'static, str>, Option<(String, Tone)>) {
        let Some(card) = card else {
            return (plain, None);
        };
        let Some(board) = self.app.state.dev_panes.board() else {
            return (plain, None);
        };
        match prw_dev::badges::TabBadge::of(card, board) {
            Some(badge) => (
                Cow::Owned(badge.label),
                Some((badge.count.to_string(), badge.tone)),
            ),
            None => (plain, None),
        }
    }

    pub fn view_label_and_badge(
        &self,
        view: MainView,
    ) -> (Cow<'static, str>, Option<(String, Tone)>) {
        let plain = Cow::Borrowed(view.pane().title());
        #[cfg(feature = "dev")]
        if view == MainView::Lanes {
            return self.dev_badge(view.pane().dev_card(), plain);
        }
        let waiting = self.waiting_on_you(view);
        if waiting > 0 {
            (
                Cow::Owned(format!("{}: {waiting} waiting", view.pane().title())),
                Some((waiting.to_string(), Tone::Amber)),
            )
        } else {
            (plain, None)
        }
    }

    fn waiting_on_you(&self, view: MainView) -> usize {
        let state = &self.app.state;
        match view {
            MainView::Reviews => state.panel.answer.as_ref().map_or(0, |a| a.your_turn),
            MainView::MyPrs => state.my_prs.as_ref().map_or(0, |read| read.band.needing()),
            MainView::MyTickets => state.tickets.answer.as_ref().map_or(0, |a| a.waiting),
            #[cfg(feature = "dev")]
            MainView::Lanes | MainView::UiKit => 0,
        }
    }

    fn tool_button(
        &mut self,
        ui: &mut Ui,
        slot: Slot,
        tool: Tool,
        labels: bool,
        button_width: f32,
    ) {
        let picked = self.app.on_screen(tool.pane());
        let (name, badge) = self.tool_label_and_badge(tool);
        let stripe_label = if tool.is_dev() {
            name.as_ref()
        } else {
            tool.pane().title()
        };
        let t = theme::tokens(ui.ctx());
        let response = StripeButton {
            icon: tool.icon(),
            name: &name,
            label: labels.then_some(stripe_label),
            width: button_width,
            badge,
            colours: if tool.is_dev() {
                StripeColours::violet(t)
            } else {
                StripeColours::plain(t)
            },
        }
        .show(ui, picked, Sense::click_and_drag());
        self.app.tool_drag.saw_button(slot, tool, &response);
        if response.clicked() {
            self.app.toggle_tool(tool);
        }
    }

    pub fn tool_label_and_badge(&self, tool: Tool) -> (Cow<'static, str>, Option<(String, Tone)>) {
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
            | Tool::BuildActivity
            | Tool::BuildAlerts
            | Tool::Topics
            | Tool::BuildSettings => self.dev_badge(tool.pane().dev_card(), plain),
        }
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
                let plan = self.status_bar_plan(ui);
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::STATUS_GAP;
                    self.failure(ui, plan.left_max_text);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.version(ui);
                        if plan.show_cli {
                            self.cli_source(ui);
                        }
                        #[cfg(feature = "dev")]
                        if plan.show_dev {
                            self.dev_source(ui);
                        }
                        let answer = self.app.state.queue.answer.as_ref();
                        let bars = answer
                            .into_iter()
                            .flat_map(|a| a.queues.iter().rev())
                            .take(plan.queues_shown);
                        let mut pressed = false;
                        for queue in bars {
                            pressed |= Self::queue_item(ui, &queue.bar).clicked();
                        }
                        if pressed {
                            self.app.set_view(MainView::Reviews);
                            self.app.focus_pane(Pane::Queue);
                        }
                        #[cfg(feature = "dev")]
                        self.usage_line(ui, plan.usage_free);
                    });
                });
            });
    }

    fn status_bar_plan(&self, ui: &Ui) -> StatusBarPlan {
        let room = ui.available_width();
        let gap = theme::STATUS_GAP;
        let status_font = theme::regular(theme::STATUS_TEXT);
        let version_w = self
            .app
            .state
            .panel
            .answer
            .as_ref()
            .map(|a| a.version.as_str())
            .filter(|v| !v.is_empty())
            .map_or(0.0, |version| {
                prw_ui::parts::text_width(
                    ui.ctx(),
                    version,
                    egui::FontId::monospace(theme::CODE_SIZE),
                ) + 2.0 * ui.spacing().button_padding.x
            });
        let right_reserve = version_w + if version_w > 0.0 { gap } else { 0.0 };
        let (left_max_text, left_total) = if let Some(words) = self.app.said.words() {
            let close_w = theme::ICON_BUTTON.x + gap;
            let max_text = (room - right_reserve - close_w).max(0.0);
            let raw = prw_ui::parts::text_width(ui.ctx(), words, status_font.clone());
            (max_text, raw.min(max_text) + close_w)
        } else if let Some(waiting) = self.app.said.waiting() {
            let max_text = (room - right_reserve).max(0.0);
            let raw = prw_ui::parts::text_width(ui.ctx(), waiting, status_font.clone());
            (max_text, raw.min(max_text))
        } else {
            (0.0, 0.0)
        };
        let mut free = (room - version_w).max(0.0);
        if left_total > 0.0 {
            let sep = if version_w > 0.0 { gap } else { 0.0 };
            free = (free - left_total - sep).max(0.0);
        }
        let mut right_count = usize::from(version_w > 0.0);
        let mut take = |w: f32| -> bool {
            let need = w
                + if right_count > 0 { gap } else { 0.0 }
                + if left_total > 0.0 && right_count == 0 {
                    gap
                } else {
                    0.0
                };
            if need <= free {
                free -= need;
                right_count += 1;
                true
            } else {
                false
            }
        };
        let mut queues_shown = 0;
        if let Some(answer) = self.app.state.queue.answer.as_ref() {
            for queue in answer.queues.iter().rev() {
                if take(Self::queue_item_width(ui, &queue.bar)) {
                    queues_shown += 1;
                } else {
                    break;
                }
            }
        }
        let show_cli = self
            .app
            .state
            .panel
            .answer
            .as_ref()
            .map(|a| a.cli_source.label.as_str())
            .filter(|label| !label.is_empty())
            .is_some_and(|label| {
                take(prw_ui::parts::text_width(
                    ui.ctx(),
                    label,
                    status_font.clone(),
                ))
            });
        #[cfg(feature = "dev")]
        let show_dev = if self.app.frame.dev_tools_on() {
            self.app
                .state
                .dev_panes
                .builds_source()
                .is_some_and(|builds| {
                    take(prw_ui::parts::text_width(
                        ui.ctx(),
                        &builds.label,
                        status_font.clone(),
                    ))
                })
        } else {
            false
        };
        #[cfg(feature = "dev")]
        let usage_free = {
            let extra = if right_count > 0 { gap } else { 0.0 }
                + if left_total > 0.0 && right_count == 0 {
                    gap
                } else {
                    0.0
                };
            (free - extra).max(0.0)
        };
        StatusBarPlan {
            left_max_text,
            queues_shown,
            show_cli,
            #[cfg(feature = "dev")]
            show_dev,
            #[cfg(feature = "dev")]
            usage_free,
        }
    }

    fn failure(&mut self, ui: &mut Ui, max_text_width: f32) {
        let t = theme::tokens(ui.ctx());
        let red = t.on_chrome_tone(Tone::Red);
        let Some(words) = self.app.said.words() else {
            if let Some(waiting) = self.app.said.waiting() {
                Self::status_left_text(ui, waiting, t.on_chrome_muted, max_text_width);
            }
            return;
        };
        Self::status_left_text(ui, words, red, max_text_width);
        if controls::close_mark_in(ui, "Close the failure", red).clicked() {
            self.app.said.close();
        }
    }

    fn status_left_text(ui: &mut Ui, words: &str, colour: Color32, max_text_width: f32) {
        if max_text_width <= 0.0 {
            return;
        }
        let font = theme::regular(theme::STATUS_TEXT);
        let raw_w = prw_ui::parts::text_width(ui.ctx(), words, font.clone());
        if raw_w > max_text_width {
            let mut job = LayoutJob::simple_singleline(words.to_owned(), font, colour);
            job.wrap = TextWrapping {
                max_width: max_text_width,
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('\u{2026}'),
            };
            let galley = ui.painter().layout_job(job);
            let width = galley.size().x.min(max_text_width);
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(width, theme::STATUS), Sense::hover());
            response.widget_info(|| egui::WidgetInfo::labeled(Role::Label, true, words));
            let at = Pos2::new(rect.left(), rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, colour);
            widgets::tooltip(response, words);
        } else {
            ui.label(RichText::new(words).size(theme::STATUS_TEXT).color(colour));
        }
    }

    fn queue_item_width(ui: &Ui, bar: &QueueBar) -> f32 {
        let font = theme::regular(theme::STATUS_TEXT);
        let text_w = prw_ui::parts::text_width(ui.ctx(), &bar.words, font);
        let dot_box = theme::MARK_BOX / 2.0;
        text_w + theme::SMALL_GAP + dot_box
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

struct StatusBarPlan {
    left_max_text: f32,
    queues_shown: usize,
    show_cli: bool,
    #[cfg(feature = "dev")]
    show_dev: bool,
    #[cfg(feature = "dev")]
    usage_free: f32,
}
