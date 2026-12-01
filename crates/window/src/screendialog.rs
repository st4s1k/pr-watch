use crate::prw::Prw;
use crate::sessionkeys::SessionKeys;
use crate::sessions::{Input, Screen, ScreenRun, ScreenView, SCREEN_EVERY};
use eframe::egui::{
    self,
    containers::Sides,
    text::{LayoutJob, TextFormat},
    CentralPanel, Color32, EventFilter, FontId, Frame, Id, Label, Margin, Modal, Panel, RichText,
    Role, ScrollArea, Sense, Stroke, TextWrapMode, Ui, Vec2, WidgetInfo,
};
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::question::{self, Answer, Question};
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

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
                closed = widgets::icon_button(ui, Icon::Cross, "Close the screen", false).clicked()
            },
        );
        ui.separator();
        if let Some(words) = Self::foot(view) {
            let live = view.is_live();
            Panel::bottom("screen_foot")
                .exact_size(theme::ROW)
                .frame(Frame::new())
                .show_separator_line(true)
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        if live {
                            Self::allow(ui, view);
                        }
                        ui.label(RichText::new(words).color(t.muted));
                    });
                });
        }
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
                "Keys are sent."
            } else {
                "Keys are not sent."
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
            format!("{keys} Every {SCREEN_EVERY} s while open.{sized}{unsent}")
        } else {
            "The session ended. This is its last screen.".into()
        })
    }

    fn font() -> FontId {
        FontId::monospace(theme::CODE_SIZE)
    }

    fn room(ui: &Ui) -> (u16, u16) {
        let font = Self::font();
        let (width, height) =
            ui.fonts_mut(|fonts| (fonts.glyph_width(&font, 'm'), fonts.row_height(&font)));
        let space = ui.available_size();
        let cells = |fit: f32| {
            fit.clamp(0.0, f32::from(u16::MAX))
                .to_u16()
                .unwrap_or_default()
        };
        (cells(space.x / width), cells(space.y / height))
    }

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
        let shown = ScrollArea::both()
            .id_salt("session_screen_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(Label::new(Self::job(screen, t)).wrap_mode(TextWrapMode::Extend));
            });
        if Self::typing(view) {
            Self::hold_keys(ui, shown.inner_rect);
        }
        if live {
            view.fit(cols, rows);
        }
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
