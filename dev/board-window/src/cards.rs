// A card's header and its fold, one look each: a section's header (its title, a state pill, its facts, its actions
// at the right, a click anywhere on it folds it) over its card; a lane's header, larger; a part's header inside a
// card; the Queues title. Folds animate with egui's own CollapsingState; the board keeps which are open.
use crate::icons::Icon;
use crate::parts::{card_frame, facts, pill, record, Fact};
use crate::theme::{semibold, Tone, BODY, LANE, TEXT, TEXT2, TEXT3, TITLE};
use crate::Board;
use eframe::egui::{
    self, collapsing_header::CollapsingState, vec2, Align, Id, Label, Layout, Rect, RichText,
    Sense, Ui, UiBuilder,
};
use std::f32::consts::FRAC_PI_2;

/// How big a header is: a section's over its card, a lane's over its card, a part's inside a card
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Section,
    Lane,
    Part,
}

/// What a header says: the key that names it (in the board's folds and the record), its title, a pill, its facts
pub struct Head<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub pill: Option<(String, Tone, bool)>,
    pub facts: Vec<Fact>,
}

impl<'a> Head<'a> {
    pub fn new(key: &'a str, title: &'a str) -> Self {
        Head {
            key,
            title,
            pill: None,
            facts: vec![],
        }
    }

    pub fn pill(mut self, words: impl Into<String>, tone: Tone, busy: bool) -> Self {
        self.pill = Some((words.into(), tone, busy));
        self
    }

    pub fn facts(mut self, all: Vec<Fact>) -> Self {
        self.facts = all;
        self
    }
}

/// The fold mark: a chevron that turns from right to down as the part opens
fn chevron(ui: &mut Ui, openness: f32, size: f32, title: &str) -> bool {
    let (rect, res) = ui.allocate_exact_size(vec2(size + 4.0, size + 4.0), Sense::click());
    res.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::DisclosureTriangle,
            true,
            format!("fold {title}"),
        )
    });
    let colour = if res.hovered() { TEXT } else { TEXT3 };
    egui::Image::new(Icon::Right.source())
        .tint(colour)
        .rotate(openness * FRAC_PI_2, vec2(0.5, 0.5))
        .paint_at(ui, Rect::from_center_size(rect.center(), vec2(size, size)));
    res.clicked()
}

/// A header row, its click anywhere but on its actions folding it; true when it is open
fn header(
    ui: &mut Ui,
    b: &mut Board,
    level: Level,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
) -> (bool, f32, Rect) {
    let open = !b.folded.contains(head.key);
    let state_id = Id::unique(("fold", head.key));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), state_id, open);
    state.set_open(open);
    let openness = state.openness(ui.ctx());
    state.store(ui.ctx());
    let (high, size, font) = match level {
        Level::Lane => (34.0, 13.0, semibold(LANE)),
        Level::Section => (28.0, 12.0, semibold(TITLE)),
        Level::Part => (24.0, 11.0, semibold(BODY)),
    };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    // registered before what is drawn on it, so its actions keep their own clicks
    let row = ui.interact(rect, Id::unique(("header", head.key)), Sense::click());
    let mut flip = row.clicked();
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    inner.spacing_mut().item_spacing.x = 6.0;
    flip |= chevron(&mut inner, openness, size, head.title);
    let colour = if level == Level::Part { TEXT2 } else { TEXT };
    let title = inner.add(
        Label::new(RichText::new(head.title).font(font).color(colour))
            .sense(Sense::click())
            .extend(),
    );
    flip |= title.clicked();
    if let Some((words, tone, busy)) = &head.pill {
        inner.add_space(2.0);
        pill(&mut inner, words, *tone, *busy);
    }
    let after = inner.cursor().min.x;
    inner.with_layout(Layout::right_to_left(Align::Center), |ui| {
        actions(ui, b);
        ui.add_space(8.0);
        let room = (ui.cursor().max.x - after - 8.0).max(0.0);
        let facts_rect = Rect::from_min_max(
            egui::pos2(after + 8.0, rect.top()),
            egui::pos2(after + 8.0 + room, rect.bottom()),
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
    (open, openness, rect)
}

/// A section: its header over its card; folded, the header alone
pub fn section(
    ui: &mut Ui,
    b: &mut Board,
    head: Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    framed(ui, b, Level::Section, head, actions, body);
}

/// A lane: as a section, with a larger header
pub fn lane(
    ui: &mut Ui,
    b: &mut Board,
    head: Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    framed(ui, b, Level::Lane, head, actions, body);
}

fn framed(
    ui: &mut Ui,
    b: &mut Board,
    level: Level,
    head: Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    let (_, openness, top) = header(ui, b, level, &head, actions);
    let mut frame = top;
    let mut content = Rect::NOTHING;
    if openness > 0.0 {
        let mut state =
            CollapsingState::load_with_default_open(ui.ctx(), Id::unique(("fold", head.key)), true);
        state.show_body_unindented(ui, |ui| {
            let shown = card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                body(ui, b);
                ui.min_rect()
            });
            frame = frame.union(shown.response.rect);
            content = shown.inner;
        });
    }
    record(
        ui,
        head.key,
        frame,
        if content == Rect::NOTHING {
            top
        } else {
            content
        },
    );
}

/// A part inside a card (In flight, Queue, Done, Parked, Settings): a hairline over it unless it comes first, its
/// smaller header, its body under it
pub fn part(
    ui: &mut Ui,
    b: &mut Board,
    first: bool,
    head: Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    if !first {
        ui.add_space(4.0);
        ui.separator();
    }
    let top_y = ui.cursor().top();
    let (_, openness, top) = header(ui, b, Level::Part, &head, actions);
    let mut content = top;
    if openness > 0.0 {
        let mut state =
            CollapsingState::load_with_default_open(ui.ctx(), Id::unique(("fold", head.key)), true);
        state.show_body_unindented(ui, |ui| {
            let before = ui.cursor().top();
            body(ui, b);
            let r = ui.min_rect();
            content = Rect::from_min_max(egui::pos2(r.left(), before), r.max);
        });
    }
    let frame = Rect::from_min_max(
        egui::pos2(top.left(), top_y),
        egui::pos2(top.right(), ui.min_rect().bottom().max(top.bottom())),
    );
    record(ui, head.key, frame, content);
}

/// A section's title with no fold: the QUEUES rule over the lanes
pub fn rule(ui: &mut Ui, title: &str) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(semibold(LANE + 3.0)).color(TEXT));
    });
    ui.add_space(2.0);
}
