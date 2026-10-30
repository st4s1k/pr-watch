// Every list with columns is one of these egui_extras tables: a lane's Queue, Done and Parked, Released, Errors; its
// column names are on a fill of their own over a hairline, its rows striped. A
// click on a column's name sorts by it (again: the other way); the row under the pointer takes egui's hover fill and
// shows its actions in the last column (Park and VIP, Unpark). A click on a row opens it in place, its whole text
// under its title, one row open on the whole board; a second click folds it (the maintainer, 2026-10-29, quiz "Expand
// in place": no window over the board). "Builds pause here" is a row with egui_extras' own line over it, in amber, and
// the rows under it fade, as the terminal board fades what waits. Under a long list: its pages (pages.rs).
use crate::cells::{first_line, open_title, pause_row, show_cell, ROW_HIGH, TWO_HIGH};
use crate::controls::row_action;
use crate::run::Cmd;
use crate::icons::Icon;
use crate::pages::{footer, Page};
use crate::widths::fit_all;
use crate::theme::{regular, COLUMNS, GREEN, LINE, SMALL, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, Id, Layout, RichText, Sense, Ui};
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
    Title,  // the words that matter, the widest column
    Pill,   // a short mark: a size, Sonar's word
    Quiet,  // what explains the row
    Time,   // when, faint
    Hash,   // a sha, in the system's monospace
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
pub struct Row {
    pub cells: Vec<String>,
    pub title: String,
    pub under: String,
    pub more: Vec<String>,
    pub md: String, // the item's own text as Markdown, shown formatted under `more`; empty: the read has none
    pub link: Option<(String, String)>, // a link in the open row: its words and its page
    pub building: bool,
    pub vip: bool,
}

/// A line over the row at `at` (its place in the whole list): its words in amber, and the command of its Remove
/// pause (none: no action on it); the rows under it fade
pub struct Rule {
    pub at: usize,
    pub words: String,
    pub remove: Cmd,
}

/// A table: its key, its columns, the actions its hovered row shows and the command each runs (from the action's words
/// and the row; an action with no command for a row is not shown on it), and its `rules` ("builds pause here", a
/// pause you placed)
pub struct Table<'a> {
    pub key: &'a str,
    pub columns: &'a [Col<'a>],
    pub actions: &'a [(Icon, &'a str)],
    pub act: &'a dyn Fn(&str, &Row) -> Cmd,
    pub rules: Vec<Rule>,
    pub first: usize,
}

/// How many rows a page shows: its pick, else `first`
pub fn shown(b: &Board, key: &str, first: usize) -> usize {
    b.rows.get(key).copied().unwrap_or(first)
}

/// The rows in the table's sort, or as given when it is not sorted
fn sorted(b: &Board, key: &str, mut rows: Vec<Row>) -> Vec<Row> {
    if let Some(&(col, up)) = b.sorts.get(key) {
        let cell = |r: &Row| r.cells.get(col).cloned().unwrap_or_default();
        rows.sort_by(|a, b| {
            let (x, y) = (cell(a), cell(b));
            let by = match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
                (Ok(p), Ok(q)) => p.total_cmp(&q),
                _ => x.cmp(&y),
            };
            if up {
                by
            } else {
                by.reverse()
            }
        });
    }
    rows
}

fn sort_by(b: &mut Board, key: &str, col: usize) {
    let up = !matches!(b.sorts.get(key), Some(&(c, true)) if c == col);
    b.sorts.insert(key.into(), (col, up));
}

fn hovered_id(key: &str) -> Id {
    Id::unique(("board-window-hovered", key))
}

/// The open row's height, as its last frame measured it
fn open_id(key: &str, title: &str) -> Id {
    Id::unique(("board-window-open-row", key, title))
}

/// A column's width: the title's takes what is left, the rest fit their widest cell (widths.rs); the last one keeps
/// room for the row's actions
fn column(c: &Col, fitted: f32, last: bool, actions: usize) -> Column {
    match c.cell {
        Cell::Title => Column::remainder().clip(true),
        _ => {
            let least = if last { 70.0 * actions as f32 } else { 0.0 };
            Column::exact(fitted.max(least)).clip(true)
        }
    }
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
    inset(ui, |ui| table_in(ui, b, t, rows));
}

fn table_in(ui: &mut Ui, b: &mut Board, t: Table, rows: Vec<Row>) {
    if rows.is_empty() {
        ui.label(RichText::new("Nothing queued.").color(TEXT3));
        return;
    }
    let n = shown(b, t.key, t.first).min(rows.len());
    let total = rows.len();
    let pages = total.div_ceil(n.max(1));
    let page = b.pages.get(t.key).copied().unwrap_or(0).min(pages - 1);
    let sorted_now = b.sorts.contains_key(t.key);
    let from = page * n;
    let rows: Vec<Row> = sorted(b, t.key, rows)
        .into_iter()
        .skip(from)
        .take(n)
        .collect();
    let rules: &[Rule] = if sorted_now { &[] } else { &t.rules };
    let ctx = ui.ctx().clone();
    let was = ctx.data(|d| d.get_temp::<usize>(hovered_id(t.key)));
    let mut now = None;
    let last = t.columns.len() - 1;
    let ui_room = ui.available_width();
    let mut builder = TableBuilder::new(ui)
        .id_salt(t.key)
        .vscroll(false)
        .striped(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .sense(Sense::click());
    let widths = fit_all(&ctx, t.columns, &rows, ui_room);
    let mut names = vec![]; // where each column name stands, for the pinned copy (pin.rs)
    for (i, c) in t.columns.iter().enumerate() {
        builder = builder.column(column(c, widths[i], i == last, t.actions.len()));
    }
    builder
        .header(HEAD_HIGH, |mut h| {
            for (i, c) in t.columns.iter().enumerate() {
                h.col(|ui| {
                    head_cell(ui);
                    if c.cell == Cell::Number {
                        return;
                    }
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
                    {
                        sort_by(b, t.key, i);
                    }
                    if let Some(up) = sorted_here {
                        let icon = if up { Icon::SortUp } else { Icon::SortDown };
                        ui.add(icon.image(11.0, TEXT2));
                    }
                });
            }
        })
        .body(|mut body| {
            let mut faded = rules.iter().any(|r| r.at < from);
            for (i, r) in rows.iter().enumerate() {
                for rule in rules.iter().filter(|rule| rule.at == from + i) {
                    let mut remove = |ui: &mut Ui| {
                        row_action(ui, b, Icon::Close, "Remove pause", t.key, rule.remove.clone());
                    };
                    let last: Option<&mut dyn FnMut(&mut Ui)> =
                        (!rule.remove.is_empty()).then_some(&mut remove);
                    pause_row(&mut body, t.columns, &rule.words, last);
                    faded = true;
                }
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
                let mut took = None;
                let gap = ctx.global_style().spacing.item_spacing.y;
                body.row(high, |mut row| {
                    // lit while the pointer is anywhere on the row: egui_extras lights it only while the row
                    // itself is hovered, so a button or a label on it took the light away. An open row stays lit
                    row.set_hovered(open || was == Some(i));
                    for (c, cell) in r.cells.iter().enumerate() {
                        let kind = t.columns[c].cell;
                        let acts = c == last && was == Some(i) && has_action(&t, r);
                        row.col(|ui| {
                            if open && kind == Cell::Title {
                                took = Some(open_title(ui, cell, r, faded, &mut b.marks));
                                return;
                            }
                            let mut draw = |ui: &mut Ui| {
                                if acts {
                                    actions(ui, b, &t, r);
                                } else if kind == Cell::Number && r.building {
                                    crate::spin::spinner(ui, 12.0, GREEN);
                                } else {
                                    show_cell(ui, kind, cell, r, faded);
                                }
                            };
                            if open {
                                first_line(ui, draw);
                            } else {
                                draw(ui);
                            }
                        });
                    }
                    let res = row.response();
                    // the row and the strip under it, so no point of the body is outside every row
                    let pitch = res.rect.with_max_y(res.rect.max.y + gap);
                    if res
                        .ctx
                        .pointer_hover_pos()
                        .is_some_and(|p| pitch.contains(p))
                    {
                        now = Some(i);
                    }
                    if res.clicked() {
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
        let p = Page {
            from,
            count: rows.len(),
            total,
            page,
            pages,
        };
        footer(ui, b, t.key, p);
    }
}

/// Whether the hovered row has an action to show: not the row being built, and one with a command
fn has_action(t: &Table, r: &Row) -> bool {
    !r.building && t.actions.iter().any(|(_, w)| !(t.act)(w, r).is_empty())
}

/// The hovered row's actions; a VIP row's VIP takes it back, in the terminal board's word (the maintainer,
/// 2026-10-27; 2026-10-29: "VIP item has a VIP button?")
fn actions(ui: &mut Ui, b: &mut Board, t: &Table, r: &Row) {
    for &(icon, orig) in t.actions.iter().filter(|(_, w)| !(t.act)(w, r).is_empty()) {
        let (icon, words) = if r.vip && orig == "VIP" {
            (Icon::Unvip, "un-VIP")
        } else {
            (icon, orig)
        };
        row_action(ui, b, icon, words, &r.title, (t.act)(orig, r));
    }
}

/// For a table whose rows have no actions
pub fn nothing(_: &str, _: &Row) -> Cmd {
    vec![]
}
