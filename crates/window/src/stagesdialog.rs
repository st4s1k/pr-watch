// The Stages map in a dialog over the window (the page's popup of a ticket row's or a PR card's "Stages"): the head with Back
// to the map it was opened from and Close, the ticket or the PR, one line (done, now and to go, or a story's subtasks), the
// list beside the picture, and the picture's legend at its foot. About 92 % of the window's width and height, the window
// dimmed behind it; Close, Escape and a press on the dim close it. It is read when it opens and when another map is picked,
// never by a timer. A PR's dialog with several PRs on its ticket picks between them in a list of its own.
use crate::prw::Prw;
use crate::stages::{Kind, LegendMark, Piece, StagesAnswer, StagesView};
use crate::stagesdiagram::Diagram;
use crate::stageslist::{List, ListGo};
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, CentralPanel, ComboBox, Context, Frame, Id, Margin,
    Modal, Panel, RichText, ScrollArea, Sense, TextFormat, Ui, Vec2,
};
use egui_extras::{Size, StripBuilder};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette, Tone};
use prw_ui::widgets::{self, Mark};
use std::time::Duration;

/// How soon a map still being read is looked at again, so the answer shows without a press.
const READING_AGAIN: Duration = Duration::from_millis(100);

/// What the dialog's head and body ask for in a frame.
#[derive(Debug, PartialEq, Eq)]
enum Go {
    Close,
    Back,
    /// Another PR of the ticket, picked in the list of the map's head: it replaces this map, so Back is unchanged.
    Pick(String),
    List(ListGo),
    /// The picture's box of this name was pressed: its row shows.
    Box(String),
}

/// The Stages map in its dialog.
pub struct StagesDialog;

impl StagesDialog {
    /// Draws the dialog while a map is open, and does what the frame asked: Close, Escape and a press outside drop the map,
    /// and the read with it; Back, a PR picked or a subtask or PR opened reads another map.
    pub fn show(ctx: &Context, slot: &mut Option<StagesView>, prw: &dyn Prw) {
        crate::profile_fn!();
        let Some(view) = slot.as_mut() else {
            return;
        };
        view.poll();
        if view.is_reading() {
            ctx.request_repaint_after(READING_AGAIN);
        }
        let size = ctx.content_rect().size() * theme::STAGES_SHARE;
        let modal = Modal::new(Id::unique("prw-stages")).show(ctx, |ui| Self::body(ui, view, size));
        let dismissed = modal.should_close();
        let go = modal.inner;
        if dismissed && go.is_none() || go == Some(Go::Close) {
            *slot = None;
            return;
        }
        match go {
            Some(Go::Back) => view.back(prw),
            Some(Go::Pick(key)) => view.pick(prw, key),
            Some(Go::List(ListGo::Open(key))) => view.go(prw, key),
            Some(Go::List(ListGo::Flip(key))) => view.flip(&key),
            Some(Go::Box(id)) => view.reveal(&id),
            Some(Go::Close) | None => {}
        }
    }

    /// The dialog's content, `size` wide and high with its margin.
    fn body(ui: &mut Ui, view: &mut StagesView, size: Vec2) -> Option<Go> {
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

    /// The head, the ticket line, the one line of words, the notes and the body, in the room `body` made.
    fn content(ui: &mut Ui, view: &mut StagesView) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let mut go = Self::head(ui, view);
        let Some(answer) = view.answer.clone() else {
            let words = view.failed.as_deref().unwrap_or("Reading Stages\u{2026}");
            let ink = if view.failed.is_some() {
                t.red
            } else {
                t.muted
            };
            ui.label(RichText::new(words).color(ink));
            return go;
        };
        go = go.or(Self::sub(ui, &answer));
        Self::line(ui, t, &answer.line);
        for note in [&answer.kept, &answer.note]
            .into_iter()
            .filter(|note| !note.is_empty())
        {
            ui.label(RichText::new(note.as_str()).color(t.muted));
        }
        go.or(Self::columns(ui, view, &answer))
    }

    /// Back (to the map this one was opened from), the title and Close.
    fn head(ui: &mut Ui, view: &StagesView) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let (mut back, mut close) = (false, false);
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                if let Some(name) = view.back_name() {
                    back = widgets::link(ui, &format!("Back to {name}"), false).clicked();
                }
                ui.label(
                    RichText::new("Stages")
                        .font(theme::semibold(theme::TITLE))
                        .color(t.text),
                );
            },
            |ui| close = widgets::icon_button(ui, Icon::Cross, "Close Stages", false).clicked(),
        );
        match (close, back) {
            (true, _) => Some(Go::Close),
            (_, true) => Some(Go::Back),
            _ => None,
        }
    }

    /// The ticket and the repo, and for a PR whose ticket has several, the list that picks between them.
    fn sub(ui: &mut Ui, answer: &StagesAnswer) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(answer.sub.as_str()).color(t.muted));
            if answer.kind == Kind::Pr && answer.prs.len() > 1 {
                let shown = answer.prs.iter().find(|one| one.pr == answer.key);
                let face = shown.map_or("PR".to_string(), |one| Self::pr_name(&one.pr));
                ComboBox::from_id_salt("stages-pick")
                    .selected_text(face)
                    .width(theme::KIT_FIELD_WIDTH / 2.0)
                    .wrap_mode(egui::TextWrapMode::Extend)
                    .show_ui(ui, |ui| {
                        for one in &answer.prs {
                            let on = one.pr == answer.key;
                            if ui.selectable_label(on, Self::pr_name(&one.pr)).clicked() && !on {
                                go = Some(Go::Pick(one.pr.clone()));
                            }
                        }
                    });
            }
        });
        go
    }

    /// `api #195` for `api#195`.
    fn pr_name(key: &str) -> String {
        let number = key.split('#').nth(1).unwrap_or(key);
        format!("PR #{number}")
    }

    /// The line between two rules: "3 done · now Building: words · 4 to go", the numbers and the one it is in in bold.
    fn line(ui: &mut Ui, t: &Palette, pieces: &[Piece]) {
        let mut job = LayoutJob::default();
        for piece in pieces {
            let (font, ink) = match (piece.b, piece.tone.as_str()) {
                (true, "") => (theme::semibold(theme::BODY), t.text),
                (true, tone) => (theme::semibold(theme::BODY), Self::tone(tone).colour(t)),
                (false, _) => (theme::regular(theme::BODY), t.muted),
            };
            job.append(&piece.t, 0.0, TextFormat::simple(font, ink));
        }
        job.wrap.max_width = ui.available_width();
        ui.separator();
        ui.label(job);
        ui.separator();
    }

    fn tone(name: &str) -> Tone {
        match name {
            "run" => Tone::Blue,
            "merged" => Tone::Green,
            _ => Tone::Amber,
        }
    }

    /// The list, and beside it the picture with its legend.
    fn columns(ui: &mut Ui, view: &mut StagesView, answer: &StagesAnswer) -> Option<Go> {
        let mut go = None;
        let shown = view.shown.clone();
        StripBuilder::new(ui)
            .size(Size::exact(theme::STAGES_LIST))
            .size(Size::remainder())
            .horizontal(|mut strip| {
                strip.cell(|ui| {
                    ScrollArea::vertical()
                        .id_salt("stages-list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            go = go.take().or(List {
                                answer,
                                shown: &shown,
                            }
                            .ui(ui)
                            .map(Go::List));
                        });
                });
                strip.cell(|ui| {
                    go = go.take().or(Self::picture(ui, view, answer));
                });
            });
        go
    }

    /// The picture over its legend. Gives the box pressed.
    fn picture(ui: &mut Ui, view: &mut StagesView, answer: &StagesAnswer) -> Option<Go> {
        let mut go = None;
        Panel::bottom("stages-legend")
            .exact_size(theme::ROW + theme::SMALL_GAP)
            .frame(Frame::new())
            .show_separator_line(true)
            .show(ui, |ui| Self::legend(ui, answer));
        CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            let mut diagram = Diagram {
                picture: &answer.picture,
                zoom: &mut view.zoom,
            };
            go = diagram.ui(ui).map(Go::Box);
        });
        go
    }

    /// The picture's legend, one line: each mark and what it says.
    fn legend(ui: &mut Ui, answer: &StagesAnswer) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            for item in &answer.legend {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(theme::MARK_BOX, theme::ROW), Sense::hover());
                match item.mark {
                    LegendMark::Done => {
                        let size = Vec2::splat(theme::ICON);
                        Icon::Check.paint(
                            ui,
                            egui::Rect::from_center_size(rect.center(), size),
                            t.green,
                        );
                    }
                    LegendMark::Waits => widgets::mark(ui, rect.center(), Mark::Ring(Tone::Amber)),
                    LegendMark::Run => widgets::mark(ui, rect.center(), Mark::Ring(Tone::Blue)),
                    LegendMark::Go => widgets::mark(ui, rect.center(), Mark::Hollow),
                    LegendMark::Holds => {
                        let swatch = egui::Rect::from_center_size(
                            rect.center(),
                            Vec2::splat(theme::SMALL_GAP * 2.0),
                        );
                        ui.painter().rect_filled(
                            swatch,
                            theme::corner(),
                            t.blue.gamma_multiply(theme::MAP_WASH),
                        );
                    }
                    LegendMark::Off => {}
                }
                ui.label(RichText::new(item.text.as_str()).color(t.muted));
            }
        });
    }
}
