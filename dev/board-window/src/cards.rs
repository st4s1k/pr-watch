use crate::parts::{facts, pill, pill_within, record, Fact};
use crate::prioritypill::PriorityPill;
use crate::reader::items::Priority;
use crate::Board;
use eframe::egui::{
    self, collapsing_header::CollapsingState, vec2, Align, Color32, Context, CornerRadius, Frame,
    Id, Label, Layout, Margin, Rect, Response, RichText, Sense, Stroke, Ui, UiBuilder,
};
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::parts::{pill_width_busy, text_width};
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, regular, semibold, Palette, Tone, BODY};
use std::f32::consts::FRAC_PI_2;

pub const SIDE: i8 = 16;
pub const TOP: i8 = 8;
pub(crate) const TITLE_HIGH: f32 = 26.0;
const GAP: f32 = 4.0;
const PART_GAP: f32 = 5.0;
const BOX_GAP: f32 = 6.0;
const BOX_SIDE: i8 = 6;
const TITLE_MIN_CAP: f32 = 140.0;
const PILL_MIN_CAP: f32 = 120.0;
const CHEVRON_SIZE: f32 = 12.0;
const CHEVRON_PAD: f32 = 4.0;
const TITLE_LEFT: f32 = CHEVRON_SIZE + CHEVRON_PAD + GAP;
const PILL_CAP_SHARE: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxStyle {
    pub edge: Color32,
    pub band: Color32,
}

impl BoxStyle {
    pub fn of(t: &Palette) -> Self {
        Self {
            edge: t.raised_edge,
            band: t.head,
        }
    }
}

pub fn fact_width(ctx: &Context, f: &Fact, spacing: f32) -> f32 {
    let value = text_width(ctx, &f.value, semibold(BODY));
    if f.what.is_empty() {
        value
    } else {
        value + spacing + text_width(ctx, &f.what, regular(BODY))
    }
}

pub fn fit_facts(widths: &[f32], zero: &[bool], gap: f32, room: f32) -> Vec<usize> {
    let total = |kept: &[usize]| -> f32 {
        kept.iter().enumerate().fold(0.0, |acc, (n, &i)| {
            acc + widths[i] + if n > 0 { gap } else { 0.0 }
        })
    };
    let mut kept: Vec<usize> = (0..widths.len()).collect();
    if total(&kept) <= room {
        return kept;
    }
    kept.retain(|&i| !zero.get(i).copied().unwrap_or(false));
    while !kept.is_empty() && total(&kept) > room {
        kept.pop();
    }
    kept
}

pub fn fit_title(
    pills: &[f32],
    widths: &[f32],
    zero: &[bool],
    gap: f32,
    room: f32,
) -> (usize, Vec<usize>) {
    let mut fitted = (0, vec![]);
    for (n, pill) in pills.iter().enumerate() {
        let kept = fit_facts(widths, zero, gap, room - pill);
        let whole = (0..widths.len())
            .filter(|&i| !zero.get(i).copied().unwrap_or(false))
            .all(|i| kept.contains(&i));
        fitted = (n, kept);
        if whole {
            break;
        }
    }
    fitted
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Section,
    Part,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Full,
    Half,
}

pub struct Head<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub name: Option<&'a str>,
    pub after: Option<&'a dyn Fn(&mut Ui)>,
    pub pill: Option<(String, Tone, bool)>,
    pub pill_tip: String,
    pub pill_short: Option<String>,
    pub priority_pill: Option<Priority>,
    pub facts: Vec<Fact>,
    pub icon: Option<Icon>,
    pub title_colour: Option<Color32>,
    pub column: Column,
    pub nested: bool,
    pub pinned: bool,
    pub boxed: bool,
    pub right_width: f32,
}

impl<'a> Head<'a> {
    pub fn new(key: &'a str, title: &'a str) -> Self {
        Head {
            key,
            title,
            name: None,
            after: None,
            pill: None,
            pill_tip: String::new(),
            pill_short: None,
            priority_pill: None,
            facts: vec![],
            icon: None,
            title_colour: None,
            column: Column::Full,
            nested: false,
            pinned: false,
            boxed: false,
            right_width: 0.0,
        }
    }

    #[must_use]
    pub fn actions_width(mut self, width: f32) -> Self {
        self.right_width = width.max(0.0);
        self
    }

    #[must_use]
    pub fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    #[must_use]
    pub fn after(mut self, f: &'a dyn Fn(&mut Ui)) -> Self {
        self.after = Some(f);
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: Option<Icon>) -> Self {
        self.icon = icon;
        self
    }

    #[must_use]
    pub fn title_colour(mut self, colour: Color32) -> Self {
        self.title_colour = Some(colour);
        self
    }

    #[must_use]
    pub fn column(mut self, c: Column) -> Self {
        self.column = c;
        self
    }

    #[must_use]
    pub fn nested(mut self) -> Self {
        self.nested = true;
        self
    }

    #[must_use]
    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }

    #[must_use]
    pub fn boxed(mut self) -> Self {
        self.boxed = true;
        self
    }

    #[must_use]
    pub fn pill(mut self, words: impl Into<String>, tone: Tone, busy: bool) -> Self {
        self.pill = Some((words.into(), tone, busy));
        self
    }

    #[must_use]
    pub fn pill_short(mut self, words: Option<String>) -> Self {
        self.pill_short = words;
        self
    }

    #[must_use]
    pub fn pill_tip(mut self, tip: impl Into<String>) -> Self {
        self.pill_tip = tip.into();
        self
    }

    #[must_use]
    pub fn priority_pill(mut self, priority: Option<Priority>) -> Self {
        self.priority_pill = priority;
        self
    }

    #[must_use]
    pub fn facts(mut self, all: Vec<Fact>) -> Self {
        self.facts = all;
        self
    }
}

fn chevron_at(ui: &mut Ui, openness: f32, size: f32, title: &str) -> Response {
    let t = theme::tokens(ui.ctx());
    let (rect, res) = ui.allocate_exact_size(vec2(size + 4.0, size + 4.0), Sense::click());
    res.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::DisclosureTriangle,
            true,
            format!("fold {title}"),
        )
    });
    let colour = if res.hovered() { t.text } else { t.faint };
    Icon::Right
        .image(size)
        .tint(colour)
        .rotate(openness * FRAC_PI_2, vec2(0.5, 0.5))
        .paint_at(ui, Rect::from_center_size(rect.center(), vec2(size, size)));
    res
}

pub(crate) fn chevron(ui: &mut Ui, openness: f32, size: f32, title: &str) -> bool {
    chevron_at(ui, openness, size, title).clicked()
}

struct TitleLeft<'a> {
    head: &'a Head<'a>,
    priority: Option<Priority>,
    start: f32,
    cap: f32,
}

impl<'a> TitleLeft<'a> {
    fn options(&self) -> Vec<Option<&'a str>> {
        match (&self.head.pill, self.head.boxed) {
            (Some((full, ..)), false) => std::iter::once(Some(full.as_str()))
                .chain(self.head.pill_short.as_deref().map(Some))
                .collect(),
            _ => vec![None],
        }
    }

    fn full(&self) -> &str {
        self.head.pill.as_ref().map_or("", |(full, ..)| full)
    }

    fn show(&self, ui: &mut Ui, words: Option<&str>) -> Option<Response> {
        let shown = self
            .head
            .pill
            .as_ref()
            .zip(words)
            .map(|((_, tone, busy), w)| pill_within(ui, w, *tone, *busy, self.cap, Sense::hover()));
        if let Some(priority) = self.priority {
            PriorityPill(priority).show(ui);
        }
        shown
    }

    fn used(&self, ui: &mut Ui, row: Rect, end: f32, words: Option<&str>) -> f32 {
        let mut probe = ui.new_child(
            UiBuilder::new()
                .id_salt("title_probe")
                .max_rect(Rect::from_min_max(
                    egui::pos2(self.start, row.top()),
                    egui::pos2(end, row.bottom()),
                ))
                .layout(Layout::left_to_right(Align::Center))
                .invisible(),
        );
        self.show(&mut probe, words);
        probe.cursor().min.x - self.start
    }
}

pub(crate) fn header(
    ui: &mut Ui,
    b: &mut Board,
    level: Level,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
) -> (bool, f32, Rect, Rect) {
    let t = theme::tokens(ui.ctx());
    let open = !b.folded.contains(head.key);
    let state_id = Id::unique(("fold", head.key));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), state_id, open);
    state.set_open(open);
    let openness = state.openness(ui.ctx());
    state.store(ui.ctx());
    let font = semibold(BODY);
    let mut left_min = TITLE_LEFT;
    if head.icon.is_some() {
        left_min += theme::ICON_BOX + GAP;
    }
    left_min += text_width(ui.ctx(), head.title, font.clone()).min(TITLE_MIN_CAP);
    if let Some((words, _, busy)) = &head.pill {
        let shortest = head.pill_short.as_deref().unwrap_or(words);
        left_min += pill_width_busy(ui.ctx(), shortest, *busy).min(PILL_MIN_CAP) + GAP;
    }
    let top_left = ui.cursor().min;
    let avail = ui.available_width();
    let ((flip, mark_rect, line1_rect), right_rect) = SplitRow::wrap(head.right_width, left_min)
        .min_height(TITLE_HIGH)
        .gap(theme::SMALL_GAP)
        .show(
            ui,
            |ui| {
                let (line1_rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), TITLE_HIGH), Sense::hover());
                let row = ui.interact(
                    line1_rect,
                    Id::unique(("header", head.key, head.pinned)),
                    Sense::click(),
                );
                let mut flip = row.clicked();
                let mut inner = ui.new_child(
                    UiBuilder::new()
                        .max_rect(line1_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                inner.set_clip_rect(line1_rect.intersect(ui.clip_rect()));
                inner.spacing_mut().item_spacing.x = GAP;
                let mark = chevron_at(
                    &mut inner,
                    openness,
                    CHEVRON_SIZE,
                    head.name.unwrap_or(head.title),
                );
                flip |= mark.clicked();
                let colour = head.title_colour.unwrap_or(if level == Level::Part {
                    t.muted
                } else {
                    t.text
                });
                if let Some(icon) = head.icon {
                    inner.add(icon.image(theme::ICON_BOX).tint(colour));
                }
                let title = inner.add(
                    Label::new(RichText::new(head.title).font(font).color(colour))
                        .sense(Sense::click())
                        .truncate(),
                );
                flip |= title.clicked();
                if let Some(after) = head.after {
                    after(&mut inner);
                }
                let start = inner.cursor().min.x;
                let end = line1_rect.right();
                if end > start {
                    let mut left = TitleLeft {
                        head,
                        priority: head.priority_pill,
                        start,
                        cap: (avail * PILL_CAP_SHARE).min((end - start).max(0.0)),
                    };
                    let spacing = inner.spacing().item_spacing.x;
                    let widths: Vec<f32> = head
                        .facts
                        .iter()
                        .map(|f| fact_width(inner.ctx(), f, spacing))
                        .collect();
                    let zero: Vec<bool> = head.facts.iter().map(|f| f.value == "0").collect();
                    let room = (end - left.start - theme::SMALL_GAP).max(0.0);
                    let words = left.options();
                    let shortest = words.last().copied().flatten();
                    if left.used(&mut inner, line1_rect, end, shortest) > room {
                        left.priority = None;
                    }
                    let used: Vec<f32> = words
                        .iter()
                        .map(|w| left.used(&mut inner, line1_rect, end, *w))
                        .collect();
                    let (chosen, fits) = fit_title(&used, &widths, &zero, GAP + spacing, room);
                    let mut drawn = inner.new_child(
                        UiBuilder::new()
                            .max_rect(Rect::from_min_max(
                                egui::pos2(left.start, line1_rect.top()),
                                egui::pos2(end, line1_rect.bottom()),
                            ))
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    if let Some(res) = left.show(&mut drawn, words[chosen]) {
                        if chosen > 0 {
                            res.on_hover_text(left.full());
                        } else if !head.pill_tip.is_empty() {
                            res.on_hover_text(&head.pill_tip);
                        }
                    }
                    let after = drawn.cursor().min.x;
                    let room = (end - after - theme::SMALL_GAP).max(0.0);
                    let facts_rect = Rect::from_min_max(
                        egui::pos2(after + theme::SMALL_GAP, line1_rect.top()),
                        egui::pos2(after + theme::SMALL_GAP + room, line1_rect.bottom()),
                    );
                    let mut row = inner.new_child(
                        UiBuilder::new()
                            .max_rect(facts_rect)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    row.set_clip_rect(facts_rect.intersect(inner.clip_rect()));
                    if head.boxed {
                        if let Some((words, tone, busy)) = &head.pill {
                            if pill_width_busy(row.ctx(), words, *busy) <= room {
                                let res = pill(&mut row, words, *tone, *busy);
                                if !head.pill_tip.is_empty() {
                                    res.on_hover_text(&head.pill_tip);
                                }
                            }
                        }
                    }
                    let kept: Vec<Fact> = fits.into_iter().map(|i| head.facts[i].clone()).collect();
                    facts(&mut row, &kept);
                }
                (flip, mark.rect, line1_rect)
            },
            |ui| {
                if head.right_width > 0.0 {
                    let starts_a_line = ui.max_rect().left() <= top_left.x;
                    if starts_a_line && TITLE_LEFT + head.right_width <= avail {
                        ui.add_space(TITLE_LEFT);
                    }
                    actions(ui, b);
                }
                ui.min_rect()
            },
        );
    if flip {
        b.fold(head.key);
    }
    let bottom = if right_rect.is_positive() {
        line1_rect.bottom().max(right_rect.bottom())
    } else {
        line1_rect.bottom()
    };
    let rect = Rect::from_min_max(
        top_left,
        egui::pos2(top_left.x + avail, bottom.max(top_left.y + TITLE_HIGH)),
    );
    (open, openness, rect, mark_rect)
}

fn fold(
    ui: &mut Ui,
    b: &mut Board,
    level: Level,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) -> (Rect, Rect) {
    let (_, openness, title, chevron) = header(ui, b, level, head, actions);
    let mut content = title;
    if openness > 0.0 {
        let mut state =
            CollapsingState::load_with_default_open(ui.ctx(), Id::unique(("fold", head.key)), true);
        state.show_body_unindented(ui, |ui| {
            let before = ui.cursor().top();
            let wide = match head.column {
                Column::Full => chevron.width(),
                Column::Half => chevron.width() / 2.0,
            };
            let inside = Frame::new()
                .inner_margin(Margin {
                    left: (wide + GAP).to_i8().unwrap_or(i8::MAX),
                    ..Margin::ZERO
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    body(ui, b);
                    let r = ui.min_rect();
                    content = Rect::from_min_max(egui::pos2(r.left(), before), r.max);
                })
                .response
                .rect;
            let t = theme::tokens(ui.ctx());
            ui.painter().vline(
                chevron.center().x,
                chevron.bottom()..=inside.bottom(),
                Stroke::new(1.0, t.hair),
            );
        });
    }
    (title, content)
}

pub fn line(ui: &mut Ui) {
    ui.add(
        egui::Separator::default()
            .spacing(1.0)
            .grow(f32::from(SIDE)),
    );
}

fn cell_line(ui: &mut Ui) {
    ui.add(egui::Separator::default().spacing(1.0));
}

pub fn split(ui: &mut Ui) {
    ui.add(egui::Separator::default().spacing(PART_GAP));
}

pub fn section(
    ui: &mut Ui,
    b: &mut Board,
    first: bool,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    if !first {
        if head.nested {
            cell_line(ui);
        } else {
            line(ui);
        }
    }
    let card = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        fold(ui, b, Level::Section, head, actions, |ui, b| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.set_width(ui.available_width());
            body(ui, b);
        })
    });
    record(ui, head.key, card.response.rect, card.inner.1);
}

fn boxed_fold(
    ui: &mut Ui,
    b: &mut Board,
    level: Level,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) -> (Rect, Rect) {
    let t = theme::tokens(ui.ctx());
    let style = BoxStyle::of(t);
    let open_now = !b.folded.contains(head.key);
    let was_open =
        CollapsingState::load_with_default_open(ui.ctx(), Id::unique(("fold", head.key)), open_now)
            .openness(ui.ctx())
            > 0.0;
    let band_corner = if was_open {
        CornerRadius {
            nw: theme::RADIUS,
            ne: theme::RADIUS,
            sw: 0,
            se: 0,
        }
    } else {
        theme::corner()
    };
    let mut content = Rect::NOTHING;
    let outer = Frame::new()
        .corner_radius(theme::corner())
        .stroke(Stroke::new(1.0, style.edge))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            let band = Frame::new()
                .fill(style.band)
                .corner_radius(band_corner)
                .inner_margin(Margin::symmetric(BOX_SIDE, theme::NO_MARGIN))
                .show(ui, |ui| header(ui, b, level, head, actions));
            let (_, openness, title, chevron) = band.inner;
            content = title;
            if openness > 0.0 {
                let band_rect = band.response.rect;
                ui.painter().hline(
                    band_rect.x_range(),
                    band_rect.bottom(),
                    Stroke::new(1.0, t.hair),
                );
                let mut state = CollapsingState::load_with_default_open(
                    ui.ctx(),
                    Id::unique(("fold", head.key)),
                    true,
                );
                state.show_body_unindented(ui, |ui| {
                    let before = ui.cursor().top();
                    let indent = (f32::from(BOX_SIDE) + chevron.width() + GAP)
                        .to_i8()
                        .unwrap_or(i8::MAX);
                    Frame::new()
                        .inner_margin(Margin {
                            left: indent,
                            right: 8,
                            top: 6,
                            bottom: 6,
                        })
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = theme::GAP.y;
                            ui.set_width(ui.available_width());
                            body(ui, b);
                            let r = ui.min_rect();
                            content = Rect::from_min_max(egui::pos2(r.left(), before), r.max);
                        });
                });
            }
        });
    (outer.response.rect, content)
}

pub fn part(
    ui: &mut Ui,
    b: &mut Board,
    first: bool,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    if !first {
        if head.boxed {
            ui.add_space(BOX_GAP);
        } else {
            split(ui);
        }
    }
    let top_y = ui.cursor().top();
    crate::pin::note_part(ui.ctx(), head);
    if head.boxed {
        let (frame, content) = boxed_fold(ui, b, Level::Part, head, actions, body);
        record(ui, head.key, frame, content);
        return;
    }
    let (top, content) = fold(ui, b, Level::Part, head, actions, body);
    let frame = Rect::from_min_max(
        egui::pos2(top.left(), top_y),
        egui::pos2(top.right(), ui.min_rect().bottom().max(top.bottom())),
    );
    record(ui, head.key, frame, content);
}
