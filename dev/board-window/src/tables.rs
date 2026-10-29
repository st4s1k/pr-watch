// Every list with columns is one of these egui_extras tables: a lane's Queue, Done and Parked, Released, Errors. A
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
use crate::theme::{semibold, GREEN, SMALL, TEXT2, TEXT3};
use crate::Board;
use eframe::egui::{self, Align, Id, Layout, RichText, Sense, Ui};
use egui_extras::{Column, TableBuilder};

const HEAD_HIGH: f32 = 24.0;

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
    pub building: bool,
    pub vip: bool,
}

/// A table: its key, its columns, the actions its hovered row shows and the command each runs (from the action's words
/// and the row), and "builds pause here" over the row at `rule`
pub struct Table<'a> {
    pub key: &'a str,
    pub columns: &'a [Col<'a>],
    pub actions: &'a [(Icon, &'a str)],
    pub act: &'a dyn Fn(&str, &Row) -> Cmd,
    pub rule: Option<(usize, String)>,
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

/// A column's width: the title's takes what is left
fn column(c: &Col, last: bool, actions: usize) -> Column {
    let least = if last { 70.0 * actions as f32 } else { 0.0 };
    match c.cell {
        Cell::Title => Column::remainder().clip(true),
        Cell::Number => Column::exact(28.0),
        Cell::Hash => Column::auto().at_least(least.max(64.0)).clip(true),
        Cell::Quiet => Column::auto()
            .at_least(least.max(120.0))
            .at_most(260.0)
            .clip(true),
        _ => Column::auto()
            .at_least(least.max(40.0))
            .at_most(240.0)
            .clip(true),
    }
}

pub fn table(ui: &mut Ui, b: &mut Board, t: Table, rows: Vec<Row>) {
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
    let rule = if sorted_now || page > 0 {
        None
    } else {
        t.rule.clone().filter(|(at, _)| *at < rows.len())
    };
    let ctx = ui.ctx().clone();
    let was = ctx.data(|d| d.get_temp::<usize>(hovered_id(t.key)));
    let mut now = None;
    let last = t.columns.len() - 1;
    let mut builder = TableBuilder::new(ui)
        .id_salt(t.key)
        .vscroll(false)
        .striped(false)
        .cell_layout(Layout::left_to_right(Align::Center))
        .sense(Sense::click());
    for (i, c) in t.columns.iter().enumerate() {
        builder = builder.column(column(c, i == last, t.actions.len()));
    }
    builder
        .header(HEAD_HIGH, |mut h| {
            for (i, c) in t.columns.iter().enumerate() {
                h.col(|ui| {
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
                        RichText::new(c.name).font(semibold(SMALL)).color(colour),
                    )
                    .frame(false);
                    if ui
                        .add(name)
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
            let mut faded = false;
            for (i, r) in rows.iter().enumerate() {
                if let Some((_, words)) = rule.as_ref().filter(|(at, _)| *at == i) {
                    pause_row(&mut body, t.columns, words);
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
                body.row(high, |mut row| {
                    // lit while the pointer is anywhere on the row: egui_extras lights it only while the row
                    // itself is hovered, so a button or a label on it took the light away. An open row stays lit
                    row.set_hovered(open || was == Some(i));
                    for (c, cell) in r.cells.iter().enumerate() {
                        let kind = t.columns[c].cell;
                        let acts =
                            c == last && was == Some(i) && !t.actions.is_empty() && !r.building;
                        row.col(|ui| {
                            if open && kind == Cell::Title {
                                took = Some(open_title(ui, cell, r, faded, &mut b.marks));
                                return;
                            }
                            let mut draw = |ui: &mut Ui| {
                                if acts {
                                    actions(ui, b, &t, r);
                                } else if kind == Cell::Number && r.building {
                                    ui.add(egui::Spinner::new().size(12.0).color(GREEN));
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
                    if res
                        .ctx
                        .pointer_hover_pos()
                        .is_some_and(|p| res.rect.contains(p))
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
                    }
                }
            }
        });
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

/// The hovered row's actions; a VIP row's VIP takes it back, in the terminal board's word (the maintainer,
/// 2026-10-27; 2026-10-29: "VIP item has a VIP button?")
fn actions(ui: &mut Ui, b: &mut Board, t: &Table, r: &Row) {
    for &(icon, orig) in t.actions {
        let words = orig;
        let (icon, words) = if r.vip && words == "VIP" {
            (Icon::Unvip, "un-VIP")
        } else {
            (icon, words)
        };
        row_action(ui, b, icon, words, &r.title, (t.act)(orig, r));
    }
}

/// For a table whose rows have no actions
pub fn nothing(_: &str, _: &Row) -> Cmd {
    vec![]
}
