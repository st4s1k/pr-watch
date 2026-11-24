// What the review did, in a dialog over the window (the page's panel of a card's What it did): the title with Close, the PR with
// the run picker (or when and how long the pass took), the summary line, and two panes. Left, every step of the pass, the
// picked one lit with a blue edge; right, the picked step's every row in the order it ran, with its why under it and its count
// at the right, the app's own bookkeeping faint and nothing cut. A click or the arrow keys pick a step; Close, Escape and a press
// outside close it. About 92 % of the window, as the Stages map is. It draws what `prw` worded (`did::DidPanel`).
use crate::did::{DidPanel, DidRow, DidStep, DidView, StepState};
use eframe::egui::{
    self, text::LayoutJob, Align, Color32, ComboBox, Context, Frame, Id, Key, Layout, Margin,
    Modal, Pos2, Rect, RichText, Role, ScrollArea, Sense, Stroke, TextFormat, Ui, Vec2, WidgetInfo,
};
use egui_extras::{Size, StripBuilder};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, Mark};
use std::time::Duration;

/// How soon a read still in flight is looked at again, so its answer shows without a press.
const READING_AGAIN: Duration = Duration::from_millis(100);

/// What the dialog asks in a frame.
#[derive(Debug, PartialEq, Eq)]
enum Go {
    Close,
    /// A step picked.
    Step(usize),
    /// A run picked (`now` for the pass that runs).
    Run(String),
}

/// The dialog over its view.
pub struct DidDialog;

impl DidDialog {
    /// Draws the panel while one is open and does what the frame asked. Close, Escape and a press outside drop it.
    pub fn show(ctx: &Context, slot: &mut Option<DidView>, prw: &dyn crate::prw::Prw) {
        let Some(view) = slot.as_mut() else {
            return;
        };
        view.poll(prw);
        if view.is_reading() {
            ctx.request_repaint_after(READING_AGAIN);
        }
        let size = ctx.content_rect().size() * theme::STAGES_SHARE;
        let modal = Modal::new(Id::unique("prw-did")).show(ctx, |ui| Self::body(ui, view, size));
        let dismissed = modal.should_close();
        let go = modal.inner;
        if dismissed && go.is_none() || go == Some(Go::Close) {
            *slot = None;
            return;
        }
        match go {
            Some(Go::Step(step)) => view.pick(step),
            Some(Go::Run(at)) => view.choose(prw, &at),
            Some(Go::Close) | None => {}
        }
    }

    fn body(ui: &mut Ui, view: &DidView, size: Vec2) -> Option<Go> {
        let margin = f32::from(theme::KIT_CARD_PAD);
        let (stepped, go) = Frame::new()
            .inner_margin(Margin::same(theme::KIT_CARD_PAD))
            .show(ui, |ui| {
                ui.set_width(size.x - 2.0 * margin);
                ui.set_height(size.y - 2.0 * margin);
                let go = Self::content(ui, view);
                (Self::arrows(ui, view), go)
            })
            .inner;
        go.or(stepped.map(Go::Step))
    }

    /// The arrow keys pick the step above or below.
    fn arrows(ui: &Ui, view: &DidView) -> Option<usize> {
        let last = view.panel.steps.len().checked_sub(1)?;
        let step = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if step(Key::ArrowUp) {
            Some(view.picked.saturating_sub(1))
        } else if step(Key::ArrowDown) {
            Some((view.picked + 1).min(last))
        } else {
            None
        }
    }

    fn content(ui: &mut Ui, view: &DidView) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let panel = &view.panel;
        let mut go = Self::head(ui, panel);
        go = go.or(Self::sub(ui, view));
        if let Some(why) = &view.failed {
            ui.label(RichText::new(why).color(t.amber));
        }
        Self::summary(ui, panel);
        if panel.steps.is_empty() {
            ui.label(RichText::new(&panel.none).color(t.muted));
            return go;
        }
        go.or(Self::panes(ui, view))
    }

    /// The title and Close.
    fn head(ui: &mut Ui, panel: &DidPanel) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let mut close = false;
        egui::containers::Sides::new()
            .shrink_left()
            .truncate()
            .show(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(&panel.title)
                            .font(theme::semibold(theme::TITLE))
                            .color(t.text),
                    );
                },
                |ui| {
                    close =
                        widgets::icon_button(ui, Icon::Cross, "Close What it did", false).clicked()
                },
            );
        close.then_some(Go::Close)
    }

    /// The PR, and the run picker (the pass that runs, then each run), or when and how long the pass took.
    fn sub(ui: &mut Ui, view: &DidView) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.horizontal(|ui| {
            let name = format!("{} #{}", view.repo, view.number);
            ui.label(
                RichText::new(name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            if !view.picks() {
                ui.label(RichText::new(&view.panel.head).color(t.muted));
                return;
            }
            let choices = view.choices();
            let face = choices
                .iter()
                .find(|(at, _, _)| *at == view.at)
                .map_or(String::new(), |(_, label, _)| label.clone());
            let ink = if view.amber() { t.amber } else { t.text };
            ComboBox::from_id_salt("did-run")
                .selected_text(RichText::new(face).color(ink))
                .width(theme::KIT_FIELD_WIDTH * 2.0)
                .wrap_mode(egui::TextWrapMode::Extend)
                .show_ui(ui, |ui| {
                    for (at, label, amber) in &choices {
                        let words =
                            RichText::new(label).color(if *amber { t.amber } else { t.text });
                        if ui.selectable_label(*at == view.at, words).clicked() && *at != view.at {
                            go = Some(Go::Run(at.clone()));
                        }
                    }
                })
                .response
                .widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "Pick a run"));
        });
        go
    }

    /// "6 steps done · 2 skipped · 61 actions" and the result in its tone.
    fn summary(ui: &mut Ui, panel: &DidPanel) {
        let t = theme::tokens(ui.ctx());
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            for part in &panel.summary {
                ui.label(RichText::new(part).color(t.muted));
            }
            if let Some(result) = &panel.result {
                ui.label(
                    RichText::new(&result.words)
                        .font(theme::semibold(theme::BODY))
                        .color(Self::tone(&result.tone).colour(t)),
                );
            }
        });
        ui.separator();
    }

    fn tone(name: &str) -> Tone {
        match name {
            "green" => Tone::Green,
            "red" => Tone::Red,
            "amber" => Tone::Amber,
            _ => Tone::Muted,
        }
    }

    /// The steps at the left, the picked step's rows at the right, each scrolling on its own.
    fn panes(ui: &mut Ui, view: &DidView) -> Option<Go> {
        let mut go = None;
        StripBuilder::new(ui)
            .size(Size::exact(theme::STAGES_LIST))
            .size(Size::remainder())
            .horizontal(|mut strip| {
                strip.cell(|ui| {
                    ScrollArea::vertical()
                        .id_salt("did-steps")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
                            for (at, step) in view.panel.steps.iter().enumerate() {
                                if Self::entry(ui, step, at == view.picked) {
                                    go = Some(Go::Step(at));
                                }
                            }
                        });
                });
                strip.cell(|ui| {
                    if let Some(step) = view.panel.steps.get(view.picked) {
                        ScrollArea::vertical()
                            .id_salt(("did-rows", view.picked, &view.at))
                            .auto_shrink([false, false])
                            .show(ui, |ui| Self::rows(ui, step));
                    }
                });
            });
        go
    }

    /// A step of the left pane: its mark, name, actions and what it does. True when pressed.
    fn entry(ui: &mut Ui, step: &DidStep, picked: bool) -> bool {
        let t = theme::tokens(ui.ctx());
        let pad = f32::from(theme::DETAIL_PAD_X);
        let width = ui.available_width();
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, theme::ROW * 2.0), Sense::click());
        response
            .widget_info(|| WidgetInfo::selected(Role::Button, true, picked, step.name.as_str()));
        if picked {
            ui.painter()
                .rect_filled(rect, 0.0, t.blue.gamma_multiply(theme::MAP_DONE_WASH));
            let edge = Rect::from_min_size(rect.min, Vec2::new(theme::TIGHT_GAP, rect.height()));
            ui.painter().rect_filled(edge, 0.0, t.blue);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let mark_at = Pos2::new(
            rect.left() + pad + theme::MARK_BOX / 2.0,
            rect.top() + theme::ROW / 2.0,
        );
        Self::mark(ui, t, step.state, mark_at);
        let left = rect.left() + pad + theme::MARK_BOX + theme::SMALL_GAP;
        let name =
            ui.painter()
                .layout_no_wrap(step.name.clone(), theme::semibold(theme::BODY), t.text);
        let top = rect.top() + (theme::ROW - name.size().y) / 2.0;
        let name_width = name.size().x;
        ui.painter().galley(Pos2::new(left, top), name, t.text);
        if !step.count.is_empty() {
            let count = ui.painter().layout_no_wrap(
                step.count.clone(),
                theme::regular(theme::SMALL),
                t.muted,
            );
            let at = Pos2::new(rect.right() - pad - count.size().x, top);
            if at.x > left + name_width {
                ui.painter().galley(at, count, t.muted);
            }
        }
        let says = widgets::truncated(
            ui,
            &step.says,
            theme::regular(theme::SMALL),
            t.muted,
            (rect.right() - pad - left).max(0.0),
        );
        ui.painter()
            .galley(Pos2::new(left, rect.top() + theme::ROW), says, t.muted);
        response.on_hover_text(&step.says).clicked()
    }

    /// The sign of a step: a check when done, a spinner while it works, a dash when skipped, a hollow ring while it waits.
    fn mark(ui: &mut Ui, t: &Palette, state: StepState, at: Pos2) {
        let size = Vec2::splat(theme::ICON);
        let rect = Rect::from_center_size(at, size);
        match state {
            StepState::Done => Icon::Check.paint(ui, rect, t.green),
            StepState::Working => Spin::paint(
                ui,
                Rect::from_center_size(at, Vec2::splat(theme::SPINNER_SMALL)),
                t.blue,
            ),
            StepState::Skipped => Icon::Minus.paint(ui, rect, t.muted),
            StepState::Waiting => widgets::mark(ui, at, Mark::Hollow),
        }
    }

    /// The picked step's name and what it does, then every row it recorded, or why there is none.
    fn rows(ui: &mut Ui, step: &DidStep) {
        let t = theme::tokens(ui.ctx());
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
            ui.label(
                RichText::new(&step.name)
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            for part in [&step.says, &step.count]
                .into_iter()
                .filter(|part| !part.is_empty())
            {
                ui.label(RichText::new(format!("\u{b7} {part}")).color(t.muted));
            }
        });
        ui.add_space(theme::ROW_GAP);
        if !step.empty.is_empty() {
            ui.label(RichText::new(&step.empty).color(t.muted));
        }
        for row in &step.rows {
            Self::row(ui, row);
        }
    }

    /// One row: what it did, with the code in monospace, its why under it and "×3" at the right. The app's own is faint.
    fn row(ui: &mut Ui, row: &DidRow) {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let ink = if row.book { t.faint } else { t.text };
        let muted = if row.book { t.faint } else { t.muted };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width() - theme::KIT_BADGE_SIZE.x);
                ui.add(egui::Label::new(Self::what(row, ink)).wrap());
                if !row.why.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&row.why).color(muted)).wrap())
                        .on_hover_text(&row.why);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.label(RichText::new(&row.count).color(muted));
            });
        });
        ui.add_space(theme::ROW_GAP);
    }

    /// The words of a row, the code in monospace.
    fn what(row: &DidRow, ink: Color32) -> LayoutJob {
        let mut job = LayoutJob::default();
        for part in &row.what {
            let font = if part.code {
                egui::FontId::monospace(theme::BODY)
            } else {
                theme::regular(theme::BODY)
            };
            job.append(&part.t, 0.0, TextFormat::simple(font, ink));
        }
        job
    }
}
