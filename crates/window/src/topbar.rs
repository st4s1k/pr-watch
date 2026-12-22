use crate::app::App;
use crate::bars::Bars;
use crate::checksteps::{CheckPress, CheckSteps};
use crate::intervalmenu::{IntervalMenu, PillLook};
use crate::keys::Act;
use crate::pane::Pane;
use crate::panel::{PanelAnswer, PanelChipUi, PanelToneUi};
use crate::panelstate::PanelGo;
use crate::thememenu::ThemeMenu;
use crate::updateline::UpdateSpot;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{self, Color32, Frame, Margin, Panel, PopupKind, Response, RichText, Ui};
use prw_types::clock;
use prw_ui::buttonpopup::ButtonPopup;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::loadpanel::LoadFor;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, ChromeLook};
use std::fmt::Write;

const LEAST_CHIP_TEXT: f32 = 80.0;

pub struct TopBar<'a> {
    pub app: &'a mut App,
}

struct BarFit {
    strip: crate::status::StripFit,
    pill: PillLook,
    chip_text: f32,
}

impl TopBar<'_> {
    pub fn show(&mut self, ui: &mut Ui) {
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
                Bars::scope_chrome(ui);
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
                let fit = self.bar_fit(ui, &chip_text, count);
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
                            let mut bar = TopBar { app: *guard };
                            bar.status_chip(
                                ui,
                                now,
                                chip_text.take().unwrap_or_default(),
                                chip_colour,
                                fit.chip_text,
                            );
                            bar.interval(ui, fit.pill);
                            bar.check_now(ui);
                            if fit.strip.update {
                                bar.update_spot(ui);
                            }
                        },
                        |ui| {
                            let mut guard = app.borrow_mut();
                            let mut bar = TopBar { app: *guard };
                            open_pane = bar.top_icons(ui, count, tone, fit.strip);
                        },
                    );
                Self::edges(ui, t);
                if let Some(pane) = open_pane {
                    self.app.focus_pane(pane);
                }
            });
    }

    fn edges(ui: &Ui, t: &Palette) {
        let strip = t.shapes.top_strip == theme::TopBarStrip::Accent;
        if t.bar_line == t.chrome && !strip {
            return;
        }
        let bar = ui.max_rect().expand2(egui::vec2(
            f32::from(theme::BAR_PAD_X),
            f32::from(theme::BAR_PAD_Y),
        ));
        if strip {
            ui.painter().with_clip_rect(bar).rect_filled(
                egui::Rect::from_min_size(bar.min, egui::vec2(bar.width(), theme::TOP_STRIP)),
                theme::NO_GAP,
                t.top_strip,
            );
        }
        if t.bar_line != t.chrome {
            ui.painter().with_clip_rect(bar).rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(bar.left(), bar.bottom() - theme::KIT_STROKE),
                    bar.max,
                ),
                theme::NO_GAP,
                t.bar_line,
            );
        }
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
        controls::raw_dot(ui, colour, true);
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
        let press = self.check_press();
        let menu = ButtonPopup::under(&chip).kind(PopupKind::Menu).show(|ui| {
            let answer = self.app.state.panel.answer.as_ref()?;
            Some(
                CheckSteps {
                    check: &answer.check,
                    press,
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

    fn interval(&mut self, ui: &mut Ui, look: PillLook) {
        crate::profile_fn!();
        let Some(answer) = self.app.state.panel.answer.as_ref().filter(|a| !a.off) else {
            return;
        };
        let go = IntervalMenu { answer, look }.ui(ui);
        if let Some(go) = go {
            let now = ui.ctx().input(|i| i.time);
            self.app.panel_go(go, ui.ctx(), now);
        }
    }

    fn check_press(&self) -> CheckPress {
        CheckPress::of(self.app.state.panel.answer.as_ref(), self.app.is_checking())
    }

    fn check_now(&mut self, ui: &mut Ui) -> Response {
        crate::profile_fn!();
        let response = self.check_press().show(ui, |ui, words| {
            widgets::main_button_high(ui, words, theme::STATUS)
        });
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
                fill: t.power_fill,
                edge: t.power_edge,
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
        let dev_on = self.app.frame.dev_tools_on();
        #[cfg(feature = "dev")]
        {
            Self::top_strip(ui, &mut self.app.state, count, tone, fit, dev_on)
        }
        #[cfg(not(feature = "dev"))]
        {
            Self::top_strip(ui, &mut self.app.state, count, tone, fit)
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
            prw_core::process::command_output,
            None,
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

    #[cfg(feature = "dev")]
    fn dev_strip_widths(&self, ui: &Ui) -> (f32, f32) {
        if self.app.frame.dev_tools_on() && self.app.state.dev_panes.has_board_read() {
            return (
                self.app.state.dev_panes.done_width(ui) + theme::WIDE_GAP,
                self.app.state.dev_panes.mode_width(ui) + theme::WIDE_GAP,
            );
        }
        (0.0, 0.0)
    }

    fn interval_width(&self, ui: &Ui, look: PillLook) -> f32 {
        let answer = self.app.state.panel.answer.as_ref().filter(|a| !a.off);
        answer.map_or(0.0, |answer| {
            let menu = IntervalMenu { answer, look };
            let words = Self::cached_text_width(
                ui.ctx(),
                egui::Id::unique(("top-bar-interval-w", look)),
                &menu.words(),
                theme::regular(theme::BODY),
            );
            words + menu.around_words(ui) + ui.spacing().item_spacing.x
        })
    }

    fn bar_fit(&self, ui: &Ui, chip_words: &str, status_count: usize) -> BarFit {
        let gap = ui.spacing().item_spacing.x;
        let btn_pad = 2.0 * ui.spacing().button_padding.x;
        let sep_w = theme::SMALL_GAP + gap;
        let raw_chip_w = Self::cached_text_width(
            ui.ctx(),
            egui::Id::unique("top-bar-chip-w"),
            chip_words,
            theme::semibold(theme::BODY),
        );
        let chip_overhead = theme::STATUS_DOT_BOX + gap + btn_pad;
        let check_id = egui::Id::unique("top-bar-check-w");
        let check_w = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(check_id))
            .unwrap_or_else(|| {
                let w = prw_ui::splitrow::SplitRow::main_button_w(ui, "Check now");
                ui.ctx().data_mut(|d| d.insert_temp(check_id, w));
                w
            })
            + gap;
        let icons_w = 4.0 * theme::ICON_BUTTON.x + 3.0 * gap + sep_w + theme::BAR_GAP;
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
        let room = ui.available_width();
        let least_chip_w = raw_chip_w.min(LEAST_CHIP_TEXT);
        let chip_room = |interval_w: f32| room - interval_w - check_w - icons_w - chip_overhead;
        let full_w = self.interval_width(ui, PillLook::Full);
        let (pill, interval_w) = if chip_room(full_w) < least_chip_w {
            (PillLook::Short, self.interval_width(ui, PillLook::Short))
        } else {
            (PillLook::Full, full_w)
        };
        let chip_max_w = chip_room(interval_w).max(LEAST_CHIP_TEXT);
        let chip_w = raw_chip_w.min(chip_max_w) + chip_overhead;
        #[cfg(feature = "dev")]
        let (done_w, mode_w) = self.dev_strip_widths(ui);
        #[cfg(not(feature = "dev"))]
        let (done_w, mode_w) = (0.0, 0.0);
        let update_w = self
            .app
            .state
            .update
            .answer
            .as_ref()
            .map_or(0.0, |line| UpdateSpot { line }.min_width(ui) + gap);
        let widths = crate::status::StripWidths {
            fixed: chip_w + interval_w + check_w + icons_w,
            strip_sep: sep_w,
            status: crate::status::StatusButton::width(ui, status_count) + gap,
            dev_switch: dev_switch_w,
            dev_label: dev_label_w,
            load_text: prw_ui::loadmeter::text_width(ui.ctx()) + theme::WIDE_GAP,
            load_cells: prw_ui::loadmeter::cells_width() + gap,
            load_cores: prw_ui::loadmeter::cores_width(ui.ctx()),
            done: done_w,
            mode: mode_w,
            update: update_w,
        };
        BarFit {
            strip: crate::status::StripFit::fit(room, widths),
            pill,
            chip_text: chip_max_w,
        }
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
        state: &mut crate::state::State,
        count: usize,
        tone: Tone,
        fit: crate::status::StripFit,
        #[cfg(feature = "dev")] dev_on: bool,
    ) -> Option<Pane> {
        if !fit.status && !fit.load.text && !fit.done && !fit.dev.mode {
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
            let (about, read_reading): (LoadFor, fn() -> prw_ui::loadreading::Reading) = if dev_on {
                (LoadFor::Builds, crate::devpanes::DevPanes::load_reading)
            } else {
                (LoadFor::Reviews, Self::standard_load_reading)
            };
            #[cfg(not(feature = "dev"))]
            let (about, read_reading): (LoadFor, fn() -> prw_ui::loadreading::Reading) =
                (LoadFor::Reviews, Self::standard_load_reading);
            #[cfg(feature = "dev")]
            let limit = dev_on
                .then_some(&state.dev_panes)
                .and_then(|d| d.board())
                .and_then(|b| b.snap.load_limit);
            #[cfg(not(feature = "dev"))]
            let limit = None;
            prw_ui::loadmeter::show_with(
                ui,
                shown,
                colours,
                prw_ui::loadmeter::MeterSource {
                    about,
                    limit,
                    read_reading,
                    run_command: prw_core::process::command_output,
                },
            );
        }
        #[cfg(feature = "dev")]
        if fit.done && dev_on && state.dev_panes.has_board_read() {
            if fit.load.text {
                ui.add_space(theme::WIDE_GAP);
            }
            state.dev_panes.draw_done(ui);
        }
        #[cfg(feature = "dev")]
        if fit.dev.mode && dev_on && state.dev_panes.has_board_read() {
            if fit.load.text || fit.done {
                ui.add_space(theme::WIDE_GAP);
            }
            state.dev_panes.draw_mode(ui);
        }
        if !fit.status {
            return None;
        }
        if fit.load.text || fit.done || fit.dev.mode {
            ui.add_space(theme::WIDE_GAP);
        }
        #[cfg(feature = "dev")]
        if dev_on && state.dev_panes.has_board_read() {
            let dev_panes = &state.dev_panes;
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
            None => "Notifications: not read yet",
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
        let appearance = &self.app.state.settings.appearance;
        let menu = ThemeMenu {
            look: &appearance.look,
            busy: appearance.saving(),
        };
        let asked = ButtonPopup::under(&response)
            .kind(PopupKind::Menu)
            .show(|ui| menu.ui(ui))
            .and_then(|shown| shown.inner);
        if let Some(next) = asked {
            self.app.keep_look(next);
        }
    }
}
