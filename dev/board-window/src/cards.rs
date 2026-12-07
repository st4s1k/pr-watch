use crate::parts::{facts, pill_within, record, Fact};
use crate::prioritypill::PriorityPill;
use crate::reader::items::Priority;
use crate::Board;
use eframe::egui::{
    self, collapsing_header::CollapsingState, vec2, Align, Color32, Frame, Id, Label, Layout,
    Margin, Rect, Response, RichText, Sense, Stroke, Ui, UiBuilder,
};
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::theme::{self, semibold, Tone, BODY};
use std::f32::consts::FRAC_PI_2;

pub const SIDE: i8 = 16;
pub const TOP: i8 = 8;
pub(crate) const TITLE_HIGH: f32 = 26.0;
const GAP: f32 = 4.0;
const PART_GAP: f32 = 5.0;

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
    pub priority_pill: Option<Priority>,
    pub facts: Vec<Fact>,
    pub icon: Option<Icon>,
    pub title_colour: Option<Color32>,
    pub column: Option<Column>,
    pub nested: bool,
    pub pinned: bool,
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
            priority_pill: None,
            facts: vec![],
            icon: None,
            title_colour: None,
            column: None,
            nested: false,
            pinned: false,
        }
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
        self.column = Some(c);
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
    pub fn pill(mut self, words: impl Into<String>, tone: Tone, busy: bool) -> Self {
        self.pill = Some((words.into(), tone, busy));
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
    let (high, size, font) = (TITLE_HIGH, 12.0, semibold(BODY));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    let row = ui.interact(
        rect,
        Id::unique(("header", head.key, head.pinned)),
        Sense::click(),
    );
    let mut flip = row.clicked();
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    inner.spacing_mut().item_spacing.x = GAP;
    let mark = chevron_at(&mut inner, openness, size, head.name.unwrap_or(head.title));
    flip |= mark.clicked();
    let colour = head.title_colour.unwrap_or(if level == Level::Part {
        t.muted
    } else {
        t.text
    });
    if let Some(icon) = head.icon {
        inner.add(icon.image(16.0).tint(colour));
    }
    let title = inner.add(
        Label::new(RichText::new(head.title).font(font).color(colour))
            .sense(Sense::click())
            .extend(),
    );
    flip |= title.clicked();
    if let Some(after) = head.after {
        after(&mut inner);
    }
    if let Some((words, tone, busy)) = &head.pill {
        let room = inner.available_width() * 0.6;
        let res = pill_within(&mut inner, words, *tone, *busy, room, Sense::hover());
        if !head.pill_tip.is_empty() {
            res.on_hover_text(&head.pill_tip);
        }
    }
    if let Some(priority) = head.priority_pill {
        PriorityPill(priority).show(&mut inner);
    }
    let after = inner.cursor().min.x;
    inner.with_layout(Layout::right_to_left(Align::Center), |ui| {
        actions(ui, b);
        ui.add_space(6.0);
        let room = (ui.cursor().max.x - after - 6.0).max(0.0);
        let facts_rect = Rect::from_min_max(
            egui::pos2(after + 6.0, rect.top()),
            egui::pos2(after + 6.0 + room, rect.bottom()),
        );
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(facts_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.set_clip_rect(facts_rect.intersect(ui.clip_rect()));
        facts(&mut row, &head.facts);
    });
    if flip {
        b.fold(head.key);
    }
    (open, openness, rect, mark.rect)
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
            if let Some(column) = head.column {
                let wide = match column {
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
            } else {
                body(ui, b);
                let r = ui.min_rect();
                content = Rect::from_min_max(egui::pos2(r.left(), before), r.max);
            }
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

pub fn part(
    ui: &mut Ui,
    b: &mut Board,
    first: bool,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    if !first {
        split(ui);
    }
    let top_y = ui.cursor().top();
    crate::pin::note_part(ui.ctx(), head);
    let (top, content) = fold(ui, b, Level::Part, head, actions, body);
    let frame = Rect::from_min_max(
        egui::pos2(top.left(), top_y),
        egui::pos2(top.right(), ui.min_rect().bottom().max(top.bottom())),
    );
    record(ui, head.key, frame, content);
}
