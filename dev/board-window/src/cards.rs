// A card is a flat section of the board, which is one surface (the maintainer, 2026-10-30, on the first tight mock: the
// cards "look like windows inside some environment"): a title row (its fold arrow, its title, a state pill, its facts,
// its actions at the right; a click anywhere on it folds it) and its body under it. No frame and no title-bar fill: the
// row has the fill of the rows under it, the board's own. A thin line across the board separates the sections. A
// part's title row sits inside a body, a hairline between parts and between the blocks of a body. Folds animate with
// egui's own CollapsingState; the board keeps which are open.
use crate::icons::Icon;
use crate::parts::{facts, pill_within, record, Fact};
use crate::theme::{semibold, Tone, LINE, TEXT, TEXT2, TEXT3, TITLE};
use crate::Board;
use eframe::egui::{
    self, collapsing_header::CollapsingState, vec2, Align, Frame, Id, Label, Layout, Margin, Rect,
    Response, RichText, Sense, Stroke, Ui, UiBuilder,
};
use std::f32::consts::FRAC_PI_2;

/// The air at each side between the board's words and the window's edge; a line between sections runs out into it, to
/// the edge
pub const SIDE: i8 = 16;
/// The air over the first section, under the line below the header bar
pub const TOP: i8 = 8;
/// Every title row's height: a chevron and a title, with a 22 pt control at its end and 2 pt of air above and below it
pub(crate) const TITLE_HIGH: f32 = 26.0;
/// The title row's gap between its chevron and its title
const GAP: f32 = 4.0;
/// The air a hairline between a card's parts or blocks takes, above and below it together; it is a visible line (LINE)
const PART_GAP: f32 = 5.0;

/// What a title row is: a section's, or a part's, which sits inside a body
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Section,
    Part,
}

/// How wide a fold's guide column is: the chevron's width, or half of it when the fold holds only folds
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Column {
    Full,
    Half,
}

/// What a header says: the key that names it (in the board's folds and the record), its title, a pill, its facts
pub struct Head<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub name: Option<&'a str>, // what its fold chevron is called when the title is not enough (two parts titled Settings)
    pub after: Option<&'a dyn Fn(&mut Ui)>,
    pub pill: Option<(String, Tone, bool)>,
    pub pill_tip: String, // what the pill's hover says when its words are cut short; none: no hover of its own
    pub facts: Vec<Fact>,
    pub icon: Option<Icon>,     // a mark before the title (a lane's)
    pub column: Option<Column>, // the body sits one column in, a guide line down its chevron's centre
    pub nested: bool, // the section sits inside a tree: its line over it stays in the tree's content cell (a lane's)
    pub pinned: bool, // this row is the copy kept at the top of the window, not the header itself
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
            facts: vec![],
            icon: None,
            column: None,
            nested: false,
            pinned: false,
        }
    }

    pub fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    pub fn after(mut self, f: &'a dyn Fn(&mut Ui)) -> Self {
        self.after = Some(f);
        self
    }

    pub fn icon(mut self, icon: Option<Icon>) -> Self {
        self.icon = icon;
        self
    }

    pub fn column(mut self, c: Column) -> Self {
        self.column = Some(c);
        self
    }

    pub fn nested(mut self) -> Self {
        self.nested = true;
        self
    }

    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }

    pub fn pill(mut self, words: impl Into<String>, tone: Tone, busy: bool) -> Self {
        self.pill = Some((words.into(), tone, busy));
        self
    }

    pub fn pill_tip(mut self, tip: impl Into<String>) -> Self {
        self.pill_tip = tip.into();
        self
    }

    pub fn facts(mut self, all: Vec<Fact>) -> Self {
        self.facts = all;
        self
    }
}

/// The fold mark: a chevron that turns from right to down as the part opens
fn chevron_at(ui: &mut Ui, openness: f32, size: f32, title: &str) -> Response {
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
    res
}

pub(crate) fn chevron(ui: &mut Ui, openness: f32, size: f32, title: &str) -> bool {
    chevron_at(ui, openness, size, title).clicked()
}

/// A title row, its click anywhere but on its actions folding it; true when it is open
pub(crate) fn header(
    ui: &mut Ui,
    b: &mut Board,
    level: Level,
    head: &Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
) -> (bool, f32, Rect, Rect) {
    let open = !b.folded.contains(head.key);
    let state_id = Id::unique(("fold", head.key));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), state_id, open);
    state.set_open(open);
    let openness = state.openness(ui.ctx());
    state.store(ui.ctx());
    // one height and one type for every title row (a control is 22 pt, so 26 leaves it 2 pt above and below), as the
    // panels of Blender's properties editor: a section's is told from a part's by its colour and its place. No fill of
    // its own: it is on the board's surface, as the rows under it are
    let (high, size, font) = (TITLE_HIGH, 12.0, semibold(TITLE));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    // registered before what is drawn on it, so its actions keep their own clicks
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
    let colour = if level == Level::Part { TEXT2 } else { TEXT };
    if let Some(icon) = head.icon {
        inner.add(icon.image(16.0, colour));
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
        // one line, at most 60 % of what is left of the row, so the facts keep their room
        let room = inner.available_width() * 0.6;
        let res = pill_within(&mut inner, words, *tone, *busy, room);
        if !head.pill_tip.is_empty() {
            res.on_hover_text(&head.pill_tip);
        }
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

/// One fold: its title row, its body while open, and its guide column and line under the chevron's centre when
/// `head.column` is set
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
                        left: (wide + GAP) as i8,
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
                ui.painter().vline(
                    chevron.center().x,
                    chevron.bottom()..=inside.bottom(),
                    Stroke::new(1.0, LINE),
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

/// A hairline across the board, out to the window's edge on both sides: it separates two sections
pub fn line(ui: &mut Ui) {
    ui.add(
        egui::Separator::default()
            .spacing(1.0)
            .grow(f32::from(SIDE)),
    );
}

/// A hairline across its own cell only, for a section inside a tree: it never crosses into the tree's guide column
/// (the maintainer, 2026-11-13)
fn cell_line(ui: &mut Ui) {
    ui.add(egui::Separator::default().spacing(1.0));
}

/// A hairline between two parts of a card or two blocks of a body, with a little air about it
pub fn split(ui: &mut Ui) {
    ui.add(egui::Separator::default().spacing(PART_GAP));
}

/// A section: a line over it unless it comes first (`first`: the top of a column, or the lanes under their title), its
/// title row, its body under it; folded, the title row alone
pub fn section(
    ui: &mut Ui,
    b: &mut Board,
    first: bool,
    head: Head,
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
        fold(ui, b, Level::Section, &head, actions, |ui, b| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.set_width(ui.available_width());
            body(ui, b);
        })
    });
    record(ui, head.key, card.response.rect, card.inner.1);
}

/// A part inside a card (In flight, Queue, Done, Parked, Settings): a hairline over it unless it comes first, its
/// title row, its body under it
pub fn part(
    ui: &mut Ui,
    b: &mut Board,
    first: bool,
    head: Head,
    actions: impl FnOnce(&mut Ui, &mut Board),
    body: impl FnOnce(&mut Ui, &mut Board),
) {
    if !first {
        split(ui);
    }
    let top_y = ui.cursor().top();
    crate::pin::note_part(ui.ctx(), &head);
    let (top, content) = fold(ui, b, Level::Part, &head, actions, body);
    let frame = Rect::from_min_max(
        egui::pos2(top.left(), top_y),
        egui::pos2(top.right(), ui.min_rect().bottom().max(top.bottom())),
    );
    record(ui, head.key, frame, content);
}
