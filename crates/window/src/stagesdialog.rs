use crate::prw::Prw;
use crate::stages::{Kind, Piece, StagesAnswer, StagesView, Zoom};
use crate::stagesdiagram::Diagram;
use crate::stageslegend::Legend;
use crate::stageslist::{List, ListGo};
use crate::toolparts;
use eframe::egui::{
    containers::Sides, text::LayoutJob, CentralPanel, Context, Frame, Id, Panel, RichText,
    ScrollArea, Stroke, TextFormat, Ui,
};
use egui_extras::{Size, StripBuilder};
use prw_ui::controls;
use prw_ui::dialog::Dialog;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
enum Go {
    Close,
    Back,
    Pick(String),
    List(ListGo),
    Box(String),
}

pub struct StagesDialog;

impl StagesDialog {
    pub fn show(ctx: &Context, slot: &mut Option<StagesView>, prw: &dyn Prw) {
        let Some(view) = slot.as_mut() else {
            return;
        };
        view.poll();
        let size = ctx.content_rect().size() * theme::STAGES_SHARE;
        let modal = Dialog::sized(ctx, Id::unique("prw-stages"), size, |ui| {
            Self::content(ui, view)
        });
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

    fn content(ui: &mut Ui, view: &mut StagesView) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let mut go = Self::head(ui, view);
        let StagesView {
            answer,
            failed,
            shown,
            zoom,
            ..
        } = view;
        let Some(answer) = answer.as_ref() else {
            let words = failed.as_deref().unwrap_or("Reading Stages\u{2026}");
            let ink = if failed.is_some() { t.red } else { t.muted };
            ui.label(RichText::new(words).color(ink));
            return go;
        };
        go = go.or(Self::sub(ui, answer));
        Self::line(ui, t, &answer.line);
        for note in [&answer.kept, &answer.note]
            .into_iter()
            .filter(|note| !note.is_empty())
        {
            ui.label(RichText::new(note.as_str()).color(t.muted));
        }
        go.or(Self::columns(ui, answer, shown, zoom))
    }

    fn head(ui: &mut Ui, view: &StagesView) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let (mut back, mut close) = (false, false);
        Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                if let Some(name) = view.back_name() {
                    back = widgets::back_link(ui, &format!("Back to {name}")).clicked();
                }
                ui.label(
                    RichText::new("Stages")
                        .font(theme::semibold(theme::TITLE))
                        .color(t.text),
                );
            },
            |ui| close = controls::close_mark(ui, "Close Stages").clicked(),
        );
        match (close, back) {
            (true, _) => Some(Go::Close),
            (_, true) => Some(Go::Back),
            _ => None,
        }
    }

    fn sub(ui: &mut Ui, answer: &StagesAnswer) -> Option<Go> {
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(answer.sub.as_str()).color(t.muted));
            if answer.kind == Kind::Pr && answer.prs.len() > 1 {
                let shown = answer.prs.iter().find(|one| one.pr == answer.key);
                let face = shown.map_or("PR".to_string(), |one| Self::pr_name(&one.pr));
                let names: Vec<String> = answer
                    .prs
                    .iter()
                    .map(|one| Self::pr_name(&one.pr))
                    .collect();
                if let Some(picked) = toolparts::pick(ui, "Pick a PR", &face, &names) {
                    go = answer
                        .prs
                        .iter()
                        .find(|one| one.pr != answer.key && Self::pr_name(&one.pr) == picked)
                        .map(|one| Go::Pick(one.pr.clone()));
                }
            }
        });
        go
    }

    fn pr_name(key: &str) -> String {
        let number = key.split('#').nth(1).unwrap_or(key);
        format!("PR #{number}")
    }

    fn line(ui: &mut Ui, t: &Palette, pieces: &[Piece]) {
        let mut job = LayoutJob::default();
        for piece in pieces {
            let (font, ink) = match (piece.b, piece.tone.as_str()) {
                (true, "") => (theme::semibold(theme::BODY), t.text),
                (true, tone) => (theme::semibold(theme::BODY), List::tone(tone).colour(t)),
                (false, _) => (theme::regular(theme::BODY), t.muted),
            };
            job.append(&piece.t, 0.0, TextFormat::simple(font, ink));
        }
        job.wrap.max_width = ui.available_width();
        ui.separator();
        ui.add_space(theme::ROW_GAP);
        ui.label(job);
        ui.add_space(theme::ROW_GAP);
        ui.separator();
    }

    fn columns(
        ui: &mut Ui,
        answer: &StagesAnswer,
        shown: &HashSet<String>,
        zoom: &mut Zoom,
    ) -> Option<Go> {
        let mut go = None;
        let list = |ui: &mut Ui, area: ScrollArea| {
            area.id_salt("stages-list")
                .show(ui, |ui| List { answer, shown }.ui(ui).map(Go::List))
                .inner
        };
        let beside = ui.available_width() - theme::STAGES_LIST;
        if beside < 2.0 * theme::STAGES_LIST {
            let half = ui.available_height() / 2.0;
            let area = ScrollArea::vertical().max_height(half);
            go = list(ui, area.auto_shrink([false, true]));
            return go.or(Self::picture(ui, answer, zoom));
        }
        let t = theme::tokens(ui.ctx());
        let outer = ui.painter().clone();
        let mut list_rect = None;
        StripBuilder::new(ui)
            .size(Size::exact(theme::STAGES_LIST))
            .size(Size::remainder())
            .horizontal(|mut strip| {
                strip.cell(|ui| {
                    list_rect = Some(ui.max_rect());
                    go = list(ui, ScrollArea::vertical().auto_shrink([false, false]));
                });
                strip.cell(|ui| go = go.take().or(Self::picture(ui, answer, zoom)));
            });
        if let Some(rect) = list_rect {
            outer.vline(
                rect.right(),
                rect.y_range(),
                Stroke::new(theme::KIT_STROKE, t.hair),
            );
        }
        go
    }

    fn picture(ui: &mut Ui, answer: &StagesAnswer, zoom: &mut Zoom) -> Option<Go> {
        let mut go = None;
        let legend = Legend::of(ui, &answer.legend);
        Panel::bottom("stages-legend")
            .exact_size(legend.high())
            .frame(Frame::new())
            .show_separator_line(true)
            .show(ui, |ui| legend.ui(ui));
        CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            let mut diagram = Diagram {
                picture: &answer.picture,
                zoom,
            };
            go = diagram.ui(ui).map(Go::Box);
        });
        go
    }
}
