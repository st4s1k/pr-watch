use crate::cells::{Cells, ROW_HIGH, TWO_HIGH};
use crate::dragrow::DragRow;
use crate::pages::{footer, Page};
use crate::reader::items::Priority;
use crate::reader::parts::PartMark;
use crate::reader::partsrow::PartsRow;
use crate::reader::priorityneeds::Lifter;
use crate::rowmenu::RowMenu;
use crate::run::Cmd;
use crate::wheel::Wheel;
use crate::widths::{self, Widths};
use crate::Board;
use eframe::egui::{self, pos2, vec2, Align, Id, Layout, Rect, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, regular, BODY, SMALL};

pub const HEAD_HIGH: f32 = TableParts::HEAD_HIGH;

pub fn head_cell(ui: &Ui) {
    TableParts::head_cell(ui);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Number,
    Mark,
    Title,
    Pill,
    Size,
    Letter,
    Priority,
    Fixed,
    Cost,
    Quiet,
    Time,
    Hash,
    Commit,
    Name,
}

impl Cell {
    fn is_centered(self) -> bool {
        matches!(
            self,
            Cell::Priority | Cell::Size | Cell::Letter | Cell::Pill | Cell::Fixed
        )
    }

    fn is_right(self) -> bool {
        matches!(self, Cell::Number | Cell::Mark | Cell::Cost)
    }
}

pub struct Col<'a> {
    pub name: &'a str,
    pub cell: Cell,
}

pub const fn col(name: &str, cell: Cell) -> Col<'_> {
    Col { name, cell }
}

#[derive(Clone, Copy, Default)]
pub struct RowFlags {
    pub release: bool,
    pub fixed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RowCut {
    pub lane: String,
    pub id: String,
    pub lost: String,
}

#[derive(Default)]
pub struct Row {
    pub name: String,
    pub note: String,
    pub warn: bool,
    pub after: String,
    pub cells: Vec<String>,
    pub title: String,
    pub under: String,
    pub more: Vec<String>,
    pub md: String,
    pub link: Option<(String, String)>,
    pub building: bool,
    pub priority: Priority,
    pub priority_by: Option<String>,
    pub lifter: Option<Lifter>,
    pub pause: PauseMark,
    pub flags: RowFlags,
    pub hold: String,
    pub mark: Option<PartMark>,
    pub url: String,
    pub parts: Option<PartsRow>,
    pub cut: Option<RowCut>,
    pub cell_hovers: Vec<Option<String>>,
    pub cell_quiet: Vec<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PauseMark {
    #[default]
    None,
    Builds,
    Yours,
}

#[derive(Clone, Copy)]
pub struct Table<'a> {
    pub key: &'a str,
    pub columns: &'a [Col<'a>],
    pub actions: &'a [(Icon, &'a str)],
    pub menu: &'a [(Icon, &'a str)],
    pub act: &'a dyn Fn(&str, &Row) -> Cmd,
    pub first: usize,
}

impl Table<'_> {
    pub fn striped(ui: &mut Ui, id: impl egui::AsIdSalt) -> TableBuilder<'_> {
        TableParts::striped(ui, id)
    }
}

pub fn shown(b: &Board, key: &str, first: usize) -> usize {
    b.rows.get(key).copied().unwrap_or(first)
}

pub fn hovered_row(ctx: &egui::Context, key: &str) -> Option<usize> {
    TableParts::hovered_row(ctx, key)
}

fn open_id(key: &str, title: &str) -> Id {
    Id::unique(("board-window-open-row", key, title))
}

fn column(c: &Col, fitted: f32) -> Column {
    match c.cell {
        Cell::Title => Column::remainder()
            .at_least(widths::MIN_TITLE)
            .clip(true)
            .resizable(false),
        Cell::Name | Cell::Quiet => Column::initial(fitted)
            .at_least(widths::MIN_COL)
            .at_most(widths::CAP.max(fitted))
            .clip(true)
            .resizable(true),
        _ => Column::initial(fitted)
            .at_least(widths::MIN_COL)
            .clip(true)
            .resizable(true),
    }
}

fn jump_id() -> Id {
    Id::unique("board-window-jump")
}

fn lit_id() -> Id {
    Id::unique("board-window-lit")
}

const LIT_FOR: f64 = 1.5;

pub fn jump_to(ctx: &egui::Context, name: &str) {
    ctx.data_mut(|d| d.insert_temp(jump_id(), name.to_string()));
    ctx.request_repaint();
}

fn take_jump(ctx: &egui::Context, rows: &[Row]) -> Option<usize> {
    let name = ctx.data(|d| d.get_temp::<String>(jump_id()))?;
    let at = rows
        .iter()
        .position(|r| !r.name.is_empty() && r.name == name)?;
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        d.remove::<String>(jump_id());
        d.insert_temp(lit_id(), (name, now));
    });
    Some(at)
}

fn lit(ctx: &egui::Context, name: &str) -> f32 {
    let Some((lit, since)) = ctx.data(|d| d.get_temp::<(String, f64)>(lit_id())) else {
        return 0.0;
    };
    let left = 1.0 - (ctx.input(|i| i.time) - since) / LIT_FOR;
    if lit != name || left <= 0.0 {
        return 0.0;
    }
    ctx.request_repaint();
    left.to_f32().unwrap_or_default()
}

fn action_slot(ctx: &egui::Context, actions: &[(Icon, &str)], rows: &[Row]) -> f32 {
    let base: f32 = actions
        .iter()
        .map(|(_, w)| Widths::text(ctx, w, regular(BODY)) + 40.0)
        .sum();
    if rows.iter().any(|r| r.cut.is_some()) {
        let pick = Widths::text(ctx, "Delete", regular(BODY))
            + Widths::text(ctx, "Keep", regular(BODY))
            + Widths::text(ctx, "Later", regular(BODY))
            + 60.0;
        let ask = Widths::text(ctx, "Delete this cut?", regular(BODY))
            + Widths::text(ctx, "Delete for good", regular(BODY))
            + Widths::text(ctx, "Cancel", regular(BODY))
            + 60.0;
        base.max(pick.max(ask))
    } else {
        base
    }
}

pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    TableParts::inset(ui, add)
}

pub fn table(ui: &mut Ui, b: &mut Board, t: Table, rows: Vec<Row>) {
    inset(ui, |ui| {
        ui.spacing_mut().item_spacing = theme::GAP;
        table_in(ui, b, t, rows);
    });
}

fn table_in(ui: &mut Ui, b: &mut Board, t: Table, rows: Vec<Row>) {
    let tok = theme::tokens(ui.ctx());
    if rows.is_empty() {
        ui.label(RichText::new("Nothing queued.").color(tok.faint));
        return;
    }
    let n = shown(b, t.key, t.first).min(rows.len());
    let total = rows.len();
    let mut from = b.pages.get(t.key).copied().unwrap_or(0).min(total - n);
    let armed = b.selected.as_deref() == Some(t.key);
    let sorted_now = b.sorts.contains_key(t.key);
    let mut all = b.sorts.sorted(t.key, rows);
    if sorted_now {
        for r in &mut all {
            r.flags.release = false;
        }
    }
    let jump = take_jump(ui.ctx(), &all);
    if let Some(at) = jump.filter(|at| !(from..from + n).contains(at)) {
        from = at.min(total - n);
        b.pages.insert(t.key.into(), from);
    }
    let paused = |r: &Row| !sorted_now && r.pause != PauseMark::None;
    let mut faded = all.iter().take(from).any(paused);
    let ctx = ui.ctx().clone();
    let (ui_room, slot) = (ui.available_width(), action_slot(&ctx, t.actions, &all));
    let widths = Widths::new(&ctx, &all).fit_all(t.columns, ui_room, slot);
    let rows: Vec<Row> = all.into_iter().skip(from).take(n).collect();
    let top = ui.cursor().top();
    let was = hovered_row(&ctx, t.key);
    let mut now = None;
    let last = t.columns.len() - 1;
    let mut builder = DragRow::sensed(TableParts::builder(ui, t.key), b, &t);
    let mut names = vec![];
    for (i, c) in t.columns.iter().enumerate() {
        builder = builder.column(column(c, widths[i]));
    }
    builder
        .header(HEAD_HIGH, |mut h| {
            for (i, c) in t.columns.iter().enumerate() {
                h.col(|ui| {
                    head_cell(ui);
                    if c.cell == Cell::Number {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let head = prw_ui::controls::button(
                                RichText::new(c.name).font(regular(SMALL)).color(tok.faint),
                            )
                            .frame(false);
                            if ui.add(head).on_hover_text("Queue order").clicked() && armed {
                                b.sorts.off(t.key);
                            }
                        });
                        return;
                    }
                    let side = if c.cell.is_right() {
                        Layout::right_to_left(Align::Center)
                    } else {
                        Layout::left_to_right(Align::Center)
                    };
                    ui.with_layout(side, |ui| {
                        let sorted_here = b
                            .sorts
                            .get(t.key)
                            .filter(|(col, _)| *col == i)
                            .map(|(_, up)| *up);
                        let colour = if sorted_here.is_some() {
                            tok.muted
                        } else {
                            tok.faint
                        };
                        if c.cell.is_centered() {
                            let own = Widths::text(&ctx, c.name, regular(SMALL))
                                + if sorted_here.is_some() {
                                    11.0 + ui.spacing().item_spacing.x
                                } else {
                                    0.0
                                };
                            ui.add_space(((ui.available_width() - own) / 2.0).max(0.0));
                        }
                        let name = prw_ui::controls::button(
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
                            let icon = if up { Icon::ArrowUp } else { Icon::ArrowDown };
                            ui.add(icon.image(11.0).tint(tok.muted));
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
                RowMenu::new_row(&ctx);
                let cells = Cells::new(r, faded);
                let (mut took, mut title_at, mut title_high) = (None, None, closed);
                let gap = ctx.global_style().spacing.item_spacing.y;
                body.row(high, |mut row| {
                    row.set_hovered(open || was == Some(i));
                    for (c, cell) in r.cells.iter().enumerate() {
                        let kind = t.columns[c].cell;
                        let acts = c == last
                            && (r.cut.is_some()
                                || (was == Some(i) && RowMenu::has_action(t.actions, t.act, r)));
                        let room = if c == last { slot } else { 0.0 };
                        row.col(|ui| {
                            RowMenu::tint(ui, r, c == 0);
                            let (left, top) = (ui.max_rect().left(), ui.max_rect().top());
                            if kind == Cell::Title {
                                title_at = Some(left);
                            }
                            let right = ui.max_rect().right();
                            if open && kind == Cell::Title {
                                let words = (ui.available_width() - room).max(0.0);
                                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                                    let wrapped = Layout::top_down(Align::Min);
                                    let own = ui.allocate_ui_with_layout(
                                        vec2(words, 0.0),
                                        wrapped,
                                        |ui| cells.open_title(ui, cell),
                                    );
                                    title_high = title_high.max(own.inner);
                                    if acts {
                                        if let Some(cut) = &r.cut {
                                            RowMenu::cut_actions(ui, b, r, cut);
                                        } else {
                                            RowMenu::actions(ui, b, t.actions, t.act, r);
                                        }
                                    }
                                });
                            } else {
                                let mut draw = |ui: &mut Ui| {
                                    if room == 0.0 {
                                        return cells.show(ui, c, kind, cell);
                                    }
                                    let line = Layout::left_to_right(Align::Center);
                                    let words =
                                        vec2((ui.available_width() - room).max(0.0), closed);
                                    ui.allocate_ui_with_layout(words, line, |ui| {
                                        cells.show(ui, c, kind, cell);
                                    });
                                    if acts {
                                        ui.with_layout(line, |ui| {
                                            if let Some(cut) = &r.cut {
                                                RowMenu::cut_actions(ui, b, r, cut);
                                            } else {
                                                RowMenu::actions(ui, b, t.actions, t.act, r);
                                            }
                                        });
                                    }
                                };
                                if !open {
                                    return draw(ui);
                                }
                                Cells::first_line(ui, closed, draw);
                            }
                            if open && c == last {
                                let area = Rect::from_min_max(
                                    pos2(title_at.unwrap_or(left), top + title_high),
                                    pos2(right, top + 10_000.0),
                                );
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
                        let fill = tok.blue.gamma_multiply(0.25 * glow);
                        ctx.layer_painter(res.layer_id)
                            .rect_filled(res.rect, 0.0, fill);
                    }
                    RowMenu::menu(&res, b, &t, r);
                    DragRow::run(&res, b, &t, &rows, i);
                    let pitch = res.rect.with_max_y(res.rect.max.y + gap);
                    if res
                        .ctx
                        .pointer_hover_pos()
                        .is_some_and(|p| pitch.contains(p))
                    {
                        now = Some(i);
                    }
                    if res.clicked() && armed && !r.flags.fixed {
                        b.opened = (!open).then(|| (t.key.to_string(), r.title.clone()));
                    }
                });
                if let Some(took) = took.map(|h: f32| h.max(closed)) {
                    if (took - high).abs() > 0.5 {
                        ctx.data_mut(|d| d.insert_temp(open_id(t.key, &r.title), took));
                        ctx.request_discard("an open row's height");
                        ctx.request_repaint();
                    }
                }
            }
        });
    crate::pin::note_columns(&ctx, t.key, names);

    TableParts::set_hovered_row(&ctx, t.key, now);
    if total > t.first.min(total) || b.rows.contains_key(t.key) {
        footer(
            ui,
            b,
            t.key,
            Page {
                from,
                count: rows.len(),
                total,
            },
            armed,
        );
    }
    let area = Rect::from_min_max(
        pos2(ui.min_rect().left(), top),
        ui.min_rect().right_bottom(),
    );
    if let Some(first) = Wheel::scroll(ui, b, t.key, area, (from, n, total)) {
        b.pages.insert(t.key.into(), first);
    }
}

pub fn nothing(_: &str, _: &Row) -> Cmd {
    vec![]
}
