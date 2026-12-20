use crate::app::App;
use crate::bars::Bars;
use crate::mainview::MainView;
use crate::pane::Pane;
use crate::queue::{QueueBar, QueueToneUi};
use crate::widthplan::{WidthInputs, WidthPlan};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align, Color32, Frame, Layout, Margin, Panel, Pos2, Response, RichText, Role, Sense, Ui,
};
use prw_ui::controls;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;

pub struct StatusBar<'a> {
    pub app: &'a mut App,
}

impl StatusBar<'_> {
    pub fn show(&mut self, ui: &mut Ui) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let frame = Frame::new()
            .fill(t.foot)
            .inner_margin(Margin::symmetric(theme::BAR_PAD_X, theme::BAR_PAD_Y));
        Panel::bottom("status_bar")
            .exact_size(theme::STATUS)
            .frame(frame)
            .show_separator_line(true)
            .show(ui, |ui| {
                Bars::scope_chrome(ui);
                let plan = self.plan(ui);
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
                        let answer = self.app.state.queue.answer();
                        let bars = answer
                            .into_iter()
                            .flat_map(|a| {
                                a.queues
                                    .iter()
                                    .filter(|q| cfg!(feature = "plus") || q.name != "mine")
                                    .rev()
                            })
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

    fn plan(&self, ui: &Ui) -> WidthPlan {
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
        let (left_text_w, left_close_w) = if let Some(words) = self.app.said.words() {
            (
                Some(prw_ui::parts::text_width(
                    ui.ctx(),
                    words,
                    status_font.clone(),
                )),
                theme::ICON_BUTTON.x + gap,
            )
        } else if let Some(waiting) = self.app.said.waiting() {
            (
                Some(prw_ui::parts::text_width(
                    ui.ctx(),
                    waiting,
                    status_font.clone(),
                )),
                0.0,
            )
        } else {
            (None, 0.0)
        };
        let queue_widths: Vec<f32> = self
            .app
            .state
            .queue
            .answer()
            .into_iter()
            .flat_map(|answer| {
                answer
                    .queues
                    .iter()
                    .filter(|q| cfg!(feature = "plus") || q.name != "mine")
                    .rev()
                    .map(|q| Self::queue_item_width(ui, &q.bar))
            })
            .collect();
        let cli_w = self
            .app
            .state
            .panel
            .answer
            .as_ref()
            .map(|a| a.cli_source.label.as_str())
            .filter(|label| !label.is_empty())
            .map(|label| prw_ui::parts::text_width(ui.ctx(), label, status_font.clone()));
        #[cfg(feature = "dev")]
        let dev_w = if self.app.frame.dev_tools_on() {
            self.app
                .state
                .dev_panes
                .builds_source()
                .map(|builds| prw_ui::parts::text_width(ui.ctx(), &builds.label, status_font))
        } else {
            None
        };
        #[cfg(not(feature = "dev"))]
        let dev_w = None;
        WidthPlan::compute(&WidthInputs {
            room: ui.available_width(),
            gap,
            version_w,
            left_text_w,
            left_close_w,
            queue_widths: &queue_widths,
            cli_w,
            dev_w,
        })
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
        let read_on = self.app.state.usage.answer().is_none_or(|a| a.read);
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
        widgets::raw_dot(ui, dot, t.on_chrome_tone(bar.tone.tone()));
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}
