use crate::cells::{Cells, ROW_HIGH, TWO_HIGH};
use crate::discuss::Discuss;
use crate::dragrow::DragRow;
use crate::reader::items::Priority;
use crate::reader::parts::PartMark;
use crate::reader::partsrow::PartsRow;
use crate::reader::priorityneeds::Lifter;
use crate::rowmenu::RowMenu;
use crate::rowslot::{Faces, RowOffers, RowSlot};
use crate::run::Cmd;
use crate::wheel::Wheel;
use crate::widths::{ColWidths, Widths};
use crate::Board;
use eframe::egui::{
    self, accesskit::Role, pos2, vec2, Align, CursorIcon, Id, Layout, Rect, RichText, Sense,
    Stroke, Ui, UiBuilder, WidgetInfo,
};
use egui_extras::{Size, TableBuilder};
use num_traits::ToPrimitive;
use prw_ui::icons::Icon;
use prw_ui::tables::TableParts;
use prw_ui::theme::{self, regular, SMALL};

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
    Progress,
    Hash,
    Commit,
    Name,
}

impl Cell {
    pub(crate) fn is_centered(self) -> bool {
        matches!(
            self,
            Cell::Priority | Cell::Size | Cell::Letter | Cell::Pill | Cell::Fixed
        )
    }

    pub(crate) fn is_right(self) -> bool {
        matches!(self, Cell::Number | Cell::Mark | Cell::Cost)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stays {
    Always,
    WithWholeTitle,
    WhileRowFits,
}

#[derive(Clone, Copy)]
pub struct Col<'a> {
    pub name: &'a str,
    pub cell: Cell,
    pub stays: Stays,
}

pub const fn col(name: &str, cell: Cell) -> Col<'_> {
    Col {
        name,
        cell,
        stays: Stays::Always,
    }
}

impl Col<'_> {
    #[must_use]
    pub const fn minor(mut self) -> Self {
        self.stays = Stays::WithWholeTitle;
        self
    }

    pub(crate) const fn spare(mut self) -> Self {
        self.stays = Stays::WhileRowFits;
        self
    }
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
    pub discuss: Option<Discuss>,
    pub picture_url: Option<String>,
    pub cell_hovers: Vec<Option<String>>,
    pub cell_quiet: Vec<bool>,
}

impl Row {
    pub(crate) fn takes_actions(&self) -> bool {
        !self.building && self.cut.is_none()
    }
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
}

impl Table<'_> {
    pub fn striped(ui: &mut Ui, id: impl egui::AsIdSalt) -> TableBuilder<'_> {
        TableParts::striped(ui, id)
    }
}

pub fn hovered_row(ctx: &egui::Context, key: &str) -> Option<usize> {
    TableParts::hovered_row(ctx, key)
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

pub fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    TableParts::inset(ui, add)
}

pub(crate) fn bar_gap() -> f32 {
    (theme::TABLE_ROW_BAR + theme::TABLE_ROW_BAR_GAP - theme::GAP.x / 2.0).max(theme::NO_GAP)
}

pub(crate) fn text_inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    inset(ui, |ui| {
        let left = bar_gap().round().to_i8().unwrap_or_default();
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left,
                ..egui::Margin::ZERO
            })
            .show(ui, add)
            .inner
    })
}

pub(crate) fn no_rows(ui: &mut Ui, words: &str) {
    let faint = theme::tokens(ui.ctx()).faint;
    text_inset(ui, |ui| crate::parts::quiet(ui, words, faint));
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
        return;
    }
    let armed = b.selected.as_deref() == Some(t.key);
    let sorted_now = b.sorts.contains_key(t.key);
    let mut all = b.sorts.sorted(t.key, rows);
    if sorted_now {
        for r in &mut all {
            r.flags.release = false;
        }
    }
    let jump = take_jump(ui.ctx(), &all);
    let paused = |r: &Row| !sorted_now && r.pause != PauseMark::None;
    let mut faded = false;
    let ctx = ui.ctx().clone();
    let ui_room = ui.available_width();
    let widths_calc = Widths::new(&ctx, &all);
    let gap_x = ui.spacing().item_spacing.x;
    let offers = RowOffers::of_all(&t, &all);
    let worded = RowSlot::of(ui, &all, &offers, Faces::Worded);
    let whole = widths_calc.with_whole_title(t.columns, ui_room, worded.width, gap_x);
    let row_slot = if widths_calc.least(t.columns, &whole, worded.width, gap_x) <= ui_room {
        worded
    } else {
        RowSlot::of(ui, &all, &offers, Faces::Icons)
    };
    let kept = widths_calc.drawn(t.columns, ui_room, row_slot.width, gap_x);
    let drawn_cols: Vec<Col<'_>> = kept.iter().map(|&i| t.columns[i]).collect();
    let slot = row_slot.width;
    let mut col_state = ColWidths::load(&ctx, t.key);
    col_state.sync_drawn(&widths_calc, &drawn_cols, &kept, ui_room, slot, gap_x);
    let total_w = col_state.total(gap_x);
    let needs_hscroll = total_w > ui_room + 0.5;
    let table_w = total_w.max(ui_room);
    let sizes: Vec<Size> = col_state.cols.iter().map(|&w| Size::exact(w)).collect();
    let outer_top = ui.cursor().top();
    let outer_left = ui.cursor().left();
    let was = hovered_row(&ctx, t.key);
    let mut now = None;
    let last = drawn_cols.len().saturating_sub(1);
    let mut names = vec![];
    let rows = &all;
    let sense = DragRow::sense(b, &t);
    let title_col = t.columns.iter().position(|c| c.cell == Cell::Title);
    let draw_body = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = theme::NO_GAP;
        ui.set_width(table_w);
        let top = ui.cursor().top();
        let head_left = ui.cursor().left();
        let mut head_rects = Vec::with_capacity(drawn_cols.len());
        TableParts::row_strip(
            ui,
            (t.key, "head"),
            HEAD_HIGH,
            &sizes,
            Some(tok.head),
            |strip| {
                for (d, &full_i) in kept.iter().enumerate() {
                    strip.cell(|ui| {
                        head_rects.push(ui.max_rect());
                        let kept_free = if d == last { slot } else { 0.0 };
                        ui.set_max_width((ui.available_width() - kept_free).max(0.0));
                        t.draw_head_cell(ui, b, &drawn_cols, d, full_i, &mut names);
                    });
                }
            },
        );
        let head_rect = Rect::from_min_size(pos2(head_left, top), vec2(table_w, HEAD_HIGH));
        ui.painter().hline(
            head_rect.x_range(),
            head_rect.bottom() - 0.5,
            Stroke::new(1.0, tok.hair),
        );
        let head = DrawnHead {
            cols: &drawn_cols,
            kept: &kept,
            rects: &head_rects,
            rect: head_rect,
        };
        let resized = t.draw_dividers(ui, &head, &widths_calc, &mut col_state, slot);
        col_state.save(&ctx, t.key);
        if resized {
            ctx.request_repaint();
        }
        let ctx_row = RowDraw {
            rows,
            drawn_cols: &drawn_cols,
            kept: &kept,
            sizes: &sizes,
            was,
            slot: row_slot,
            offers: &offers,
            last,
            title_col,
            table_w,
            ui_room,
            armed,
            sense,
            jump,
            tok,
        };
        for (i, r) in rows.iter().enumerate() {
            faded |= paused(r);
            if t.draw_row(ui, b, i, r, faded, &ctx_row) {
                now = Some(i);
            }
        }
    };
    if needs_hscroll {
        egui::ScrollArea::horizontal()
            .id_salt((t.key, "hscroll"))
            .max_width(ui_room)
            .show(ui, draw_body);
    } else {
        ui.scope(draw_body);
    }
    crate::pin::note_columns(&ctx, t.key, names);

    TableParts::set_hovered_row(&ctx, t.key, now);
    t.finish(ui, b, pos2(outer_left, outer_top), ui_room);
}

struct RowDraw<'a> {
    rows: &'a [Row],
    drawn_cols: &'a [Col<'a>],
    kept: &'a [usize],
    sizes: &'a [Size],
    was: Option<usize>,
    slot: RowSlot,
    offers: &'a [RowOffers<'a>],
    last: usize,
    title_col: Option<usize>,
    table_w: f32,
    ui_room: f32,
    armed: bool,
    sense: Sense,
    jump: Option<usize>,
    tok: &'a theme::Palette,
}

struct DrawnHead<'a> {
    cols: &'a [Col<'a>],
    kept: &'a [usize],
    rects: &'a [Rect],
    rect: Rect,
}

#[derive(Clone, Copy)]
struct RowStrip {
    closed: f32,
    open: bool,
}

impl Table<'_> {
    fn finish(&self, ui: &mut Ui, b: &mut Board, origin: egui::Pos2, ui_room: f32) {
        let area = Rect::from_min_max(origin, pos2(origin.x + ui_room, ui.min_rect().bottom()));
        Wheel::select(ui, b, self.key, area);
    }

    fn draw_row(
        &self,
        ui: &mut Ui,
        b: &mut Board,
        i: usize,
        r: &Row,
        faded: bool,
        d: &RowDraw<'_>,
    ) -> bool {
        let row_gap = ui.spacing().item_spacing.y;
        let ctx = ui.ctx().clone();
        let open = b
            .opened
            .as_ref()
            .is_some_and(|(key, title)| key == self.key && *title == r.title);
        let closed = if r.under.is_empty() {
            ROW_HIGH
        } else {
            TWO_HIGH
        };
        let (_, row_rect) = ui.allocate_space(vec2(d.table_w, closed));
        let clip = ui.clip_rect().expand(ROW_HIGH * 2.0);
        if d.rows.len() > 40
            && !open
            && d.jump != Some(i)
            && (row_rect.max.y < clip.min.y || row_rect.min.y > clip.max.y)
        {
            return false;
        }
        RowMenu::new_row(&ctx);
        let cells = Cells::new(r, faded);
        let row_res = ui.interact(
            row_rect,
            Id::unique(("board-window-row", self.key, i)),
            d.sense,
        );
        ui.scope_builder(UiBuilder::new().max_rect(row_rect), |ui| {
            self.draw_row_strip(ui, b, i, &cells, d, RowStrip { closed, open });
        });
        if d.jump == Some(i) {
            row_res.scroll_to_me(Some(Align::Center));
        }
        let glow = lit(&ctx, &r.name);
        if glow > 0.0 {
            let fill = d.tok.blue.gamma_multiply(0.25 * glow);
            ctx.layer_painter(row_res.layer_id)
                .rect_filled(row_rect, 0.0, fill);
        }
        RowMenu::menu(&row_res, b, self, r);
        DragRow::run(&row_res, b, self, d.rows, i);
        let pitch = row_rect.with_max_y(row_rect.max.y + row_gap);
        let hovered = row_res
            .ctx
            .pointer_hover_pos()
            .is_some_and(|p| pitch.contains(p));
        if row_res.clicked() && d.armed && !r.flags.fixed {
            b.opened = (!open).then(|| (self.key.to_string(), r.title.clone()));
        }
        if open {
            let title_text = d
                .title_col
                .and_then(|c| r.cells.get(c))
                .map_or(r.title.as_str(), String::as_str);
            let words = DrawerWords {
                title: title_text,
                left_out: self.left_out(r, d.kept),
            };
            draw_drawer(ui, b, &cells, &words, d.ui_room, d.tok);
        }
        hovered
    }

    fn left_out(&self, r: &Row, kept: &[usize]) -> String {
        self.columns
            .iter()
            .enumerate()
            .filter(|(i, _)| !kept.contains(i))
            .filter_map(|(i, c)| Some((c.name, r.cells.get(i).filter(|w| !w.is_empty())?)))
            .map(|(name, words)| format!("{name}: {words}"))
            .collect::<Vec<_>>()
            .join(" \u{b7} ")
    }

    fn draw_row_strip(
        &self,
        ui: &mut Ui,
        b: &mut Board,
        i: usize,
        cells: &Cells<'_>,
        d: &RowDraw<'_>,
        strip: RowStrip,
    ) {
        let r = &d.rows[i];
        let tint = if strip.open || d.was == Some(i) {
            Some(ui.visuals().widgets.hovered.bg_fill)
        } else if i % 2 == 1 {
            Some(ui.visuals().faint_bg_color)
        } else {
            None
        };
        TableParts::row_strip(
            ui,
            (self.key, "row", i),
            strip.closed,
            d.sizes,
            tint,
            |strip| {
                for (col_idx, &full_c) in d.kept.iter().enumerate() {
                    let cell = r.cells.get(full_c).map_or("", String::as_str);
                    let kind = d.drawn_cols[col_idx].cell;
                    let slot = if col_idx == d.last { d.slot.width } else { 0.0 };
                    let pad_right = Self::pad_right_after(d.drawn_cols, col_idx);
                    strip.cell(|ui| {
                        RowMenu::tint(ui, r, col_idx == 0);
                        if col_idx == 0 {
                            ui.add_space(TableParts::bar_gap(ui));
                        }
                        let whole = ui.available_rect_before_wrap();
                        let (words, buttons) =
                            whole.split_left_right_at_x((whole.right() - slot).max(whole.left()));
                        ui.scope_builder(UiBuilder::new().max_rect(words), |ui| {
                            cells.show(ui, full_c, kind, cell, pad_right);
                        });
                        if slot > 0.0 {
                            Self::draw_buttons(ui, b, i, buttons, d);
                        }
                    });
                }
            },
        );
    }

    fn draw_buttons(ui: &mut Ui, b: &mut Board, i: usize, slot: Rect, d: &RowDraw<'_>) {
        let (r, offers, faces) = (&d.rows[i], &d.offers[i], d.slot.faces);
        let own = offers.width(ui, r, faces);
        let at = slot.with_min_x((slot.right() - own).max(slot.left()));
        let line = Layout::left_to_right(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(at).layout(line), |ui| {
            let Some(cut) = &r.cut else {
                RowMenu::discuss_actions(ui, b, r, faces);
                if d.was == Some(i) {
                    offers.show(ui, b, r, faces);
                }
                return;
            };
            RowMenu::cut_actions(ui, b, r, cut);
            if b.confirm_cut.as_deref() != Some(cut.id.as_str()) {
                RowMenu::discuss_actions(ui, b, r, faces);
            }
        });
    }

    pub(crate) fn pad_right_after(cols: &[Col<'_>], i: usize) -> bool {
        cols[i].cell.is_right()
            && cols
                .get(i + 1)
                .is_some_and(|n| !n.cell.is_right() && !n.cell.is_centered())
    }

    fn draw_head_cell(
        &self,
        ui: &mut Ui,
        b: &mut Board,
        drawn_cols: &[Col<'_>],
        drawn_i: usize,
        full_i: usize,
        names: &mut Vec<(String, Rect)>,
    ) {
        let armed = b.selected.as_deref() == Some(self.key);
        let ctx = ui.ctx().clone();
        let tok = theme::tokens(&ctx);
        let c = &drawn_cols[drawn_i];
        if drawn_i == 0 {
            ui.add_space(TableParts::bar_gap(ui));
        }
        let pad_right = Self::pad_right_after(drawn_cols, drawn_i);
        if c.cell == Cell::Number {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pad_right {
                    ui.add_space(theme::SECTION_GAP);
                }
                let head = prw_ui::controls::button(
                    RichText::new(c.name).font(regular(SMALL)).color(tok.faint),
                )
                .frame(false);
                if ui.add(head).on_hover_text("Queue order").clicked() && armed {
                    b.sorts.off(self.key);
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
            if c.cell.is_right() && pad_right {
                ui.add_space(theme::SECTION_GAP);
            }
            let sorted_here = b
                .sorts
                .get(self.key)
                .filter(|(col, _)| *col == full_i)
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
                ui.add_space(Cells::center_pad(ui, own));
            }
            let name =
                prw_ui::controls::button(RichText::new(c.name).font(regular(SMALL)).color(colour))
                    .frame(false);
            let name = ui.add(name);
            names.push((c.name.to_string(), name.rect));
            if name
                .on_hover_text(format!("Sort by {}", c.name.to_lowercase()))
                .clicked()
                && armed
            {
                b.sorts.click(self.key, full_i);
            }
            if let Some(up) = sorted_here {
                let icon = if up { Icon::ArrowUp } else { Icon::ArrowDown };
                ui.add(icon.image(11.0).tint(tok.muted));
            }
        });
    }

    fn draw_dividers(
        &self,
        ui: &mut Ui,
        head: &DrawnHead<'_>,
        widths_calc: &Widths<'_>,
        col_state: &mut ColWidths,
        slot: f32,
    ) -> bool {
        let tok = theme::tokens(ui.ctx());
        let last = head.cols.len().saturating_sub(1);
        let mut resized = false;
        for i in 0..last {
            let Some((left_col, right_col)) = head.rects.get(i).zip(head.rects.get(i + 1)) else {
                continue;
            };
            let x = left_col.right().midpoint(right_col.left());
            let hit = Rect::from_x_y_ranges((x - 4.0)..=(x + 4.0), head.rect.y_range());
            let id = Id::unique(("board-window-col-resize", self.key, i));
            let res = ui
                .interact(hit, id, Sense::click_and_drag())
                .on_hover_cursor(CursorIcon::ResizeHorizontal);
            let label = format!("Resize {}", head.cols[i].name);
            res.widget_info(|| WidgetInfo::labeled(Role::Splitter, true, &label));
            let active = res.hovered() || res.dragged();
            if active {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            let (stroke_w, colour) = if active {
                (1.5, tok.blue)
            } else {
                (1.0, tok.hair)
            };
            ui.painter().vline(
                x,
                (head.rect.top() + 3.0)..=(head.rect.bottom() - 3.0),
                Stroke::new(stroke_w, colour),
            );
            if res.double_clicked() {
                let mut target = widths_calc.auto_fit(&head.cols[i], head.kept[i], i == last, slot);
                if i == 0 {
                    target += bar_gap();
                }
                if Self::pad_right_after(head.cols, i) {
                    target += theme::SECTION_GAP;
                }
                resized |= col_state.auto_fit(i, target, head.cols);
            } else if res.dragged() {
                let delta = res.drag_delta().x;
                if delta != 0.0 {
                    resized |= col_state.drag(i, delta, head.cols);
                }
            }
        }
        resized
    }
}

pub(crate) struct DrawerWords<'a> {
    pub title: &'a str,
    pub left_out: String,
}

fn draw_drawer(
    ui: &mut Ui,
    b: &mut Board,
    cells: &Cells<'_>,
    words: &DrawerWords<'_>,
    room: f32,
    tok: &theme::Palette,
) {
    let inner_w = (room - 2.0 * f32::from(theme::CARD_PAD_X)).max(0.0);
    let top = ui.cursor().min;
    let clip = ui
        .clip_rect()
        .intersect(Rect::from_min_max(top, pos2(top.x + room, f32::INFINITY)));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                top,
                vec2(room, ui.available_height().max(0.0)),
            ))
            .layout(*ui.layout()),
    );
    child.set_clip_rect(clip);
    egui::Frame::new()
        .fill(tok.head)
        .inner_margin(theme::CARD_PAD)
        .show(&mut child, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.spacing_mut().item_spacing.y = 4.0;
            cells.open_drawer(ui, words, b);
        });
    let high = child.min_rect().height();
    ui.advance_cursor_after_rect(Rect::from_min_size(top, vec2(room, high)));
}

pub fn nothing(_: &str, _: &Row) -> Cmd {
    vec![]
}
