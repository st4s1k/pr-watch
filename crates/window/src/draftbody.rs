use eframe::egui::text::LayoutJob;
use eframe::egui::{Color32, FontId, Pos2, Rect, Role, Sense, TextFormat, Ui, Vec2, WidgetInfo};
pub use prw_answers::newticket::{BodyDiff, DiffPiece as Piece, DiffRow, DraftBody};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets::{self, FoldNote};
use std::collections::HashSet;

const NO_BODY: &str = "(no body yet)";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Same,
    Removed,
    Added,
}

impl Side {
    fn look(self, t: &Palette) -> (Color32, Color32, Color32, &'static str) {
        match self {
            Side::Same => (Color32::TRANSPARENT, Color32::TRANSPARENT, t.faint, ""),
            Side::Removed => (t.red_wash, t.red_edge, t.red, "Removed: "),
            Side::Added => (t.green_wash, t.green_edge, t.green, "Added: "),
        }
    }
}

pub struct DraftBodyView;

impl DraftBodyView {
    pub fn show(body: &DraftBody, ui: &mut Ui, open: &mut HashSet<u64>) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            match &body.diff {
                Some(diff) => Self::show_diff(diff, ui, open),
                None => Self::whole(&body.body, ui),
            }
        });
    }

    fn whole(body: &str, ui: &mut Ui) {
        if body.trim().is_empty() {
            Line::whole(NO_BODY).show(ui);
            return;
        }
        for line in body.lines() {
            Line::whole(line).show(ui);
        }
    }

    pub fn show_diff(diff: &BodyDiff, ui: &mut Ui, open: &mut HashSet<u64>) {
        crate::profile_fn!();
        Self::head_line(&diff.head, ui);
        for row in &diff.rows {
            match row {
                DiffRow::Context { text } => Line::whole(text).show(ui),
                DiffRow::Removed { parts } => Line::pieces(Side::Removed, parts).show(ui),
                DiffRow::Added { parts } => Line::pieces(Side::Added, parts).show(ui),
                DiffRow::Fold { n, text, lines } => {
                    let key = eframe::egui::util::hash((n, lines.first()));
                    let was = open.contains(&key);
                    let mut shown = was;
                    widgets::fold_header(ui, text, "", FoldNote::default(), None, &mut shown);
                    if shown != was {
                        if shown {
                            open.insert(key);
                        } else {
                            open.remove(&key);
                        }
                    }
                    if shown {
                        for line in lines {
                            Line::whole(line).show(ui);
                        }
                    }
                }
            }
        }
    }

    fn head_line(head: &str, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (name, counts) = head.split_once(" · ").unwrap_or((head, ""));
        let mut job = LayoutJob::default();
        let format = |font: FontId, colour| TextFormat::simple(font, colour);
        job.append(name, 0.0, format(theme::semibold(theme::BODY), t.text));
        if !counts.is_empty() {
            job.append(
                &head[name.len()..],
                0.0,
                format(theme::regular(theme::BODY), t.muted),
            );
        }
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), theme::HEAD_ROW),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, head));
        ui.painter().rect_filled(rect, 0.0, t.head);
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(
            Pos2::new(
                rect.left() + theme::PAD,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            t.text,
        );
    }
}

enum Words<'a> {
    Whole(&'a str),
    Pieces(&'a [Piece]),
}

pub struct Line<'a> {
    side: Side,
    words: Words<'a>,
}

impl<'a> Line<'a> {
    fn whole(text: &'a str) -> Line<'a> {
        Line {
            side: Side::Same,
            words: Words::Whole(text),
        }
    }

    fn pieces(side: Side, parts: &'a [Piece]) -> Line<'a> {
        Line {
            side,
            words: Words::Pieces(parts),
        }
    }

    pub fn job(parts: &[Piece], room: f32, ink: Color32, mark: Color32) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = room;
        for piece in parts {
            let mut format = TextFormat::simple(theme::regular(theme::BODY), ink);
            if piece.marked {
                format.background = mark;
            }
            job.append(&piece.text, 0.0, format);
        }
        if parts.is_empty() {
            job.append(
                "",
                0.0,
                TextFormat::simple(theme::regular(theme::BODY), ink),
            );
        }
        job
    }

    fn show(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (fill, mark, sign, said) = self.side.look(t);
        let ink = if self.side == Side::Same {
            t.muted
        } else {
            t.text
        };
        let gutter = theme::PAD + theme::ICON_BOX + theme::SMALL_GAP;
        let width = ui.available_width();
        let room = (width - gutter - theme::PAD).max(0.0);
        let job = match self.words {
            Words::Whole(text) => {
                let mut job = LayoutJob::default();
                job.wrap.max_width = room;
                job.append(
                    text,
                    0.0,
                    TextFormat::simple(theme::regular(theme::BODY), ink),
                );
                job
            }
            Words::Pieces(parts) => Self::job(parts, room, ink, mark),
        };
        let galley = ui.painter().layout_job(job);
        let height = (galley.size().y + 2.0 * theme::TIGHT_GAP).max(theme::ROW);
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Label, true, format_args!("{said}{}", galley.text()))
        });
        ui.painter().rect_filled(rect, 0.0, fill);
        let top = rect.top() + theme::TIGHT_GAP;
        let box_at = Rect::from_min_size(
            Pos2::new(rect.left() + theme::PAD, top),
            Vec2::splat(theme::ICON_BOX),
        );
        match self.side {
            Side::Removed => Icon::Minus.paint(ui, box_at, sign),
            Side::Added => Icon::Plus.paint(ui, box_at, sign),
            Side::Same => {}
        }
        ui.painter()
            .galley(Pos2::new(rect.left() + gutter, top), galley, ink);
    }
}
