use eframe::egui::mutex::Mutex;
use eframe::egui::style::ScrollAnimation;
use eframe::egui::{
    AsIdSalt, Context, Id, IdSalt, IdSaltMap, Memory, Rangef, Rect, Role, ScrollArea, Ui,
    UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::theme;
use std::ops::Range;
use std::sync::Arc;

const SETTLED: f32 = 0.5;
const TALLY: &str = "long_list_tally";

pub struct LongList<'a> {
    key: IdSalt,
    title: &'a str,
    unit: &'a str,
    sticks: bool,
    reveal: Option<usize>,
    known: Option<&'a dyn Fn(usize) -> f32>,
    says: Option<usize>,
}

pub struct Drawn<R> {
    pub rows: Vec<R>,
    pub end: Option<Rect>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub rows: usize,
    pub drawn: usize,
}

#[derive(Clone, Copy, Default)]
struct Tallies {
    pass: u64,
    now: Tally,
}

#[derive(Default)]
struct Kept {
    heights: IdSaltMap<f32>,
    sum: f32,
    measured: f32,
    guess: Option<f32>,
    focus: Option<IdSalt>,
    widget: Option<Id>,
    at_end: Option<bool>,
    top: f32,
}

#[derive(Clone, Copy)]
struct Estimate<'a> {
    guess: f32,
    known: Option<&'a dyn Fn(usize) -> f32>,
    gap: f32,
}

struct Plan<'a> {
    count: usize,
    estimate: Estimate<'a>,
    first: usize,
    below: usize,
    end: f32,
    seen: Rangef,
    focus: Option<usize>,
    unseen_above: usize,
}

#[derive(Clone, Copy)]
struct Span {
    from: usize,
    to: usize,
    grows: bool,
}

#[derive(Clone, Copy)]
struct Spot {
    widget: Id,
    key: IdSalt,
    rect: Rect,
}

struct Walk<'k> {
    kept: &'k mut Kept,
    plan: Plan<'k>,
    list: Id,
    view: Rect,
    gap: f32,
    next: usize,
    shift: f32,
    seen_above: usize,
    spot: Option<Spot>,
    steady: bool,
    at_end: bool,
}

impl<'a> LongList<'a> {
    pub fn new(key: impl AsIdSalt, title: &'a str, unit: &'a str) -> Self {
        LongList {
            key: IdSalt::new(key),
            title,
            unit,
            sticks: false,
            reveal: None,
            known: None,
            says: None,
        }
    }

    #[must_use]
    pub fn sticks(self, sticks: bool) -> Self {
        LongList { sticks, ..self }
    }

    #[must_use]
    pub fn reveal(self, reveal: Option<usize>) -> Self {
        LongList { reveal, ..self }
    }

    #[must_use]
    pub fn known(self, height: &'a dyn Fn(usize) -> f32) -> Self {
        LongList {
            known: Some(height),
            ..self
        }
    }

    #[must_use]
    pub fn says(self, units: usize) -> Self {
        LongList {
            says: Some(units),
            ..self
        }
    }

    pub fn area() -> ScrollArea {
        ScrollArea::vertical().animated(false)
    }

    pub fn tally(ctx: &Context) -> Tally {
        let pass = ctx.cumulative_pass_nr();
        ctx.data(|d| d.get_temp::<Tallies>(Id::unique(TALLY)))
            .filter(|tallies| tallies.pass + 1 == pass)
            .map_or_else(Tally::default, |tallies| tallies.now)
    }

    pub fn show<R>(
        self,
        ui: &mut Ui,
        count: usize,
        key: impl Fn(usize) -> IdSalt,
        mut row: impl FnMut(&mut Ui, usize) -> R,
    ) -> Drawn<R> {
        if count == 0 {
            return Drawn {
                rows: Vec::new(),
                end: None,
            };
        }
        let list = ui.scope_id().with_salt(self.key);
        let kept = ui.data_mut(|d| {
            Arc::clone(
                d.get_temp_mut_or_insert_with(list, || Arc::new(Mutex::new(Kept::default()))),
            )
        });
        let mut kept = kept.lock();
        let scope = ui.scope(|ui| self.rows(ui, list, &mut kept, count, &key, &mut row));
        scope.response.widget_info(|| {
            WidgetInfo::labeled(Role::List, true, self.label(self.says.unwrap_or(count)))
        });
        Self::add(ui.ctx(), count, scope.inner.rows.len());
        scope.inner
    }

    fn label(&self, units: usize) -> String {
        let many = if units == 1 { "" } else { "s" };
        format!("{}, {units} {}{many}", self.title, self.unit)
    }

    fn add(ctx: &Context, rows: usize, drawn: usize) {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| {
            let tallies = d.get_temp_mut_or_default::<Tallies>(Id::unique(TALLY));
            if tallies.pass != pass {
                *tallies = Tallies {
                    pass,
                    now: Tally::default(),
                };
            }
            tallies.now.rows += rows;
            tallies.now.drawn += drawn;
        });
    }

    fn rows<R>(
        &self,
        ui: &mut Ui,
        list: Id,
        kept: &mut Kept,
        count: usize,
        key: &impl Fn(usize) -> IdSalt,
        row: &mut impl FnMut(&mut Ui, usize) -> R,
    ) -> Drawn<R> {
        let view = ui.clip_rect();
        let gap = ui.spacing().item_spacing.y;
        let origin = ui.cursor().top();
        let seen = Rangef::new(view.top() - origin, view.bottom() - origin);
        let estimate = Estimate {
            guess: kept.guess.unwrap_or(theme::ROW),
            known: self.known,
            gap,
        };
        let plan = kept.plan(count, key, seen, estimate);
        let spans = plan.spans(self.reveal);
        let was_at_end = kept.at_end.unwrap_or(self.sticks);
        let stayed_at_end = self.sticks && was_at_end && plan.seen.min >= kept.top - SETTLED;
        let at_end = plan.tail_in_view() || stayed_at_end;
        let mut walk = Walk {
            kept,
            plan,
            list,
            view,
            gap,
            next: 0,
            shift: 0.0,
            seen_above: 0,
            spot: None,
            steady: self.reveal.is_none(),
            at_end,
        };
        let mut rows = Vec::with_capacity(spans.iter().flatten().map(Span::len).sum());
        for span in spans.into_iter().flatten() {
            walk.span(ui, span, key, row, &mut rows);
        }
        let end = walk.end(ui, key);
        walk.settle_focus(ui);
        walk.correct(ui, self.sticks);
        walk.settle_guess();
        walk.kept.at_end = Some(walk.at_end);
        walk.kept.top = walk.plan.seen.min;
        Drawn { rows, end }
    }
}

impl Kept {
    fn mean(&self) -> Option<f32> {
        (self.measured > 0.0).then(|| self.sum / self.measured)
    }

    fn height(&self, at: usize, key: IdSalt, estimate: Estimate<'_>) -> f32 {
        let kept = self.heights.get(&key).copied();
        kept.unwrap_or_else(|| estimate.of(at))
    }

    fn learn(&mut self, key: IdSalt, height: f32) {
        let old = self.heights.insert(key, height);
        self.sum += height - old.unwrap_or(0.0);
        if old.is_none() {
            self.measured += 1.0;
        }
    }

    fn span(
        &self,
        rows: Range<usize>,
        key: &impl Fn(usize) -> IdSalt,
        estimate: Estimate<'_>,
    ) -> f32 {
        rows.map(|at| self.height(at, key(at), estimate)).sum()
    }

    fn plan<'e>(
        &self,
        count: usize,
        key: &impl Fn(usize) -> IdSalt,
        seen: Rangef,
        estimate: Estimate<'e>,
    ) -> Plan<'e> {
        let mut plan = Plan {
            count,
            estimate,
            first: count,
            below: count,
            end: 0.0,
            seen,
            focus: None,
            unseen_above: 0,
        };
        let mut top = 0.0;
        for at in 0..count {
            let key = key(at);
            if self.focus == Some(key) {
                plan.focus = Some(at);
            }
            let kept = self.heights.get(&key).copied();
            let height = kept.unwrap_or_else(|| estimate.of(at));
            if plan.first == count {
                if top + height - estimate.gap > seen.min {
                    plan.first = at;
                } else if kept.is_none() && estimate.known.is_none() {
                    plan.unseen_above += 1;
                }
            }
            if plan.below == count && top >= seen.max {
                plan.below = at;
            }
            top += height;
        }
        plan.end = top - estimate.gap;
        plan
    }
}

impl Estimate<'_> {
    fn of(&self, at: usize) -> f32 {
        self.known
            .map_or(self.guess, |height| height(at) + self.gap)
    }
}

impl Plan<'_> {
    fn spans(&self, reveal: Option<usize>) -> [Option<Span>; 3] {
        let last = self.count - 1;
        let from = self.first.saturating_sub(1).min(last);
        let shown = Span {
            from,
            to: self.below.min(last).max(from),
            grows: true,
        };
        let around = self.focus.map(|at| Span {
            from: at.saturating_sub(1),
            to: (at + 1).min(last),
            grows: false,
        });
        let revealed = reveal.filter(|&at| at <= last).map(|at| Span {
            from: at,
            to: at,
            grows: false,
        });
        let mut spans = [Some(shown), around, revealed];
        spans.sort_by_key(|span| span.map_or(usize::MAX, |span| span.from));
        spans
    }

    fn tail_in_view(&self) -> bool {
        self.end <= self.seen.max + SETTLED
    }
}

impl Span {
    fn len(&self) -> usize {
        self.to + 1 - self.from
    }
}

impl Walk<'_> {
    fn span<R>(
        &mut self,
        ui: &mut Ui,
        span: Span,
        key: &impl Fn(usize) -> IdSalt,
        row: &mut impl FnMut(&mut Ui, usize) -> R,
        rows: &mut Vec<R>,
    ) {
        let from = span.from.max(self.next);
        if from > span.to {
            return;
        }
        let skipped = self.kept.span(self.next..from, key, self.plan.estimate);
        ui.add_space(skipped);
        let mut at = from;
        loop {
            let top = ui.cursor().top();
            rows.push(self.draw(ui, at, key(at), row));
            at += 1;
            let more = at <= span.to || (span.grows && top < self.view.bottom());
            if at == self.plan.count || !more {
                break;
            }
        }
        self.next = at;
    }

    fn draw<R>(
        &mut self,
        ui: &mut Ui,
        at: usize,
        key: IdSalt,
        row: &mut impl FnMut(&mut Ui, usize) -> R,
    ) -> R {
        let top = ui.cursor().top();
        let first_widget = widgets_on_layer(ui);
        let builder = UiBuilder::new().scope_id(self.list.with_salt(key));
        let inner = ui.scope_builder(builder, |ui| row(ui, at)).inner;
        let widgets = first_widget..widgets_on_layer(ui);
        let height = ui.cursor().top() - top;
        if at < self.plan.first {
            self.shift += height - self.kept.height(at, key, self.plan.estimate);
            self.seen_above += usize::from(!self.kept.heights.contains_key(&key));
        }
        self.kept.learn(key, height);
        let rect = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=top + height - self.gap);
        self.look_for_focus(ui, key, rect, widgets);
        inner
    }

    fn look_for_focus(&mut self, ui: &Ui, key: IdSalt, rect: Rect, widgets: Range<usize>) {
        let Some(widget) = ui.memory(Memory::focused) else {
            return;
        };
        let order = ui
            .ctx()
            .viewport(|viewport| viewport.this_pass.widgets.order(widget));
        let inside =
            order.is_some_and(|(layer, at)| layer == ui.layer_id() && widgets.contains(&at));
        if inside {
            self.spot = Some(Spot { widget, key, rect });
        }
    }

    fn end(&mut self, ui: &mut Ui, key: &impl Fn(usize) -> IdSalt) -> Option<Rect> {
        let count = self.plan.count;
        if self.next >= count {
            return None;
        }
        let rest = self.kept.span(self.next..count, key, self.plan.estimate);
        ui.add_space((rest - self.gap).max(0.0));
        let bottom = ui.cursor().top();
        let last = self
            .kept
            .height(count - 1, key(count - 1), self.plan.estimate);
        let top = bottom - last + self.gap;
        Some(Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=bottom))
    }

    fn correct(&self, ui: &Ui, sticks: bool) {
        if self.shift.abs() <= SETTLED || (sticks && self.at_end) {
            return;
        }
        if self.steady {
            ui.scroll_with_delta_animation(Vec2::new(0.0, -self.shift), ScrollAnimation::none());
        }
        ui.ctx()
            .request_discard("a long list learned a height above its view");
    }

    fn settle_guess(&mut self) {
        if self.steady && self.seen_above >= self.plan.unseen_above {
            self.kept.guess = self.kept.mean();
        }
    }

    fn settle_focus(&mut self, ui: &Ui) {
        let now = ui.memory(Memory::focused);
        let spot = self.spot.filter(|spot| Some(spot.widget) == now);
        match (now, spot) {
            (_, Some(spot)) => {
                if self.kept.widget != now && !self.view.contains_rect(spot.rect) {
                    ui.scroll_to_rect_animation(spot.rect, None, ScrollAnimation::none());
                    ui.ctx()
                        .request_discard("a long list scrolls its focused row into view");
                    self.steady = false;
                }
                self.kept.focus = Some(spot.key);
            }
            (Some(_), None) => self.kept.focus = None,
            (None, None) => {}
        }
        self.kept.widget = now;
    }
}

fn widgets_on_layer(ui: &Ui) -> usize {
    let layer = ui.layer_id();
    ui.ctx().viewport(|viewport| {
        viewport
            .this_pass
            .widgets
            .layers()
            .find_map(|(on, widgets)| (*on == layer).then_some(widgets.len()))
            .unwrap_or_default()
    })
}
