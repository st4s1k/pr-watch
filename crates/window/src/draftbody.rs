// The description of a New ticket draft, as `GET /api/newticket/draft` gives it: a new ticket's body whole, an edit's body
// as a diff against the description now in Jira. `prw` works the diff out (`prw_newticket::bodydiff`): the count line, each
// line with its changed words, one line of context and a fold for each longer run of unchanged lines. The window draws
// them, and keeps which folds are open.
use eframe::egui::text::LayoutJob;
use eframe::egui::{Color32, FontId, Pos2, Rect, Role, Sense, TextFormat, Ui, Vec2, WidgetInfo};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets::{self, FoldNote};
use serde::Deserialize;
use std::collections::HashSet;

/// What shows when a draft has no body yet.
const NO_BODY: &str = "(no body yet)";

/// The body of a draft: its text, and for an edit the diff against the ticket as it is in Jira.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct DraftBody {
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub diff: Option<BodyDiff>,
}

/// An edit's description as a diff: the count line, whether nothing changed, and the rows under it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct BodyDiff {
    pub head: String,
    #[serde(default)]
    pub same: bool,
    #[serde(default)]
    pub rows: Vec<DiffRow>,
}

/// One row of the diff.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DiffRow {
    /// A line that did not change, next to a change.
    Context {
        text: String,
    },
    /// A run of `n` unchanged lines, which a click shows.
    Fold {
        n: usize,
        text: String,
        #[serde(default)]
        lines: Vec<String>,
    },
    Removed {
        parts: Vec<Piece>,
    },
    Added {
        parts: Vec<Piece>,
    },
}

/// A stretch of a changed line: marked when its words are the ones that changed.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Piece {
    pub text: String,
    #[serde(default)]
    pub marked: bool,
}

/// How a line stands in the diff.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Same,
    Removed,
    Added,
}

impl Side {
    /// The line's fill, the fill of its changed words, the colour of its sign, and what a screen reader says first.
    fn look(self, t: &Palette) -> (Color32, Color32, Color32, &'static str) {
        match self {
            Side::Same => (Color32::TRANSPARENT, Color32::TRANSPARENT, t.faint, ""),
            Side::Removed => (t.red_wash, t.red_edge, t.red, "Removed: "),
            Side::Added => (t.green_wash, t.green_edge, t.green, "Added: "),
        }
    }
}

impl DraftBody {
    pub fn parse(json: &str) -> Result<DraftBody, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Draws the body across the free width: the diff when there is one, else the text whole. `open` holds the folds that
    /// were opened, which the caller keeps from one frame to the next.
    pub fn show(&self, ui: &mut Ui, open: &mut HashSet<u64>) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            match &self.diff {
                Some(diff) => diff.show(ui, open),
                None => self.whole(ui),
            }
        });
    }

    /// A new ticket's body, line by line.
    fn whole(&self, ui: &mut Ui) {
        if self.body.trim().is_empty() {
            Line::whole(NO_BODY).show(ui);
            return;
        }
        for line in self.body.lines() {
            Line::whole(line).show(ui);
        }
    }
}

impl BodyDiff {
    /// The count line, then the rows. A fold is keyed by its count and its first line, so a fresh read of the same draft
    /// keeps it open.
    pub fn show(&self, ui: &mut Ui, open: &mut HashSet<u64>) {
        crate::profile_fn!();
        self.head_line(ui);
        for row in &self.rows {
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

    /// "Description · 4 added, 1 changed · 9 lines unchanged": the name in bold, the counts after it.
    fn head_line(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let (name, counts) = self.head.split_once(" · ").unwrap_or((&self.head, ""));
        let mut job = LayoutJob::default();
        let format = |font: FontId, colour| TextFormat::simple(font, colour);
        job.append(name, 0.0, format(theme::semibold(theme::BODY), t.text));
        if !counts.is_empty() {
            job.append(
                &self.head[name.len()..],
                0.0,
                format(theme::regular(theme::BODY), t.muted),
            );
        }
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), theme::HEAD_ROW),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &self.head));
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

/// The words of a line: one unmarked text, or pieces some of which are marked.
enum Words<'a> {
    Whole(&'a str),
    Pieces(&'a [Piece]),
}

/// One line of the diff: a sign, and its words with the changed ones marked.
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

    /// The line as one run of text: each piece in its own section, the marked ones on the marking fill.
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
