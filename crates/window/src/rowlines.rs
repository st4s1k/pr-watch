use crate::lastread::{fit_my_row, HoverTarget, LastRead, LastReadUi, MyRowFit, MyRowWidths};
use crate::myprs::{Card, CardUi};
use crate::rowroom::RowRoom;
use eframe::egui::{self, Color32, Galley, Pos2, Rect, Ui};
use prw_ui::controls;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;
use std::sync::Arc;

const BETWEEN: &str = " · ";

pub struct RowStand<'a> {
    pub words: &'a str,
    pub colour: Color32,
    pub spins: bool,
}

impl RowStand<'_> {
    fn full(&self, ui: &Ui) -> Arc<Galley> {
        ui.painter().layout_no_wrap(
            self.words.to_string(),
            theme::semibold(theme::BODY),
            self.colour,
        )
    }

    fn spin_width(&self) -> f32 {
        if self.spins {
            theme::SPINNER_SMALL + theme::SMALL_GAP
        } else {
            0.0
        }
    }

    fn spin(&self, ui: &Ui, left: f32, cy: f32) {
        let centre = Pos2::new(left + theme::SPINNER_SMALL / 2.0, cy);
        let rect = Rect::from_center_size(centre, egui::Vec2::splat(theme::SPINNER_SMALL));
        Spin::paint(ui, rect, self.colour);
    }
}

pub struct RowDrawn {
    pub link_hovered: bool,
    pub title_cut: bool,
    pub stand_rect: Option<Rect>,
    pub stand_cut: bool,
}

pub struct RowLines<'a> {
    pub card: &'a Card,
    pub stand: RowStand<'a>,
    pub left: f32,
    pub right: f32,
    pub cy: f32,
    pub in_group: bool,
}

impl RowLines<'_> {
    pub fn number_width(ui: &Ui, card: &Card) -> f32 {
        Self::body_width(ui, &card.link_words())
    }

    pub fn fits_wide(room: f32, num_w: f32) -> bool {
        (room - num_w - theme::SMALL_GAP) / 2.0 >= theme::PR_TITLE_MIN
    }

    pub fn wide(&self, ui: &mut Ui, num_w: f32) -> RowDrawn {
        let t = theme::tokens(ui.ctx());
        let link_hovered = self
            .number(ui, &self.card.link_words(), self.left, self.cy)
            .0;
        let text_left = self.left + num_w + theme::SMALL_GAP;
        let calls_full = self.calls(ui);
        let state_full = self.stand.full(ui);
        let calls_w = calls_full.as_ref().map_or(0.0, |full| full.size().x);
        let state_w = state_full.size().x;
        let spin_w = self.stand.spin_width();
        let active_lr = self.active_last_read();
        let wide_fit = active_lr.map(|lr| {
            self.fit_for(
                ui,
                lr,
                &FitSlots {
                    room: (self.right - text_left).max(0.0),
                    calls: calls_w,
                    state: state_w,
                    spin: spin_w,
                    link: 0.0,
                },
            )
        });
        let split = RowRoom {
            left: text_left,
            right: self.right,
            calls: wide_fit.map_or(calls_w, |fit| fit.calls_room),
            state: wide_fit.map_or(state_w, |fit| fit.state_room),
            spin: wide_fit.map_or(spin_w, |fit| if fit.show_spin { spin_w } else { 0.0 }),
        }
        .split();

        if let Some(full) = calls_full.filter(|_| split.calls.span() > 0.0) {
            let galley = Self::cut_to(ui, full, t.amber, split.calls.span());
            let x = split.calls.max - galley.size().x;
            Self::paint(ui, galley, x, self.cy, t.amber);
        }

        let (stand_rect, stand_cut) = if split.state.span() > 0.0 {
            let galley = Self::cut_to(ui, state_full, self.stand.colour, split.state.span());
            let cut = galley.elided;
            let size = galley.size();
            let x = split.state.max - size.x;
            Self::paint(ui, galley, x, self.cy, self.stand.colour);
            if self.stand.spins {
                self.stand.spin(ui, x - spin_w, self.cy);
            }
            (
                Some(Rect::from_min_size(
                    Pos2::new(x, self.cy - size.y / 2.0),
                    size,
                )),
                cut,
            )
        } else {
            (None, !self.stand.words.is_empty())
        };

        let room = split.title.span();
        let half = theme::ROW / 2.0;
        let title_cut = if room > 0.0 {
            let cut = self.title(ui, text_left, self.cy - half, room);
            let age_fit = active_lr.map(|lr| {
                (
                    lr,
                    self.fit_for(
                        ui,
                        lr,
                        &FitSlots {
                            room,
                            calls: 0.0,
                            state: 0.0,
                            spin: 0.0,
                            link: 0.0,
                        },
                    ),
                )
            });
            self.meta(ui, text_left, self.cy + half, room, age_fit);
            cut
        } else {
            true
        };
        RowDrawn {
            link_hovered,
            title_cut,
            stand_rect,
            stand_cut,
        }
    }

    pub fn narrow(&self, ui: &mut Ui) -> RowDrawn {
        if let Some(lr) = self.active_last_read() {
            return self.narrow_with_age(ui, lr);
        }
        let t = theme::tokens(ui.ctx());
        let half = theme::ROW / 2.0;
        let room = (self.right - self.left).max(0.0);
        let title_cut = self.title(ui, self.left, self.cy - half, room);

        let mut run = Run {
            start: self.left,
            x: self.left,
            right: self.right,
            cy: self.cy + half,
        };
        if let Some(full) = self.calls(ui) {
            run.put(ui, full, t.amber);
        }
        let (stand_rect, stand_cut) = if (!self.stand.words.is_empty() || self.stand.spins)
            && run.part(ui, self.stand.spin_width())
        {
            if self.stand.spins {
                self.stand.spin(ui, run.x, run.cy);
                run.x += self.stand.spin_width();
            }
            let (rect, cut) = run.put(ui, self.stand.full(ui), self.stand.colour);
            (Some(rect), cut)
        } else {
            (None, !self.stand.words.is_empty())
        };
        let mut link_hovered = false;
        let link = [self.card.link_words(), self.card.number_words()]
            .into_iter()
            .find(|words| run.fits(ui, Self::body_width(ui, words)));
        if let Some(words) = link.filter(|_| run.part(ui, 0.0)) {
            let (hovered, end) = self.number(ui, &words, run.x, run.cy);
            link_hovered = hovered;
            run.x = end;
        }
        if run.part(ui, 0.0) {
            self.meta(ui, run.x, run.cy, run.room(), None);
        }
        RowDrawn {
            link_hovered,
            title_cut,
            stand_rect,
            stand_cut,
        }
    }

    fn fit_for(&self, ui: &Ui, lr: &LastRead, slots: &FitSlots) -> MyRowFit {
        let parts = self.card.second_parts(self.in_group);
        let part_widths: Vec<f32> = parts.iter().map(|p| Self::body_width(ui, p)).collect();
        fit_my_row(&MyRowWidths {
            room: slots.room,
            dot: Self::body_width(ui, BETWEEN),
            calls: slots.calls,
            state: slots.state,
            spin: slots.spin,
            link: slots.link,
            parts: &part_widths,
            long_age: Self::body_width(ui, &lr.long()),
            short_age: Self::body_width(ui, &lr.short()),
        })
    }

    fn active_last_read(&self) -> Option<&LastRead> {
        self.card.last_read.as_ref().filter(|lr| lr.active())
    }

    fn body_width(ui: &Ui, text: &str) -> f32 {
        ui.painter()
            .layout_no_wrap(
                text.to_string(),
                theme::regular(theme::BODY),
                Color32::TRANSPARENT,
            )
            .size()
            .x
    }

    fn narrow_with_age(&self, ui: &mut Ui, lr: &LastRead) -> RowDrawn {
        let t = theme::tokens(ui.ctx());
        let half = theme::ROW / 2.0;
        let room = (self.right - self.left).max(0.0);
        let cy = self.cy + half;
        let title_cut = self.title(ui, self.left, self.cy - half, room);

        let calls_full = self.calls(ui);
        let state_full = self.stand.full(ui);
        let has_state = !self.stand.words.is_empty() || self.stand.spins;
        let mut slots = FitSlots {
            room,
            calls: calls_full.as_ref().map_or(0.0, |c| c.size().x),
            state: if has_state { state_full.size().x } else { 0.0 },
            spin: if has_state {
                self.stand.spin_width()
            } else {
                0.0
            },
            link: Self::number_width(ui, self.card),
        };
        let mut link = self.card.link_words();
        let mut fit = self.fit_for(ui, lr, &slots);
        let least = slots.link + Self::body_width(ui, BETWEEN) + Self::body_width(ui, &lr.short());
        if fit.calls_room < slots.calls || fit.state_room < slots.state || least > room {
            link = self.card.number_words();
            slots.link = Self::body_width(ui, &link);
            fit = self.fit_for(ui, lr, &slots);
        }

        let mut x = self.left;
        let put_sep = |ui: &Ui, x: &mut f32| {
            if *x > self.left {
                let dot = ui.painter().layout_no_wrap(
                    BETWEEN.to_string(),
                    theme::regular(theme::BODY),
                    t.muted,
                );
                let width = dot.size().x;
                Self::paint(ui, dot, *x, cy, t.muted);
                *x += width;
            }
        };

        if let Some(full) = calls_full.filter(|_| fit.calls_room > 0.0) {
            let galley = Self::cut_to(ui, full, t.amber, fit.calls_room);
            let width = galley.size().x;
            if width <= fit.calls_room + theme::KIT_STROKE {
                Self::paint(ui, galley, x, cy, t.amber);
                x += width;
            }
        }
        let state_galley = (!self.stand.words.is_empty() && fit.state_room > 0.0)
            .then(|| Self::cut_to(ui, state_full, self.stand.colour, fit.state_room))
            .filter(|galley| galley.size().x <= fit.state_room + theme::KIT_STROKE);
        let (stand_rect, stand_cut) = if let Some(galley) = state_galley {
            put_sep(ui, &mut x);
            if fit.show_spin {
                self.stand.spin(ui, x, cy);
                x += self.stand.spin_width();
            }
            let cut = galley.elided;
            let size = galley.size();
            let rect = Rect::from_min_size(Pos2::new(x, cy - size.y / 2.0), size);
            Self::paint(ui, galley, x, cy, self.stand.colour);
            x += size.x;
            (Some(rect), cut)
        } else if fit.show_spin && self.stand.words.is_empty() {
            put_sep(ui, &mut x);
            self.stand.spin(ui, x, cy);
            x += self.stand.spin_width();
            (None, false)
        } else {
            (None, !self.stand.words.is_empty())
        };
        put_sep(ui, &mut x);
        let (link_hovered, end) = self.number(ui, &link, x, cy);
        x = end;
        put_sep(ui, &mut x);
        let meta_room = (self.right - x).max(0.0);
        self.meta(ui, x, cy, meta_room, Some((lr, fit)));

        RowDrawn {
            link_hovered,
            title_cut,
            stand_rect,
            stand_cut,
        }
    }

    fn calls(&self, ui: &Ui) -> Option<Arc<Galley>> {
        let t = theme::tokens(ui.ctx());
        self.card.calls_words().map(|calls| {
            ui.painter()
                .layout_no_wrap(calls, theme::semibold(theme::BODY), t.amber)
        })
    }

    fn cut_to(ui: &Ui, full: Arc<Galley>, colour: Color32, room: f32) -> Arc<Galley> {
        if full.size().x <= room + theme::KIT_STROKE {
            return full;
        }
        let font = theme::semibold(theme::BODY);
        widgets::truncated(ui, full.text(), font, colour, room)
    }

    fn paint(ui: &Ui, galley: Arc<Galley>, x: f32, cy: f32, colour: Color32) {
        ui.painter()
            .galley(Pos2::new(x, cy - galley.size().y / 2.0), galley, colour);
    }

    fn number(&self, ui: &mut Ui, words: &str, left: f32, cy: f32) -> (bool, f32) {
        let t = theme::tokens(ui.ctx());
        let galley =
            ui.painter()
                .layout_no_wrap(words.to_owned(), theme::regular(theme::BODY), t.blue);
        let rect = Rect::from_min_size(Pos2::new(left, cy - galley.size().y / 2.0), galley.size());
        if self.card.url.is_empty() {
            ui.painter().galley(rect.min, galley, t.blue);
            return (false, rect.right());
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .id_salt(("pr-link", &self.card.key)),
        );
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        controls::web_link(&mut child, words, &self.card.url);
        (child.ui_contains_pointer(), rect.right())
    }

    fn title(&self, ui: &Ui, left: f32, cy: f32, room: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let font = theme::semibold(theme::BODY);
        let title = widgets::truncated(ui, &self.card.title, font, t.text, room);
        let cut = title.elided;
        Self::paint(ui, title, left, cy, t.text);
        cut
    }

    fn meta(
        &self,
        ui: &mut Ui,
        left: f32,
        cy: f32,
        room: f32,
        age_fit: Option<(&LastRead, MyRowFit)>,
    ) {
        let t = theme::tokens(ui.ctx());
        let Some((lr, fit)) = age_fit else {
            let words = widgets::truncated(
                ui,
                self.card.second_line(self.in_group),
                theme::regular(theme::BODY),
                t.muted,
                room,
            );
            Self::paint(ui, words, left, cy, t.muted);
            return;
        };
        let mut x = left;
        let parts = self.card.second_parts(self.in_group);
        let prefix = parts[..fit.kept_parts.min(parts.len())].join(BETWEEN);
        if !prefix.is_empty() {
            let text = format!("{prefix}{BETWEEN}");
            let galley = ui
                .painter()
                .layout_no_wrap(text, theme::regular(theme::BODY), t.muted);
            let width = galley.size().x;
            Self::paint(ui, galley, x, cy, t.muted);
            x += width;
        }
        let age_words = lr.text(fit.form);
        let age_galley = widgets::truncated(
            ui,
            age_words.clone(),
            theme::regular(theme::BODY),
            t.muted,
            (left + room - x).max(0.0),
        );
        let size = age_galley.size();
        let mut rect = Rect::from_min_size(Pos2::new(x, cy - size.y / 2.0), size);
        rect.max.x = rect.max.x.min(left + room);
        Self::paint(ui, age_galley, x, cy, t.muted);
        lr.paint_hover(
            ui,
            &HoverTarget {
                rect,
                words: &age_words,
                repo: &self.card.repo,
                kind: "my-last-read",
                key: &self.card.key,
            },
        );
    }
}

struct FitSlots {
    room: f32,
    calls: f32,
    state: f32,
    spin: f32,
    link: f32,
}

struct Run {
    start: f32,
    x: f32,
    right: f32,
    cy: f32,
}

impl Run {
    fn room(&self) -> f32 {
        (self.right - self.x).max(0.0)
    }

    fn between(&self, ui: &Ui) -> Option<Arc<Galley>> {
        let t = theme::tokens(ui.ctx());
        (self.x > self.start).then(|| {
            ui.painter()
                .layout_no_wrap(BETWEEN.to_string(), theme::regular(theme::BODY), t.muted)
        })
    }

    fn fits(&self, ui: &Ui, width: f32) -> bool {
        let lead = self.between(ui).map_or(0.0, |dot| dot.size().x);
        lead + width <= self.room()
    }

    fn part(&mut self, ui: &Ui, ahead: f32) -> bool {
        if !self.fits(ui, ahead + theme::BODY) {
            return false;
        }
        if let Some(dot) = self.between(ui) {
            let t = theme::tokens(ui.ctx());
            let width = dot.size().x;
            RowLines::paint(ui, dot, self.x, self.cy, t.muted);
            self.x += width;
        }
        true
    }

    fn put(&mut self, ui: &Ui, full: Arc<Galley>, colour: Color32) -> (Rect, bool) {
        let galley = RowLines::cut_to(ui, full, colour, self.room());
        let cut = galley.elided;
        let size = galley.size();
        let rect = Rect::from_min_size(Pos2::new(self.x, self.cy - size.y / 2.0), size);
        RowLines::paint(ui, galley, self.x, self.cy, colour);
        self.x += size.x;
        (rect, cut)
    }
}
