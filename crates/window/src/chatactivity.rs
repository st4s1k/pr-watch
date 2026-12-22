use crate::chat::{Activity, FileTrace};
use crate::chataddress::ChatAddress;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align, CornerRadius, FontId, Frame, Label, Layout, Margin, Pos2, Rect, Response, RichText,
    Role, Sense, TextFormat, Ui, Vec2, WidgetInfo,
};
use prw_types::clock;
use prw_ui::theme::{self, Tone};
use prw_ui::widgets;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TraceGo {
    Fold,
    Stop,
    File(PathBuf),
}

pub struct ActivityView<'a> {
    pub activity: &'a Activity,
}

impl ActivityView<'_> {
    pub fn working_row(
        &self,
        ui: &mut Ui,
        open: &mut bool,
        working: &str,
        now_since: &str,
        can_stop: bool,
        stop: impl FnOnce(&mut Ui) -> bool,
    ) -> Option<TraceGo> {
        let t = theme::tokens(ui.ctx());
        let secs = self.activity.live_secs(clock::now());
        if !self.activity.started_at.is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
        let summary = self.activity.summary(secs);
        let step = Self::live_step(ui, working, now_since);
        let stopped = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                prw_ui::spin::Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let stopped = can_stop && stop(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if Self::fold_button(ui, *open, &summary).clicked() {
                            *open = !*open;
                        }
                    });
                    stopped
                })
                .inner
            })
            .inner;
        let mut file = None;
        if *open {
            ui.add_space(theme::TIGHT_GAP);
            file = self.trace_box(ui, secs, (!step.is_empty()).then_some(step.as_str()));
        } else if !step.is_empty() {
            Frame::new()
                .inner_margin(Margin {
                    left: 20,
                    right: 0,
                    top: 2,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    ui.add(Label::new(RichText::new(&step).color(t.muted)).truncate());
                });
        }
        stopped.then_some(TraceGo::Stop).or(file.map(TraceGo::File))
    }

    pub fn done_fold(&self, ui: &mut Ui, open: bool) -> Option<TraceGo> {
        let secs = self.activity.duration_secs.max(0);
        let summary = self.activity.summary(secs);
        let toggled = ui
            .horizontal(|ui| Self::fold_button(ui, open, &summary).clicked())
            .inner;
        let mut file = None;
        if open {
            ui.add_space(theme::TIGHT_GAP);
            file = self.trace_box(ui, secs, None);
        }
        toggled.then_some(TraceGo::Fold).or(file.map(TraceGo::File))
    }

    fn live_step(ui: &Ui, working: &str, now_since: &str) -> String {
        let began = clock::parse(now_since).filter(|_| !working.is_empty());
        match began {
            Some(began) => {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(1));
                format!(
                    "{working} \u{b7} {}",
                    Activity::compact_duration(clock::now() - began)
                )
            }
            None => working.to_string(),
        }
    }

    fn fold_button(ui: &mut Ui, open: bool, summary: &str) -> Response {
        let t = theme::tokens(ui.ctx());
        let caret_box = 14.0;
        let gap = theme::TIGHT_GAP;
        let avail = ui.available_width().max(caret_box + gap + 20.0);
        let max_text = (avail - caret_box - gap).max(0.0);
        let layout_text = |ui: &Ui, colour| {
            let mut job = LayoutJob::single_section(
                summary.to_owned(),
                TextFormat::simple(theme::regular(theme::BODY), colour),
            );
            job.wrap = TextWrapping {
                max_width: max_text,
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('\u{2026}'),
            };
            ui.painter().layout_job(job)
        };
        let galley = layout_text(ui, t.muted);
        let cut = galley.elided;
        let width = (caret_box + gap + galley.size().x).min(avail);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, theme::ROW), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, summary));
        let hovered = response.hovered() || theme::forced_hover(ui.ctx());
        let ink = if hovered { t.text } else { t.muted };
        let caret_center = Pos2::new(rect.left() + caret_box / 2.0, rect.center().y);
        widgets::caret_coloured(ui, caret_center, open, ink);
        let galley = if hovered {
            layout_text(ui, ink)
        } else {
            galley
        };
        let text_pos = Pos2::new(
            rect.left() + caret_box + gap,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(text_pos, galley, ink);
        if cut {
            response.on_hover_text(summary)
        } else {
            response
        }
    }

    fn trace_box(&self, ui: &mut Ui, secs: i64, live_step: Option<&str>) -> Option<PathBuf> {
        let t = theme::tokens(ui.ctx());
        let shown = Frame::new()
            .fill(t.well)
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(Margin {
                left: 12,
                right: 10,
                top: 8,
                bottom: 8,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::SMALL_GAP;
                if !self.activity.thinking.is_empty() {
                    let text = if secs > 0 {
                        format!(
                            "Thought {} \u{2014} {}",
                            Activity::compact_duration(secs),
                            self.activity.thinking
                        )
                    } else {
                        self.activity.thinking.clone()
                    };
                    ui.add(Label::new(RichText::new(text).color(t.muted)).wrap());
                }
                if !self.activity.commands.is_empty() {
                    self.commands(ui);
                }
                let file = (!self.activity.files.is_empty())
                    .then(|| self.files(ui))
                    .flatten();
                if let Some(step) = live_step {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                        prw_ui::spin::Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
                        ui.add(Label::new(RichText::new(step).color(t.muted)).truncate());
                    });
                }
                file
            });
        let rect = shown.response.rect;
        let rule = Rect::from_min_max(rect.left_top(), Pos2::new(rect.left() + 2.0, rect.bottom()));
        ui.painter().rect_filled(rule, 0.0, t.edge);
        shown.inner
    }

    fn commands(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let total = self.activity.commands.len();
        let failed = self.activity.failed_commands();
        let word = if total == 1 { "command" } else { "commands" };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            ui.label(
                RichText::new(format!("Ran {total} {word}"))
                    .font(theme::semibold(theme::SMALL))
                    .color(t.text),
            );
            if failed > 0 {
                Self::pill(ui, &format!("{failed} failed"));
            }
        });
        for cmd in &self.activity.commands {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if cmd.failed {
                        Self::pill(ui, "failed");
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(RichText::new("\u{b7}").color(t.faint));
                        ui.add(
                            Label::new(
                                RichText::new(&cmd.command)
                                    .font(FontId::monospace(theme::CODE_SIZE))
                                    .color(t.muted),
                            )
                            .truncate(),
                        );
                    });
                });
            });
        }
    }

    fn files(&self, ui: &mut Ui) -> Option<PathBuf> {
        let read: Vec<&FileTrace> = self.activity.files.iter().filter(|f| !f.edited).collect();
        let edited: Vec<&FileTrace> = self.activity.files.iter().filter(|f| f.edited).collect();
        let read = (!read.is_empty())
            .then(|| Self::file_group(ui, "Read", &read))
            .flatten();
        let edited = (!edited.is_empty())
            .then(|| Self::file_group(ui, "Edited", &edited))
            .flatten();
        read.or(edited)
    }

    fn file_group(ui: &mut Ui, verb: &str, list: &[&FileTrace]) -> Option<PathBuf> {
        let t = theme::tokens(ui.ctx());
        let n = list.len();
        let word = if n == 1 { "file" } else { "files" };
        ui.horizontal_wrapped(|ui| {
            let mut opened = None;
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            ui.label(
                RichText::new(format!("{verb} {n} {word}:"))
                    .font(theme::semibold(theme::SMALL))
                    .color(t.text),
            );
            for file in list {
                let clicked = widgets::link(ui, &file.name, false)
                    .on_hover_text(&file.path)
                    .clicked();
                if clicked {
                    opened = ChatAddress(&file.path).click(ui.ctx()).or(opened);
                }
            }
            opened
        })
        .inner
    }

    fn pill(ui: &mut Ui, text: &str) {
        let width = widgets::badge_width(ui, text);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, theme::BADGE_SIDE + 4.0), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
        widgets::badge(ui, rect, text, Tone::Amber);
    }
}
