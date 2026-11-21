// Every list with columns is one of these egui_extras tables: a lane's Queue, Done and Parked, Released, Errors; its
// column names are on a fill of their own over a hairline, its rows striped. A
// click on a column's name sorts by it (again: the other way, a third time: off); the row under the pointer takes egui's hover fill and
// shows its actions in a slot at the end of the last column (Unpark, Clear), so its line never moves on hover. A queue
// row has no buttons: its Park, VIP and Pause here are its right-click menu (rowmenu.rs). A click on a row opens it in
// place, its title whole and wrapped in its Title cell; its text goes under the row, across the table from the Title column, one row open on
// the whole board; a second click folds it (the maintainer, 2026-10-29, quiz "Expand in place": no window over the
// board). A VIP row has a violet bar at its left edge and a faint violet tint (rowmenu.rs). In flight shows it by a VIP pill and a violet bar (flight.rs). The row where builds pause is amber with a pause mark, and it and the rows
// under it fade, as the terminal board fades what waits. Under a long list: its footer (pages.rs); the wheel over it moves its rows (wheel.rs).
use crate::cells::{Cells, ROW_HIGH, TWO_HIGH};
use crate::reader::parts::PartMark;
use crate::reader::partsrow::PartsRow;
use crate::reader::vipneeds::Lifter;
use crate::rowmenu::RowMenu;
use crate::run::Cmd;
use crate::icons::Icon;
use crate::pages::{footer, Page};
use crate::wheel::Wheel;
use crate::widths::{self, Widths};
use crate::theme::{self, regular, COLUMNS, LINE, BODY, SMALL, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, pos2, vec2, Align, Id, Layout, Rect, RichText, Sense, Ui};
use egui_extras::{Column, TableBuilder};

/// A table's column names: as high as a cell's text with a line of air, dim, over a hairline
pub const HEAD_HIGH: f32 = 20.0;

/// A column name's cell: the names' row has a fill of its own (COLUMNS) and a hairline under it, each cell painting its
/// part, wider by half the gap to its neighbours as a striped row is (egui_extras), so the parts meet in one strip
pub fn head_cell(ui: &Ui) {
    let r = ui.max_rect();
    let half = ui.spacing().item_spacing.x / 2.0;
    let strip = r.expand2(egui::vec2(half, 0.0));
    // a cell's clip is its own rect, which would cut the half-gap it paints into its neighbour's
    let mut p = ui.painter().clone();
    p.set_clip_rect(ui.clip_rect().expand2(egui::vec2(half, 1.0)));
    p.rect_filled(strip, 0.0, COLUMNS);
    p.hline(strip.x_range(), strip.bottom() - 0.5, egui::Stroke::new(1.0, LINE));
}

/// How a cell shows its words
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Number, // a row's place, right-aligned and faint
    Mark,   // a part's mark (done, in hand, to come), then its number
    Title,  // the words that matter, the widest column
    Pill,   // a short mark: Sonar's word
    Size,   // an item's size as a pill, then a VIP pill on a VIP row (the maintainer, 2026-11-08: a VIP tag everywhere)
    Quiet,  // what explains the row
    Time,   // when, faint
    Hash,   // a sha, in the system's monospace
    Commit, // a sha, a link when the row has a url
    Name,   // an item's id, grey in the monospace, cut with "…" and whole on hover
}

/// A column: its name and how its cells show
pub struct Col<'a> {
    pub name: &'a str,
    pub cell: Cell,
}

pub const fn col(name: &str, cell: Cell) -> Col<'_> {
    Col { name, cell }
}

/// One row: its cells in the table's columns, the title that names it (in the board's open row and its actions'
/// presses), a line under its title when it has one (an error's triage), what it shows open under its whole title
/// (lines, then the item's Markdown), and how it looks
#[derive(Default)]
pub struct Row {
    pub name: String, // the item's id, the name chat and "after <item>" use; empty: no row to jump to
    pub note: String, // grey words after the title ("after <item>")
    pub warn: bool,   // the note in amber
    pub after: String, // the id the grey note names: a click on the note jumps to that row
    pub cells: Vec<String>,
    pub title: String,
    pub under: String,
    pub more: Vec<String>,
    pub md: String, // the item's own text as Markdown, shown formatted under `more`; empty: the read has none
    pub link: Option<(String, String)>, // a link in the open row: its words and its page
    pub building: bool,
    pub vip: bool,
    pub lifter: Option<Lifter>, // VIP only because this marked item needs it
    pub pause: PauseMark,
    pub release: bool,  // the first row the next release leaves out: the teal tag mark before its title
    pub hold: String, // with PauseMark::Builds: the gate's words ("Waits for room · 07:26"); the mark's hover says it
    pub mark: Option<PartMark>,
    pub url: String,
    pub parts: Option<PartsRow>, // the list an open row draws over its text (partslist.rs)
    pub fixed: bool, // a press does not open the row
}

/// Whether builds stop before a row: the runner is paused and they stop before this one, or your Pause here is on it
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PauseMark {
    #[default]
    None,
    Builds,
    Yours,
}

/// A table: its key, its columns, the actions its hovered row shows and the command each runs (from the action's words
/// and the row; an action with no command for a row is not shown on it), and the `menu` its right-click opens (the
/// same kind of entries; none: no menu)
pub struct Table<'a> {
    pub key: &'a str,
    pub columns: &'a [Col<'a>],
    pub actions: &'a [(Icon, &'a str)],
    pub menu: &'a [(Icon, &'a str)],
    pub act: &'a dyn Fn(&str, &Row) -> Cmd,
    pub first: usize,
}

impl Table<'_> {
    /// A striped table with no scroll of its own and centered cells, for a small card table
    pub fn striped<'a>(ui: &'a mut Ui, id: impl egui::AsIdSalt) -> TableBuilder<'a> {
        TableBuilder::new(ui)
            .id_salt(id)
            .vscroll(false)
            .striped(true)
            .cell_layout(Layout::left_to_right(Align::Center))
    }
}

/// How many rows a page shows: its pick, else `first`
pub fn shown(b: &Board, key: &str, first: usize) -> usize {
    b.rows.get(key).copied().unwrap_or(first)
}

fn hovered_id(key: &str) -> Id {
    Id::unique(("board-window-hovered", key))
}

/// The row of the table `key` the pointer is on (its place on the page), as the last frame found it
pub fn hovered_row(ctx: &egui::Context, key: &str) -> Option<usize> {
    ctx.data(|d| d.get_temp::<usize>(hovered_id(key)))
}

/// The open row's height, as its last frame measured it
fn open_id(key: &str, title: &str) -> Id {
    Id::unique(("board-window-open-row", key, title))
}

/// A column's width: the title's takes what is left and is not resizable (egui keeps a resizable column's old width, so
/// the table would stop short after the window widens); the rest start at their widest cell (widths.rs), a name or a
/// quiet one at most `CAP`; they can be dragged at their header edge, and egui keeps the width over restarts (the
/// maintainer, 2026-11-10: "make columns resizable")
fn column(c: &Col, fitted: f32) -> Column {
    match c.cell {
        Cell::Title => Column::remainder().at_least(60.0).clip(true).resizable(false),
        Cell::Name | Cell::Quiet => Column::initial(fitted).at_least(30.0).at_most(widths::CAP).clip(true).resizable(true),
        _ => Column::initial(fitted).at_least(30.0).clip(true).resizable(true),
    }
}

fn jump_id() -> Id {
    Id::unique("board-window-jump")
}

fn lit_id() -> Id {
    Id::unique("board-window-lit")
}

/// How long a row jumped to stays lit, in seconds
const LIT_FOR: f64 = 1.5;

/// A click on "after <item>": the table that has the row named scrolls to it and lights it a moment
pub fn jump_to(ctx: &egui::Context, name: &str) {
    ctx.data_mut(|d| d.insert_temp(jump_id(), name.to_string()));
    ctx.request_repaint();
}

/// The jump waiting for this table: the place of the row it names in `rows`, which starts the light
fn take_jump(ctx: &egui::Context, rows: &[Row]) -> Option<usize> {
    let name = ctx.data(|d| d.get_temp::<String>(jump_id()))?;
    let at = rows.iter().position(|r| !r.name.is_empty() && r.name == name)?;
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        d.remove::<String>(jump_id());
        d.insert_temp(lit_id(), (name, now));
    });
    Some(at)
}

/// How lit the row `name` is now, 0 to 1: it fades over `LIT_FOR` seconds
fn lit(ctx: &egui::Context, name: &str) -> f32 {
    let Some((lit, since)) = ctx.data(|d| d.get_temp::<(String, f64)>(lit_id())) else { return 0.0 };
    let left = 1.0 - (ctx.input(|i| i.time) - since) / LIT_FOR;
    if lit != name || left <= 0.0 {
        return 0.0;
    }
    ctx.request_repaint();
    left as f32
}

/// The room at the end of the last column for the row actions: each one's words, its icon and its padding
fn action_slot(ctx: &egui::Context, actions: &[(Icon, &str)]) -> f32 {
    actions.iter().map(|(_, w)| Widths::text(ctx, w, regular(BODY)) + 40.0).sum()
}

/// A table's inset: the half-gap a striped row and the column names' strip run past the cells, so they end where the
/// section's words end instead of past them
pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(3, 0))
        .show(ui, add)
        .inner
}

pub fn table(ui: &mut Ui, b: &mut Board, t: Table, rows: Vec<Row>) {
    inset(ui, |ui| {
        ui.spacing_mut().item_spacing = theme::GAP; // the block that draws a table cannot change its gaps
        table_in(ui, b, t, rows)
    });
}

fn table_in(ui: &mut Ui, b: &mut Board, t: Table, rows: Vec<Row>) {
    if rows.is_empty() {
        ui.label(RichText::new("Nothing queued.").color(TEXT3));
        return;
    }
    let n = shown(b, t.key, t.first).min(rows.len());
    let total = rows.len();
    let mut from = b.pages.get(t.key).copied().unwrap_or(0).min(total - n);
    // a click in an unselected table only selects it; the table's own controls work once it is (wheel.rs), but the Rows menu
    let armed = b.selected.as_deref() == Some(t.key);
    let sorted_now = b.sorts.contains_key(t.key);
    let mut all = b.sorts.sorted(t.key, rows);
    if sorted_now {
        all.iter_mut().for_each(|r| r.release = false); // a sorted list shows no mark, as no pause mark's fade
    }
    let jump = take_jump(ui.ctx(), &all); // a click on "after <item>" in this table's rows
    if let Some(at) = jump.filter(|at| !(from..from + n).contains(at)) {
        from = at.min(total - n); // the row is on another page: show it
        b.pages.insert(t.key.into(), from);
    }
    // fade from the paused row on, unless the list is sorted: then its order is no queue
    let paused = |r: &Row| !sorted_now && r.pause != PauseMark::None;
    let mut faded = all.iter().take(from).any(paused);
    let ctx = ui.ctx().clone();
    let (ui_room, slot) = (ui.available_width(), action_slot(&ctx, t.actions));
    // fit to every row, so the columns stay put while the rows move
    let widths = Widths::new(&ctx, &all).fit_all(t.columns, ui_room, slot);
    let rows: Vec<Row> = all.into_iter().skip(from).take(n).collect();
    let top = ui.cursor().top();
    let was = hovered_row(&ctx, t.key);
    let mut now = None;
    let last = t.columns.len() - 1;
    let mut builder = TableBuilder::new(ui)
        .id_salt(t.key)
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .sense(Sense::click());
    let mut names = vec![]; // where each column name stands, for the pinned copy (pin.rs)
    for (i, c) in t.columns.iter().enumerate() {
        builder = builder.column(column(c, widths[i]));
    }
    builder
        .header(HEAD_HIGH, |mut h| {
            for (i, c) in t.columns.iter().enumerate() {
                h.col(|ui| {
                    head_cell(ui);
                    if c.cell == Cell::Number {
                        let head = egui::Button::new(
                            RichText::new(c.name).font(regular(SMALL)).color(TEXT3),
                        )
                        .frame(false);
                        if ui.add(head).on_hover_text("Queue order").clicked() && armed {
                            b.sorts.off(t.key); // back to queue order
                        }
                        return;
                    }
                    // a part's number column names itself over its right-aligned numbers
                    let side = if c.cell == Cell::Mark { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
                    ui.with_layout(side, |ui| {
                        let sorted_here = b
                            .sorts
                            .get(t.key)
                            .filter(|(col, _)| *col == i)
                            .map(|(_, up)| *up);
                        let colour = if sorted_here.is_some() { TEXT2 } else { TEXT3 };
                        let name = egui::Button::new(
                            RichText::new(c.name).font(regular(SMALL)).color(colour),
                        )
                        .frame(false);
                        let name = ui.add(name);
                        names.push((c.name.to_string(), name.rect));
                        if name
                            .on_hover_text(format!("Sort by {}", c.name.to_lowercase()))
                            .clicked()
                            && armed
                        {
                            b.sorts.click(t.key, i);
                        }
                        if let Some(up) = sorted_here {
                            let icon = if up { Icon::SortUp } else { Icon::SortDown };
                            ui.add(icon.image(11.0, TEXT2));
                        }
                    });
                });
            }
        })
        .body(|mut body| {
            for (i, r) in rows.iter().enumerate() {
                faded |= paused(r);
                let open = b
                    .opened
                    .as_ref()
                    .is_some_and(|(key, title)| key == t.key && *title == r.title);
                let closed = if r.under.is_empty() {
                    ROW_HIGH
                } else {
                    TWO_HIGH
                };
                let high = if open {
                    ctx.data(|d| d.get_temp::<f32>(open_id(t.key, &r.title)))
                        .unwrap_or(closed)
                } else {
                    closed
                };
                RowMenu::new_row(&ctx); // its own hover texts are counted from here
                let cells = Cells::new(r, faded);
                let (mut took, mut title_at, mut title_high) = (None, None, closed); // the Title cell's left edge and the height of its whole title
                let gap = ctx.global_style().spacing.item_spacing.y;
                body.row(high, |mut row| {
                    // lit while the pointer is anywhere on the row: egui_extras lights it only while the row
                    // itself is hovered, so a button or a label on it took the light away. An open row stays lit
                    row.set_hovered(open || was == Some(i));
                    for (c, cell) in r.cells.iter().enumerate() {
                        let kind = t.columns[c].cell;
                        let acts = c == last && was == Some(i) && RowMenu::has_action(t.actions, t.act, r);
                        let room = if c == last { slot } else { 0.0 }; // the end of the last cell is the actions'
                        row.col(|ui| {
                            RowMenu::tint(ui, r, c == 0);
                            let (left, top) = (ui.max_rect().left(), ui.max_rect().top());
                            if kind == Cell::Title {
                                title_at = Some(left);
                            }
                            let right = ui.max_rect().right();
                            if open && kind == Cell::Title {
                                // the whole title wrapped in its cell; the actions stay at the top, right of it
                                let words = (ui.available_width() - room).max(0.0);
                                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                                    let wrapped = Layout::top_down(Align::Min);
                                    let own = ui.allocate_ui_with_layout(vec2(words, 0.0), wrapped, |ui| cells.open_title(ui, cell));
                                    title_high = title_high.max(own.inner);
                                    if acts {
                                        RowMenu::actions(ui, b, t.actions, t.act, r);
                                    }
                                });
                            } else {
                                let mut draw = |ui: &mut Ui| {
                                    if room == 0.0 {
                                        return cells.show(ui, kind, cell);
                                    }
                                    let line = Layout::left_to_right(Align::Center);
                                    let words = vec2((ui.available_width() - room).max(0.0), closed);
                                    ui.allocate_ui_with_layout(words, line, |ui| cells.show(ui, kind, cell));
                                    if acts {
                                        ui.with_layout(line, |ui| RowMenu::actions(ui, b, t.actions, t.act, r));
                                    }
                                };
                                if !open {
                                    return draw(ui);
                                }
                                Cells::first_line(ui, closed, draw);
                            }
                            if open && c == last {
                                let area = Rect::from_min_max(pos2(title_at.unwrap_or(left), top + title_high), pos2(right, top + 10_000.0));
                                took = Some(title_high + cells.open_text(ui, area, b));
                            }
                        });
                    }
                    let res = row.response();
                    if jump == Some(from + i) {
                        res.scroll_to_me(Some(Align::Center));
                    }
                    let glow = lit(&ctx, &r.name);
                    if glow > 0.0 {
                        let fill = crate::theme::ACCENT.gamma_multiply(0.25 * glow);
                        ctx.layer_painter(res.layer_id).rect_filled(res.rect, 0.0, fill);
                    }
                    RowMenu::menu(res.clone(), b, &t, r);
                    // the row and the strip under it, so no point of the body is outside every row
                    let pitch = res.rect.with_max_y(res.rect.max.y + gap);
                    if res
                        .ctx
                        .pointer_hover_pos()
                        .is_some_and(|p| pitch.contains(p))
                    {
                        now = Some(i);
                    }
                    if res.clicked() && armed && !r.fixed {
                        b.opened = (!open).then(|| (t.key.to_string(), r.title.clone()));
                    }
                });
                // drawn at the height its last frame took: a new height draws the frame again before it shows
                if let Some(took) = took.map(|h: f32| h.max(closed)) {
                    if (took - high).abs() > 0.5 {
                        ctx.data_mut(|d| d.insert_temp(open_id(t.key, &r.title), took));
                        ctx.request_discard("an open row's height");
                        ctx.request_repaint(); // the discard is dropped when no pass is left: draw again
                    }
                }
            }
        });
    crate::pin::note_columns(&ctx, t.key, names);

    ctx.data_mut(|d| match now {
        Some(i) => {
            d.insert_temp(hovered_id(t.key), i);
        }
        None => {
            d.remove::<usize>(hovered_id(t.key));
        }
    });
    if total > t.first.min(total) || b.rows.contains_key(t.key) {
        footer(ui, b, t.key, Page { from, count: rows.len(), total }, armed);
    }
    let area = Rect::from_min_max(pos2(ui.min_rect().left(), top), ui.min_rect().right_bottom());
    if let Some(first) = Wheel::scroll(ui, b, t.key, area, (from, n, total)) {
        b.pages.insert(t.key.into(), first);
    }
}

/// For a table whose rows have no actions
pub fn nothing(_: &str, _: &Row) -> Cmd {
    vec![]
}
