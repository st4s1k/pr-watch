use crate::lastread::{
    fit_my_row, AgeForm, HoverTarget, KeptAge, LastRead, LastReadUi, MyRowFit, MyRowWidths,
};
use crate::myprs::{Card, CardUi};
use crate::rowroom::RowRoom;
use crate::rowtext::{RowLink, RowSpot};
use eframe::egui::{self, Color32, Galley, Pos2, Rect, Ui};
use prw_ui::spin::Spin;
use prw_ui::splitrow::SplitRow;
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
    fn number_width(ui: &Ui, card: &Card) -> f32 {
        SplitRow::label_w(ui, card.link_words())
    }

    pub fn fits_wide(room: f32) -> bool {
        room / 2.0 >= theme::PR_TITLE_MIN
    }

    pub fn wide(&self, ui: &mut Ui) -> RowDrawn {
        let t = theme::tokens(ui.ctx());
        let calls_full = self.calls(ui);
        let state_full = self.stand.full(ui);
        let calls_w = calls_full.as_ref().map_or(0.0, |full| full.size().x);
        let state_w = state_full.size().x;
        let spin_w = self.stand.spin_width();
        let split = RowRoom {
            left: self.left,
            right: self.right,
            calls: calls_w,
            state: state_w,
            spin: spin_w,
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
        let (title_cut, link_hovered) = if room > 0.0 {
            let cut = self.title(ui, self.left, self.cy - half, room);
            let cy2 = self.cy + half;
            let facts = RowFacts::of(self.card, self.in_group);
            let mut link = self.card.link_words();
            let mut slots = FitSlots {
                room,
                link: SplitRow::label_w(ui, link.as_str()),
                ..FitSlots::default()
            };
            let mut fit = facts.fit(ui, &slots);
            if slots.link + facts.least_age(ui) > room {
                link = self.card.number_words();
                slots.link = SplitRow::label_w(ui, link.as_str());
                fit = facts.fit(ui, &slots);
            }
            let (hovered, mut x) = self.number_within(ui, link, self.left, cy2, room);
            if fit.kept_facts > 0 || facts.age.is_some() {
                let dot = ui.painter().layout_no_wrap(
                    BETWEEN.to_string(),
                    theme::regular(theme::BODY),
                    t.muted,
                );
                let dot_w = dot.size().x;
                if x + dot_w < self.left + room {
                    Self::paint(ui, dot, x, cy2, t.muted);
                    x += dot_w;
                    let left_room = (self.left + room - x).max(0.0);
                    self.facts(ui, Pos2::new(x, cy2), left_room, &facts, fit);
                }
            }
            (cut, hovered)
        } else {
            (true, false)
        };
        RowDrawn {
            link_hovered,
            title_cut,
            stand_rect,
            stand_cut,
        }
    }

    pub fn narrow(&self, ui: &mut Ui) -> RowDrawn {
        let t = theme::tokens(ui.ctx());
        let half = theme::ROW / 2.0;
        let room = (self.right - self.left).max(0.0);
        let cy = self.cy + half;
        let title_cut = self.title(ui, self.left, self.cy - half, room);

        let facts = RowFacts::of(self.card, self.in_group);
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
        let mut fit = facts.fit(ui, &slots);
        let least = slots.link + facts.least_age(ui);
        if fit.calls_room < slots.calls || fit.state_room < slots.state || least > room {
            link = self.card.number_words();
            slots.link = SplitRow::label_w(ui, link.as_str());
            fit = facts.fit(ui, &slots);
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
        let (link_hovered, end) = self.number(ui, link, x, cy);
        x = end;
        if fit.kept_facts > 0 || facts.age.is_some() {
            put_sep(ui, &mut x);
            let room = (self.right - x).max(0.0);
            self.facts(ui, Pos2::new(x, cy), room, &facts, fit);
        }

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

    fn number(&self, ui: &mut Ui, words: String, left: f32, cy: f32) -> (bool, f32) {
        self.number_within(ui, words, left, cy, f32::INFINITY)
    }

    fn number_within(
        &self,
        ui: &mut Ui,
        words: String,
        left: f32,
        cy: f32,
        max_width: f32,
    ) -> (bool, f32) {
        let rect = RowLink::show_words_within(
            ui,
            words,
            &self.card.url,
            RowSpot { left, cy },
            max_width,
            ("pr-link", &self.card.key),
        );
        (
            !self.card.url.is_empty() && ui.rect_contains_pointer(rect),
            rect.right(),
        )
    }

    fn title(&self, ui: &Ui, left: f32, cy: f32, room: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let font = theme::semibold(theme::BODY);
        let title = widgets::truncated(ui, &self.card.title, font, t.text, room);
        let cut = title.elided;
        Self::paint(ui, title, left, cy, t.text);
        cut
    }

    fn facts(&self, ui: &mut Ui, spot: Pos2, room: f32, facts: &RowFacts<'_>, fit: MyRowFit) {
        let t = theme::tokens(ui.ctx());
        let mut kept = facts.first(fit.kept_facts);
        if !kept.is_empty() && facts.age.is_some() {
            kept.push_str(BETWEEN);
        }
        let font = theme::regular(theme::BODY);
        if let Some(RowAge::Own(age)) = facts.age {
            kept.push_str(age);
            let line = widgets::truncated(ui, kept, font, t.muted, room);
            Self::paint(ui, line, spot.x, spot.y, t.muted);
            return;
        }
        let kept = ui.painter().layout_no_wrap(kept, font.clone(), t.muted);
        let left = spot.x + kept.size().x;
        Self::paint(ui, kept, spot.x, spot.y, t.muted);
        let Some(RowAge::Read(read)) = facts.age else {
            return;
        };
        let right = spot.x + room;
        let words = read.text(fit.form);
        let galley = widgets::truncated(ui, words.clone(), font, t.muted, right - left);
        let size = galley.size();
        let mut rect = Rect::from_min_size(Pos2::new(left, spot.y - size.y / 2.0), size);
        rect.max.x = rect.max.x.min(right);
        Self::paint(ui, galley, left, spot.y, t.muted);
        read.paint_hover(
            ui,
            &HoverTarget {
                rect,
                words: &words,
                repo: &self.card.repo,
                kind: "my-last-read",
                key: &self.card.key,
            },
        );
    }
}

enum RowAge<'a> {
    Read(&'a LastRead),
    Own(&'a str),
}

impl RowAge<'_> {
    fn text(&self, form: AgeForm) -> String {
        match self {
            Self::Read(read) => read.text(form),
            Self::Own(age) => (*age).to_string(),
        }
    }

    fn widths(&self, ui: &Ui) -> KeptAge {
        let long = SplitRow::label_w(ui, self.text(AgeForm::Long));
        let short = match self {
            Self::Read(read) => SplitRow::label_w(ui, read.short()),
            Self::Own(_) => long,
        };
        KeptAge { long, short }
    }
}

struct RowFacts<'a> {
    words: Vec<String>,
    age: Option<RowAge<'a>>,
}

impl<'a> RowFacts<'a> {
    fn of(card: &'a Card, in_group: bool) -> Self {
        let mut words = card.facts(in_group);
        let own = card.age_words();
        let read = card.last_read.as_ref().filter(|read| read.active());
        let age = if let Some(read) = read {
            words.extend(own.map(String::from));
            Some(RowAge::Read(read))
        } else {
            own.map(RowAge::Own)
        };
        Self { words, age }
    }

    fn first(&self, kept: usize) -> String {
        self.words[..kept].join(BETWEEN)
    }

    fn fit(&self, ui: &Ui, slots: &FitSlots) -> MyRowFit {
        fit_my_row(&MyRowWidths {
            room: slots.room,
            dot: SplitRow::label_w(ui, BETWEEN),
            calls: slots.calls,
            state: slots.state,
            spin: slots.spin,
            link: slots.link,
            facts: self.words.len(),
            facts_width: &|kept| SplitRow::label_w(ui, self.first(kept)),
            age: self.age.as_ref().map(|age| age.widths(ui)),
        })
    }

    fn least_age(&self, ui: &Ui) -> f32 {
        self.age.as_ref().map_or(0.0, |age| {
            SplitRow::label_w(ui, BETWEEN) + SplitRow::label_w(ui, age.text(AgeForm::Short))
        })
    }
}

#[derive(Default)]
struct FitSlots {
    room: f32,
    calls: f32,
    state: f32,
    spin: f32,
    link: f32,
}
