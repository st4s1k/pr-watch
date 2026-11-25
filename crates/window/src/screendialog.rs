// A session's screen in a dialog over the window, view only (DECISIONS "A session's terminal is your own (`prw attach`); the
// page only watches it", its Then of 2026-11-08): the session's name, "View only · live" and a close ×, the screen as text in
// the palette's colours scrolled both ways, and a line under it that says what it is. About 80 % of the window's width and
// height, the window dimmed behind it; ×, Escape and a press on the dim close it. Nothing here sends a key. The monospace
// face has no bold cut, so bold text is drawn as plain text.
use crate::prw::Prw;
use crate::sessions::{Screen, ScreenRun, ScreenView, SCREEN_EVERY};
use eframe::egui::{
    self,
    containers::Sides,
    text::{LayoutJob, TextFormat},
    CentralPanel, Color32, FontId, Frame, Id, Label, Margin, Modal, Panel, RichText, ScrollArea,
    Sense, Stroke, TextWrapMode, Ui, Vec2,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

/// A session's screen in its dialog.
pub struct ScreenDialog;

impl ScreenDialog {
    /// Draws the dialog while a screen is open. ×, Escape and a press outside close it: the screen is dropped, and the
    /// reads of it stop.
    pub fn show(ctx: &egui::Context, slot: &mut Option<ScreenView>, prw: &dyn Prw) {
        let Some(view) = slot.as_mut() else {
            return;
        };
        let size = ctx.content_rect().size() * theme::SCREEN_SHARE;
        let modal =
            Modal::new(Id::unique("prw-session-screen")).show(ctx, |ui| Self::body(ui, view, size));
        if modal.inner || modal.should_close() {
            if let Some(view) = slot.take() {
                view.restore(prw);
            }
        }
    }

    /// The dialog's content, `size` wide and high with its margin: its head, the screen and its foot. True when × was pressed.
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

    /// The head, the screen and the foot, in the room `body` made.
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
                closed = widgets::icon_button(ui, Icon::Cross, "Close the screen", false).clicked()
            },
        );
        ui.separator();
        if let Some(words) = Self::foot(view) {
            Panel::bottom("screen_foot")
                .exact_size(theme::ROW)
                .frame(Frame::new())
                .show_separator_line(true)
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| ui.label(RichText::new(words).color(t.muted)));
                });
        }
        CentralPanel::default()
            .frame(Frame::new())
            .show(ui, |ui| Self::screen(ui, view));
        closed
    }

    /// The head's label: "View only · live" with a green dot, "View only · ended", or "View only" while there is no screen.
    fn state(ui: &mut Ui, view: &ScreenView) {
        let t = theme::tokens(ui.ctx());
        match &view.screen {
            Some(screen) if screen.live => {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(theme::SMALL_GAP, theme::ROW), Sense::hover());
                widgets::dot(ui, rect.center(), t.green);
                ui.label(
                    RichText::new("View only · live")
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

    /// The foot's words: that no key is sent and how often a live screen is read, or that an ended one is the last screen.
    fn foot(view: &ScreenView) -> Option<String> {
        let screen = view.screen.as_ref()?;
        Some(if screen.live {
            format!(
                "Keys are not sent. Every {} s while open.",
                SCREEN_EVERY as u32
            )
        } else {
            "The session ended. This is its last screen.".into()
        })
    }

    /// The monospace face the screen is drawn in.
    fn font() -> FontId {
        FontId::monospace(theme::CODE_SIZE)
    }

    /// The columns and rows of the room `ui` has left, in the screen's own face.
    fn room(ui: &Ui) -> (u16, u16) {
        let font = Self::font();
        let (width, height) =
            ui.fonts_mut(|fonts| (fonts.glyph_width(&font, 'm'), fonts.row_height(&font)));
        let space = ui.available_size();
        ((space.x / width) as u16, (space.y / height) as u16)
    }

    /// The screen, or why there is none: a failed read of a screen already shown says so above it. A live screen tells the
    /// view how many columns and rows fit, for the session to be sized to.
    fn screen(ui: &mut Ui, view: &mut ScreenView) {
        let t = theme::tokens(ui.ctx());
        let Some(screen) = &view.screen else {
            let words = view.failed.as_deref().unwrap_or("Reading the screen…");
            ui.label(RichText::new(words).color(t.muted));
            return;
        };
        let live = screen.live;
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
        let (cols, rows) = Self::room(ui);
        ScrollArea::both()
            .id_salt("session_screen_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(Label::new(Self::job(screen, t)).wrap_mode(TextWrapMode::Extend));
            });
        if live {
            view.fit(cols, rows);
        }
    }

    /// The screen as one text: each run in its colours, a row to a line.
    fn job(screen: &Screen, t: &Palette) -> LayoutJob {
        let font = Self::font();
        let mut job = LayoutJob::default();
        for row in &screen.rows {
            for run in row {
                job.append(&run.text, 0.0, Self::format(run, screen.live, t, &font));
            }
            job.append("\n", 0.0, TextFormat::simple(font.clone(), t.text));
        }
        job
    }

    /// How a run is drawn: its colours, dimmed when it says so, with italics and an underline when it has them. An ended
    /// screen is all muted, with no grounds.
    fn format(run: &ScreenRun, live: bool, t: &Palette, font: &FontId) -> TextFormat {
        if !live {
            return TextFormat::simple(font.clone(), t.muted);
        }
        let ink = t.term_ink(run.fg.into());
        let ink = if run.dim {
            ink.gamma_multiply(theme::TERM_DIM)
        } else {
            ink
        };
        TextFormat {
            font_id: font.clone(),
            color: ink,
            background: t.term_fill(run.bg.into()).unwrap_or(Color32::TRANSPARENT),
            italics: run.italic,
            underline: if run.under {
                Stroke::new(theme::KIT_STROKE, ink)
            } else {
                Stroke::NONE
            },
            ..TextFormat::default()
        }
    }
}
