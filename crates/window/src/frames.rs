use std::time::{Duration, Instant};

use prw_core::budget::Budget;
use prw_core::started::Started;
use prw_types::clock;

const SLOW: Duration = Duration::from_millis(16);

const SPAN: &str = "window.frame";

#[derive(Clone, Copy)]
pub struct Step {
    pub name: &'static str,
    pub took: Duration,
}

#[derive(Default)]
pub struct Frames {
    began: Option<Instant>,
    lapped: Option<Instant>,
    logic: Duration,
    slowest: Option<Step>,
    pane: Option<Step>,
}

impl Frames {
    pub fn begin(&mut self) {
        *self = Self::default();
        self.resume();
    }

    pub fn resume(&mut self) {
        let now = clock::begin();
        self.began = Some(now);
        self.lapped = Some(now);
    }

    pub fn step(&mut self, name: &'static str) {
        let Some(lapped) = self.lapped.replace(clock::begin()) else {
            return;
        };
        let took = lapped.elapsed();
        if self.slowest.is_none_or(|slowest| took > slowest.took) {
            self.slowest = Some(Step { name, took });
        }
    }

    pub fn pane(&mut self, step: Step) {
        if self.pane.is_none_or(|slowest| step.took > slowest.took) {
            self.pane = Some(step);
        }
    }

    pub fn pause(&mut self) {
        self.logic = self.stop();
    }

    pub fn end(&mut self) {
        let ui = self.stop();
        let frame = std::mem::take(self);
        Self::after(frame.logic, ui, frame.slowest, frame.pane);
    }

    pub fn after(logic: Duration, ui: Duration, slowest: Option<Step>, pane: Option<Step>) {
        let took = logic + ui;
        if took < SLOW {
            return;
        }
        let ms = Self::ms(took);
        let over = Budget::ms_of(SPAN).is_some_and(|budget| ms > budget);
        let named = slowest.filter(|_| over);
        let drawn = pane.filter(|_| named.is_some_and(|step| step.name == "draw_frame"));
        tracing::info!(
            target: "spans",
            span = SPAN,
            ms,
            logic_ms = Self::ms(logic),
            ui_ms = Self::ms(ui),
            step = named.map(|step| step.name),
            step_ms = named.map(|step| Self::ms(step.took)),
            pane = drawn.map(|step| step.name),
            pane_ms = drawn.map(|step| Self::ms(step.took)),
            v = Started::version(),
        );
    }

    fn stop(&mut self) -> Duration {
        self.lapped = None;
        self.began
            .take()
            .map_or(Duration::ZERO, |began| began.elapsed())
    }

    fn ms(took: Duration) -> f64 {
        (took.as_secs_f64() * 10_000.0).round() / 10.0
    }
}
