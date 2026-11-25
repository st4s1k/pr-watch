// The titles kept at the top of the window while a lane scrolls under them (the maintainer, 2026-10-30: "how about
// pinning every title up to the visible content?"): the lane's header, the part you are in, then its table's column
// names. Each is its own row again, drawn last over the cards, and pushed up by the end of its own body, so the next
// lane's header takes the place of the last. As the sticky scroll of VS Code and IntelliJ.
use crate::cards::{header, Head, Level, TITLE_HIGH};
use crate::lanehead::LaneHead;
use crate::parts::{drawn, Drawn, Fact};
use crate::read::lanes;
use crate::tables::HEAD_HIGH;
use crate::theme::{regular, COLUMNS, LINE, SMALL, SURFACE, TEXT3};
use crate::Board;
use eframe::egui::{
    pos2, Align, Context, Id, Label, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder,
};

/// What the cards drew this frame that a pinned row needs again: each part's title row, each table's column names
#[derive(Clone, Default)]
struct Seen {
    parts: Vec<(String, String, Vec<Fact>)>,
    columns: Vec<(String, Vec<(String, Rect)>)>,
}

fn seen_id() -> Id {
    Id::unique("board-window-pinned")
}

/// Forgets the last frame's rows
pub fn start(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(seen_id(), Seen::default()));
}

pub fn note_part(ctx: &Context, head: &Head) {
    let part = (
        head.key.to_string(),
        head.title.to_string(),
        head.facts.clone(),
    );
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Seen>(seen_id())
            .parts
            .push(part)
    });
}

/// A table's column names with the place of each name's words, as the last frame drew them (the number column has none)
pub fn note_columns(ctx: &Context, key: &str, names: Vec<(String, Rect)>) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Seen>(seen_id())
            .columns
            .push((key.into(), names))
    });
}

pub fn heads(ctx: &Context, key: &str) -> Vec<(String, Rect)> {
    let seen = ctx
        .data(|d| d.get_temp::<Seen>(seen_id()))
        .unwrap_or_default();
    seen.columns
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, names)| names)
        .unwrap_or_default()
}

/// A bar of the board's surface over the cards, `high` tall at `y`
fn bar(ui: &Ui, view: Rect, y: f32, high: f32, fill: eframe::egui::Color32) -> Rect {
    let rect = Rect::from_min_max(pos2(view.left(), y), pos2(view.right(), y + high));
    ui.painter().rect_filled(rect, 0.0, fill);
    rect
}

/// A title row at `y` under the card's own left and right, drawn as its card draws it
fn row(ui: &mut Ui, b: &mut Board, level: Level, head: Head, frame: Rect, y: f32) {
    let rect = Rect::from_min_max(pos2(frame.left(), y), pos2(frame.right(), y + TITLE_HIGH));
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    header(&mut inner, b, level, &head.pinned(), |_, _| {});
}

/// The column names over a table, at the x of the names in the table's own header
fn columns(ui: &mut Ui, view: Rect, key: &str, names: &[(String, Rect)], y: f32) {
    let strip = bar(ui, view, y, HEAD_HIGH, COLUMNS);
    ui.painter().hline(
        strip.x_range(),
        strip.bottom() - 0.5,
        Stroke::new(1.0, LINE),
    );
    for (name, at) in names {
        let cell = Rect::from_min_max(pos2(at.left(), y), pos2(at.right() + 1.0, y + HEAD_HIGH));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(cell)
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.add(Label::new(RichText::new(name).font(regular(SMALL)).color(TEXT3)).extend());
    }
    // the strip keeps the clicks off the rows under it
    ui.interact(strip, Id::unique(("pinned columns", key)), Sense::click());
}

/// Draws the stack for the lane the window is scrolled into: its header, the part whose title has gone up, and that
/// part's column names, each only while its own body still shows under it
pub fn pinned(ui: &mut Ui, b: &mut Board) {
    let view = ui.clip_rect();
    let ctx = ui.ctx().clone();
    let (cards, seen) = (
        drawn(&ctx),
        ctx.data(|d| d.get_temp::<Seen>(seen_id()))
            .unwrap_or_default(),
    );
    let frame_of = |key: &str| cards.iter().find(|d| d.key == key);
    let read = b.read.clone();
    let Some((l, lane)) = lanes(&read).into_iter().find_map(|l| {
        let d = frame_of(l.title)?;
        (d.frame.min.y < view.top() && d.frame.max.y > view.top()).then_some((d.frame, l))
    }) else {
        return;
    };
    let y = view.top().min(l.max.y - TITLE_HIGH);
    bar(ui, view, y, TITLE_HIGH, SURFACE);
    row(ui, b, Level::Section, LaneHead::of(&lane, &b.read), l, y);
    let mut under = y + TITLE_HIGH;
    let prefix = format!("{} ", lane.title);
    let part = seen
        .parts
        .iter()
        .filter(|(k, ..)| k.starts_with(&prefix))
        .find_map(|(key, title, facts)| {
            let d = frame_of(key)?;
            (d.frame.min.y + 3.0 < under && d.frame.max.y > under)
                .then(|| (d.clone(), key, title, facts))
        });
    if let Some((Drawn { frame, content, .. }, key, title, facts)) = part {
        let y = under.min(frame.max.y - TITLE_HIGH);
        bar(ui, view, y, TITLE_HIGH, SURFACE);
        row(
            ui,
            b,
            Level::Part,
            Head::new(key, title).facts(facts.clone()),
            frame,
            y,
        );
        under = y + TITLE_HIGH;
        let names = heads(&ctx, key);
        if names
            .first()
            .is_some_and(|f| f.1.min.y < under && content.max.y > under)
        {
            let y = under.min(content.max.y - HEAD_HIGH);
            columns(ui, view, key, &names, y);
            under = y + HEAD_HIGH;
        }
    }
    ui.painter()
        .hline(view.x_range(), under - 0.5, Stroke::new(1.0, LINE));
}
