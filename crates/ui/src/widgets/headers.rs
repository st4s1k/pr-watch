use super::{caret, cut_words, focus_if, tooltip, truncated};
use crate::controls;
use crate::summaryfold::SummaryFold;
use crate::theme;
use egui::{self, Color32, Pos2, Rect, Role, Sense, Stroke, Ui, WidgetInfo};

#[derive(Clone, Copy, Default)]
pub struct FoldNote<'a> {
    pub lead: &'a str,
    pub warm: bool,
    pub rest: &'a str,
    pub room: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadRects {
    pub row: Rect,
    pub room: Rect,
}

pub fn head_ground(ui: &Ui, head: Rect, fill: Color32) {
    let mut ground = head;
    if theme::tokens(ui.ctx()).shapes.head_line == theme::HeadLine::Bottom {
        ground.min.y += theme::KIT_STROKE;
    }
    ui.painter().rect_filled(ground, theme::NO_GAP, fill);
}

pub fn story_band(ui: &Ui, rect: Rect, hovered: bool) {
    let t = theme::tokens(ui.ctx());
    let p = ui.painter();
    head_ground(ui, rect, if hovered { t.band_hover } else { t.story_band });
    let stroke = Stroke::new(theme::KIT_STROKE, t.hair);
    if t.shapes.head_line == theme::HeadLine::Top {
        p.hline(rect.x_range(), rect.top(), stroke);
    }
    p.hline(rect.x_range(), rect.bottom(), stroke);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeadKind {
    Pane,
    Story,
    Setting,
}

pub fn fold_header(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
) -> Rect {
    header_row(ui, title, count, note, link, open, HeadKind::Pane).room
}

pub fn setting_fold(ui: &mut Ui, title: &str, open: &mut bool, body: impl FnOnce(&mut Ui)) {
    header_row(
        ui,
        title,
        "",
        FoldNote::default(),
        None,
        open,
        HeadKind::Setting,
    );
    if *open {
        SummaryFold::body(ui, body);
    }
}

pub fn setting_fold_with(
    ui: &mut Ui,
    title: &str,
    open: &mut bool,
    beside: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            beside(ui);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                header_row(
                    ui,
                    title,
                    "",
                    FoldNote::default(),
                    None,
                    open,
                    HeadKind::Setting,
                );
            });
        });
    });
    if *open {
        SummaryFold::body(ui, body);
    }
}

pub fn group_fold(ui: &mut Ui, title: &str, count: &str, note: &str, open: &mut bool) -> Rect {
    let t = theme::tokens(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), theme::GROUP_ROW),
        Sense::click(),
    );
    if response.clicked() {
        *open = !*open;
    }
    let now = *open;
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), now, title));
    if response.hovered() || theme::forced_hover(ui.ctx()) {
        ui.painter().rect_filled(rect, theme::NO_GAP, t.hover);
    }
    focus_if(ui, &response, rect, theme::corner());
    let caret_x = rect.left() + theme::PAD + theme::TREE_STEP;
    caret(
        ui,
        Pos2::new(caret_x + theme::CARET / 2.0, rect.center().y),
        now,
    );
    let x = caret_x + theme::TREE_STEP;
    let format = |font, colour| egui::TextFormat::simple(font, colour);
    let mut job = egui::text::LayoutJob::default();
    job.append(
        title,
        0.0,
        format(theme::semibold(theme::GROUP_TEXT), t.muted),
    );
    for words in [count, note].into_iter().filter(|words| !words.is_empty()) {
        job.append(
            words,
            theme::PAD,
            format(theme::regular(theme::GROUP_TEXT), t.faint),
        );
    }
    job.wrap.max_width = (rect.right() - theme::PAD - x).max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    if galley.elided {
        tooltip(response, title);
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y / 2.0),
        galley,
        t.muted,
    );
    if !now {
        ui.painter().hline(
            caret_x..=rect.right(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
    }
    rect
}

pub fn story_header(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
) -> HeadRects {
    header_row(ui, title, count, note, link, open, HeadKind::Story)
}

fn header_row(
    ui: &mut Ui,
    title: &str,
    count: &str,
    note: FoldNote,
    link: Option<(&str, &str)>,
    open: &mut bool,
    kind: HeadKind,
) -> HeadRects {
    let t = theme::tokens(ui.ctx());
    let high = if kind == HeadKind::Story {
        theme::STORY_HEAD
    } else {
        theme::HEAD_ROW
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), *open, title));
    if response.clicked() {
        *open = !*open;
    }
    let hovered = response.hovered() || theme::forced_hover(ui.ctx());
    if kind == HeadKind::Story {
        story_band(ui, rect, hovered);
    } else {
        head_ground(ui, rect, if hovered { t.band_hover } else { t.head });
        let y = if t.shapes.head_line == theme::HeadLine::Bottom {
            rect.bottom()
        } else {
            rect.top()
        };
        ui.painter()
            .hline(rect.x_range(), y, Stroke::new(theme::KIT_STROKE, t.edge));
    }
    focus_if(ui, &response, rect, theme::corner());
    caret(
        ui,
        Pos2::new(
            rect.left() + theme::PAD + theme::CARET / 2.0,
            rect.center().y,
        ),
        *open,
    );
    let x = rect.left() + theme::HEAD_TEXT;
    let kept = Rect::from_min_max(Pos2::new(rect.right() - note.room, rect.top()), rect.max);
    let mut right = kept.left() - theme::PAD;
    if let Some((words, url)) = link {
        right -= head_link(ui, rect, right, words, url) + theme::PAD;
    }
    let room = (right - x).max(theme::NO_GAP);
    let title_size = if kind == HeadKind::Setting {
        theme::BODY
    } else {
        t.head_size()
    };
    let words = HeadWords { title, count, note }.fit(ui, room, title_size);
    tooltip(response, &words.cut);
    let HeadGalleys { name, meta, .. } = words;
    let at = |galley: &std::sync::Arc<egui::Galley>, left: f32| {
        Pos2::new(left, rect.center().y - galley.size().y / 2.0)
    };
    let meta_x = x + name.size().x + theme::PAD;
    ui.painter().galley(at(&name, x), name, t.text);
    ui.painter().galley(at(&meta, meta_x), meta, t.muted);
    HeadRects {
        row: rect,
        room: kept,
    }
}

struct HeadGalleys {
    name: std::sync::Arc<egui::Galley>,
    meta: std::sync::Arc<egui::Galley>,
    cut: String,
}

#[derive(Clone, Copy)]
struct HeadWords<'a> {
    title: &'a str,
    count: &'a str,
    note: FoldNote<'a>,
}

impl HeadWords<'_> {
    fn fit(self, ui: &Ui, room: f32, title_size: f32) -> HeadGalleys {
        let t = theme::tokens(ui.ctx());
        let name_in = |width| {
            let font = theme::semibold(title_size);
            truncated(ui, self.title, font, t.text, width)
        };
        let beside = |width: f32| {
            if width > theme::NO_GAP {
                width + theme::PAD
            } else {
                theme::NO_GAP
            }
        };
        let whole_meta = self.meta(ui, f32::INFINITY);
        let left_of = |meta_w: f32| room - beside(meta_w);
        let beside_whole = left_of(whole_meta.size().x);
        let name = name_in(beside_whole);
        if !name.elided {
            return HeadGalleys {
                name,
                meta: whole_meta,
                cut: String::new(),
            };
        }
        let mut name = name_in(left_of(self.least_meta(ui).min(whole_meta.size().x)));
        if name.elided {
            name = name_in(beside_whole.max(room / 2.0));
        }
        let meta = self.meta(ui, (room - name.size().x - theme::PAD).max(theme::NO_GAP));
        let cut = cut_words([(&name, self.title), (&meta, &self.whole_meta())]);
        HeadGalleys { name, meta, cut }
    }

    fn least_meta(self, ui: &Ui) -> f32 {
        let note = FoldNote {
            rest: "\u{2026}",
            ..FoldNote::default()
        };
        Self { note, ..self }.meta(ui, f32::INFINITY).size().x
    }

    fn whole_meta(self) -> String {
        [self.count, self.note.lead, self.note.rest]
            .into_iter()
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn meta(self, ui: &Ui, width: f32) -> std::sync::Arc<egui::Galley> {
        let Self { count, note, .. } = self;
        let t = theme::tokens(ui.ctx());
        let format = |colour| egui::TextFormat::simple(theme::regular(theme::BODY), colour);
        let mut job = egui::text::LayoutJob::default();
        job.append(count, theme::NO_GAP, format(t.muted));
        let after_count = if count.is_empty() {
            theme::NO_GAP
        } else {
            theme::PAD
        };
        if !note.lead.is_empty() {
            let lead = if note.warm { t.amber } else { t.faint };
            job.append(&format!("{} ", note.lead), after_count, format(lead));
        }
        if !note.rest.is_empty() {
            let gap = if note.lead.is_empty() {
                after_count
            } else {
                theme::NO_GAP
            };
            job.append(note.rest, gap, format(t.faint));
        }
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.painter().layout_job(job)
    }
}

fn head_link(ui: &mut Ui, head: Rect, right: f32, words: &str, url: &str) -> f32 {
    let t = theme::tokens(ui.ctx());
    let size = ui
        .painter()
        .layout_no_wrap(words.to_owned(), theme::regular(theme::BODY), t.blue)
        .size();
    let at = Pos2::new(right - size.x, head.center().y - size.y / 2.0);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_size(at, size))
            .id_salt(("head-link", words, url)),
    );
    child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    controls::web_link(&mut child, words, url);
    size.x
}
