use crate::cards::{header, Head, Level, TITLE_HIGH};
use crate::lanehead::LaneHead;
use crate::parts::{drawn, Drawn, Fact};
use crate::tables::HEAD_HIGH;
use crate::Board;
use eframe::egui::{
    pos2, Align, Context, Id, Label, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder,
};
use prw_ui::theme::{self, regular, SMALL};
use std::sync::Arc;

#[derive(Clone, Default)]
struct Seen {
    parts: Vec<(String, String, Vec<Fact>)>,
    columns: Vec<(String, Vec<(String, Rect)>)>,
}

fn seen_id() -> Id {
    Id::unique("board-window-pinned")
}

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
            .push(part);
    });
}

pub fn note_columns(ctx: &Context, key: &str, names: Vec<(String, Rect)>) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Seen>(seen_id())
            .columns
            .push((key.into(), names));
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

fn bar(ui: &Ui, view: Rect, y: f32, high: f32, fill: eframe::egui::Color32) -> Rect {
    let rect = Rect::from_min_max(pos2(view.left(), y), pos2(view.right(), y + high));
    ui.painter().rect_filled(rect, 0.0, fill);
    rect
}

fn row(ui: &mut Ui, b: &mut Board, level: Level, head: Head, frame: Rect, y: f32) {
    let rect = Rect::from_min_max(pos2(frame.left(), y), pos2(frame.right(), y + TITLE_HIGH));
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    header(&mut inner, b, level, &head.pinned(), |_, _| {});
}

fn columns(ui: &mut Ui, view: Rect, key: &str, names: &[(String, Rect)], y: f32) {
    let t = theme::tokens(ui.ctx());
    let strip = bar(ui, view, y, HEAD_HIGH, t.head);
    ui.painter().hline(
        strip.x_range(),
        strip.bottom() - 0.5,
        Stroke::new(1.0, t.hair),
    );
    for (name, at) in names {
        let cell = Rect::from_min_max(pos2(at.left(), y), pos2(at.right() + 1.0, y + HEAD_HIGH));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(cell)
                .layout(Layout::left_to_right(Align::Center)),
        );
        inner.shrink_clip_rect(cell.intersect(strip));
        inner.add(Label::new(RichText::new(name).font(regular(SMALL)).color(t.faint)).truncate());
    }
    ui.interact(strip, Id::unique(("pinned columns", key)), Sense::click());
}

pub fn pinned(ui: &mut Ui, b: &mut Board) {
    let tok = theme::tokens(ui.ctx());
    let view = ui.clip_rect();
    let ctx = ui.ctx().clone();
    let (cards, seen) = (
        drawn(&ctx),
        ctx.data(|d| d.get_temp::<Seen>(seen_id()))
            .unwrap_or_default(),
    );
    let frame_of = |key: &str| cards.iter().find(|d| d.key == key);
    let snap = Arc::clone(&b.snap);
    let Some((l, lane)) = snap.lanes.iter().find_map(|l| {
        let d = frame_of(l.title)?;
        (d.frame.min.y < view.top() && d.frame.max.y > view.top()).then_some((d.frame, l))
    }) else {
        return;
    };
    let y = view.top().min(l.max.y - TITLE_HIGH);
    bar(ui, view, y, TITLE_HIGH, tok.bg);
    row(ui, b, Level::Section, LaneHead::of(lane, &snap), l, y);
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
        bar(ui, view, y, TITLE_HIGH, tok.bg);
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
        .hline(view.x_range(), under - 0.5, Stroke::new(1.0, tok.hair));
}
