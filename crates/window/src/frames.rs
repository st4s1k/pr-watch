use std::time::{Duration, Instant};

use prw_core::budget::Budget;
use prw_core::started::Started;
use prw_types::clock;
use prw_types::computer::Computer;

use crate::effort::Effort;

const SLOW: Duration = Duration::from_millis(16);

const SPAN: &str = "window.frame";

#[derive(Clone, Copy)]
pub struct Step {
    pub name: &'static str,
    pub took: Duration,
}

#[derive(Default)]
struct Spent {
    wall: Duration,
    own: Option<Duration>,
}

#[derive(Default)]
pub struct Frames {
    began: Option<Instant>,
    cpu: Option<Duration>,
    lapped: Option<Instant>,
    logic: Spent,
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
        self.cpu = Computer::thread_cpu();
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
        let own = frame.logic.own.zip(ui.own).map(|(logic, ui)| logic + ui);
        Self::after(frame.logic.wall, ui.wall, frame.slowest, frame.pane, || {
            Effort::now(own)
        });
    }

    pub fn after(
        logic: Duration,
        ui: Duration,
        slowest: Option<Step>,
        pane: Option<Step>,
        effort: impl FnOnce() -> Effort,
    ) {
        let took = logic + ui;
        if took < SLOW {
            return;
        }
        let ms = Self::ms(took);
        let over = Budget::ms_of(SPAN).is_some_and(|budget| ms > budget);
        let named = slowest.filter(|_| over);
        let drawn = pane.filter(|_| named.is_some_and(|step| step.name == "draw_frame"));
        let effort = over.then(effort);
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
            own_ms = effort.as_ref().and_then(|effort| effort.own).map(Self::ms),
            load = effort.as_ref().map(|effort| (effort.load * 10.0).round() / 10.0),
            busy = effort.as_ref().map(|effort| effort.busy),
            v = Started::version(),
        );
    }

    fn stop(&mut self) -> Spent {
        self.lapped = None;
        Spent {
            wall: self
                .began
                .take()
                .map_or(Duration::ZERO, |began| began.elapsed()),
            own: Computer::thread_cpu_since(self.cpu.take()),
        }
    }

    fn ms(took: Duration) -> f64 {
        (took.as_secs_f64() * 10_000.0).round() / 10.0
    }
}
