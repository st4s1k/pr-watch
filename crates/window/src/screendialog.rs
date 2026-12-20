use crate::prw::Prw;
use crate::sessionkeys::SessionKeys;
use crate::sessions::{Input, ScreenHueUi, ScreenRun, ScreenSize, ScreenView, SCREEN_EVERY};
use eframe::egui::{
    self,
    containers::Sides,
    text::{LayoutJob, TextFormat},
    CentralPanel, Color32, EventFilter, FontId, Frame, Id, Label, Margin, Modal, Panel, Rect,
    RichText, Role, ScrollArea, Sense, Stroke, TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo,
};
use num_traits::ToPrimitive;
use prw_ui::controls;
use prw_ui::icons::Icon;
use prw_ui::question::{self, Answer, Question};
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use std::ops::Range;

const ALLOW: &str = "Allow input";

const WHY_NOT: [&str; 5] = [
    "This is a bad idea.",
    "A key can approve a tool, answer a question or stop the review.",
    "Esc interrupts the session.",
    "A key sent by mistake changes the PR's review.",
    "Your own terminal is the safe way. Run prw attach there.",
];

const ALL_KEYS: EventFilter = EventFilter {
    tab: true,
    horizontal_arrows: true,
    vertical_arrows: true,
    escape: true,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CellMetrics {
    pub width: f32,
    pub height: f32,
}

pub struct ScreenDialog;

impl ScreenDialog {
    pub fn show(ctx: &egui::Context, slot: &mut Option<ScreenView>, prw: &dyn Prw) {
        let Some(view) = slot.as_mut() else {
            return;
        };
        if Self::typing(view) {
            let keys = ctx.input_mut(|input| {
                let keys = SessionKeys::of(&input.events);
                input.events.retain(|event| !SessionKeys::takes(event));
                keys
            });
            view.type_in(prw, &keys);
        }
        let size = ctx.content_rect().size() * theme::SCREEN_SHARE;
        let modal =
            Modal::new(Id::unique("prw-session-screen")).show(ctx, |ui| Self::body(ui, view, size));
        Self::ask(ctx, view);
        if modal.inner || modal.should_close() {
            if let Some(view) = slot.take() {
                view.restore(prw);
            }
        }
    }

    fn typing(view: &ScreenView) -> bool {
        view.input == Input::On && view.is_live()
    }

    fn ask(ctx: &egui::Context, view: &mut ScreenView) {
        let Input::Asking { fresh } = view.input else {
            return;
        };
        let lines = WHY_NOT.map(String::from);
        let asked = Question {
            title: "Send your keys to this session?",
            lines: &lines,
            words: ALLOW,
            icon: Some(Icon::Unlock.image(theme::ICON)),
        };
        view.input = match question::show(ctx, asked, fresh) {
            Answer::Yes => Input::On,
            Answer::No => Input::Off,
            Answer::Waiting => Input::Asking { fresh: false },
        };
    }

    fn body(ui: &mut Ui, view: &mut ScreenView, size: Vec2) -> bool {
        let margin = f32::from(theme::KIT_CARD_PAD);
        Frame::new()
            .inner_margin(Margin::same(theme::KIT_CARD_PAD))
            .show(ui, |ui| {
                ui.set_width(size.x - 2.0 * margin);
                ui.set_height(size.y - 2.0 * margin);
                Self::content(ui, view)
            })
            .inner
    }

    fn content(ui: &mut Ui, view: &mut ScreenView) -> bool {
        let t = theme::tokens(ui.ctx());
        let mut closed = false;
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                ui.label(
                    RichText::new(view.name.as_str())
                        .font(theme::semibold(theme::TITLE))
                        .color(t.text),
                );
                Self::state(ui, view);
            },
            |ui| {
                closed = controls::close_mark(ui, "Close the screen").clicked();
            },
        );
        ui.separator();
        let words = Self::foot(view);
        let live = view.is_live();
        Panel::bottom("screen_foot")
            .exact_size(theme::ROW)
            .frame(Frame::new())
            .show_separator_line(words.is_some())
            .show(ui, |ui| {
                let Some(words) = words else {
                    return;
                };
                ui.horizontal_centered(|ui| {
                    if live {
                        Self::allow(ui, view);
                    }
                    ui.label(RichText::new(words).color(t.muted));
                });
            });
        CentralPanel::default()
            .frame(Frame::new())
            .show(ui, |ui| Self::screen(ui, view));
        closed
    }

    fn state(ui: &mut Ui, view: &ScreenView) {
        let t = theme::tokens(ui.ctx());
        match &view.screen {
            Some(screen) if screen.live => {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(theme::SMALL_GAP, theme::ROW), Sense::hover());
                widgets::dot(ui, rect.center(), t.green);
                let words = if view.input == Input::On {
                    "Input allowed · live"
                } else {
                    "View only · live"
                };
                ui.label(
                    RichText::new(words)
                        .font(theme::semibold(theme::SMALL))
                        .color(t.green),
                );
            }
            Some(_) => {
                ui.label(RichText::new("View only · ended").color(t.muted));
            }
            None => {
                ui.label(RichText::new("View only").color(t.muted));
            }
        }
    }

    fn allow(ui: &mut Ui, view: &mut ScreenView) {
        let t = theme::tokens(ui.ctx());
        let mut on = view.input == Input::On;
        if widgets::switch(ui, &mut on, ALLOW).clicked() {
            view.input = if on {
                Input::Asking { fresh: true }
            } else {
                Input::Off
            };
        }
        ui.label(RichText::new(ALLOW).color(t.text));
        ui.add_space(theme::SECTION_GAP);
    }

    fn foot(view: &ScreenView) -> Option<String> {
        let screen = view.screen.as_ref()?;
        Some(if screen.live {
            let keys = if view.input == Input::On {
                "Keys are sent. "
            } else {
                ""
            };
            let sized = if view.own_size {
                " Shown at the session's own size."
            } else {
                ""
            };
            let unsent = view
                .unsent
                .as_ref()
                .map(|why| format!(" A key did not reach the session. {why}"))
                .unwrap_or_default();
            format!("{keys}Every {SCREEN_EVERY} s while open.{sized}{unsent}")
        } else {
            "The session ended. This is its last screen.".into()
        })
    }

    pub(crate) fn font() -> FontId {
        FontId::monospace(theme::CODE_SIZE)
    }

    pub(crate) fn cell_metrics(ui: &Ui) -> CellMetrics {
        let font = Self::font();
        let (width, height) =
            ui.fonts_mut(|fonts| (fonts.glyph_width(&font, 'm'), fonts.row_height(&font)));
        CellMetrics { width, height }
    }

    pub(crate) fn room_size(ui: &Ui) -> ScreenSize {
        let metrics = Self::cell_metrics(ui);
        let space = ui.available_size();
        let cells = |fit: f32| {
            fit.clamp(0.0, f32::from(u16::MAX))
                .to_u16()
                .unwrap_or_default()
        };
        ScreenSize {
            cols: cells(space.x / metrics.width),
            rows: cells(space.y / metrics.height),
        }
    }

    pub(crate) fn room(ui: &Ui) -> (u16, u16) {
        let size = Self::room_size(ui);
        (size.cols, size.rows)
    }

    fn screen(ui: &mut Ui, view: &mut ScreenView) {
        let t = theme::tokens(ui.ctx());
        let (cols, rows) = Self::room(ui);
        view.fit(cols, rows);
        let dropped = std::mem::take(&mut view.dropped);
        let Some(screen) = &view.screen else {
            let why = view.failed.as_deref().filter(|_| !view.is_sizing());
            ui.label(RichText::new(why.unwrap_or("Sizing…")).color(t.muted));
            return;
        };
        if let Some(why) = &view.failed {
            ui.label(RichText::new(format!("The screen did not update: {why}")).color(t.amber));
        }
        if !screen.live {
            let when = if screen.ended.is_empty() {
                String::new()
            } else {
                format!(" {}", screen.ended)
            };
            ui.label(RichText::new(format!("Ended{when} · last screen")).color(t.muted));
        }
        let dim = !screen.live || view.is_sizing();
        let font = Self::font();
        let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
        let count = screen.rows.len();
        let height = count.to_f32().unwrap_or_default() * row_height;
        let mut area = ScrollArea::new([view.own_size, true])
            .id_salt("session_screen_scroll")
            .stick_to_bottom(true)
            .auto_shrink([false, false]);
        if !view.placed {
            area = area.vertical_scroll_offset(height);
            ui.ctx().request_discard("a screen opens at its bottom");
        } else if let Some(at) = view.scrolled_up.filter(|_| dropped > 0) {
            let gone = dropped.to_f32().unwrap_or_default() * row_height;
            area = area.vertical_scroll_offset((at - gone).max(0.0));
        }
        let mut drawn_from = 0.0;
        let shown = area.show_viewport(ui, |ui, viewport| {
            drawn_from = viewport.min.y;
            ui.set_height(height);
            let top = ui.max_rect().min;
            let width = ui.available_width();
            for index in Self::in_view(viewport, row_height, count) {
                let down = index.to_f32().unwrap_or_default() * row_height;
                let place =
                    Rect::from_min_size(top + Vec2::new(0.0, down), Vec2::new(width, row_height));
                let row = &screen.rows[index];
                if !row.is_empty() {
                    ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
                        let job = Self::job(row, dim, t);
                        ui.add(Label::new(job).wrap_mode(TextWrapMode::Extend));
                    });
                }
            }
        });
        if (shown.state.unclamped_offset().y - drawn_from).abs() >= 1.0 {
            ui.ctx().request_repaint();
        }
        view.placed = true;
        let at = shown.state.clamped_offset().y;
        view.scrolled_up = (at < height - shown.inner_rect.height() - 0.5).then_some(at);

        if Self::typing(view) {
            Self::hold_keys(ui, shown.inner_rect);
        }
    }

    pub fn in_view(viewport: Rect, row_height: f32, count: usize) -> Range<usize> {
        let row = |at: f32| at.max(0.0).to_usize().unwrap_or(count).min(count);
        let first = row((viewport.min.y / row_height).floor() - 1.0);
        let end = row((viewport.max.y / row_height).ceil() + 1.0);
        first..end
    }

    fn hold_keys(ui: &mut Ui, rect: egui::Rect) {
        let id = Id::unique("prw-session-keys");
        ui.interact(rect, id, Sense::focusable_noninteractive())
            .widget_info(|| WidgetInfo::labeled(Role::Terminal, true, "The session's keys"));
        ui.memory_mut(|memory| {
            memory.request_focus(id);
            memory.set_focus_lock_filter(id, ALL_KEYS);
        });
    }

    pub(crate) fn job(row: &[ScreenRun], dim: bool, t: &Palette) -> LayoutJob {
        let font = Self::font();
        let mut job = LayoutJob::default();
        for run in row {
            job.append(&run.text, 0.0, Self::format(run, dim, t, &font));
        }
        job
    }

    fn format(run: &ScreenRun, dim: bool, t: &Palette, font: &FontId) -> TextFormat {
        if dim {
            return TextFormat::simple(font.clone(), t.muted);
        }
        let ink = t.term_ink(run.fg.term_hue());
        let ink = if run.dim {
            ink.gamma_multiply(theme::TERM_DIM)
        } else {
            ink
        };
        TextFormat {
            font_id: font.clone(),
            color: ink,
            background: t
                .term_fill(run.bg.term_hue())
                .unwrap_or(Color32::TRANSPARENT),
            italics: run.style.italic,
            underline: if run.style.under {
                Stroke::new(theme::KIT_STROKE, ink)
            } else {
                Stroke::NONE
            },
            ..TextFormat::default()
        }
    }
}
