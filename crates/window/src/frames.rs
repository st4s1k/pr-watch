use std::time::Duration;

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
struct FrameWork {
    began: Option<Duration>,
    cpu: Option<Duration>,
    lapped: Option<Duration>,
    logic: Spent,
    slowest: Option<Step>,
    pane: Option<Step>,
}

pub struct Frames {
    clock: Box<dyn Fn() -> Duration>,
    work: FrameWork,
}

impl Default for Frames {
    fn default() -> Self {
        let origin = clock::begin();
        Self::with_clock(move || origin.elapsed())
    }
}

impl Frames {
    pub fn with_clock(clock: impl Fn() -> Duration + 'static) -> Self {
        Self {
            clock: Box::new(clock),
            work: FrameWork::default(),
        }
    }

    pub fn begin(&mut self) {
        self.work = FrameWork::default();
        self.resume();
    }

    pub fn resume(&mut self) {
        let now = (self.clock)();
        self.work.began = Some(now);
        self.work.lapped = Some(now);
        self.work.cpu = Computer::thread_cpu();
    }

    pub fn step(&mut self, name: &'static str) {
        let now = (self.clock)();
        let Some(lapped) = self.work.lapped.replace(now) else {
            return;
        };
        let took = now.saturating_sub(lapped);
        if self.work.slowest.is_none_or(|slowest| took > slowest.took) {
            self.work.slowest = Some(Step { name, took });
        }
    }

    pub fn pane(&mut self, step: Step) {
        if self
            .work
            .pane
            .is_none_or(|slowest| step.took > slowest.took)
        {
            self.work.pane = Some(step);
        }
    }

    pub fn pause(&mut self) {
        self.work.logic = self.stop();
    }

    pub fn end(&mut self) {
        let ui = self.stop();
        let frame = std::mem::take(&mut self.work);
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
        self.work.lapped = None;
        let now = (self.clock)();
        Spent {
            wall: self
                .work
                .began
                .take()
                .map_or(Duration::ZERO, |began| now.saturating_sub(began)),
            own: Computer::thread_cpu_since(self.work.cpu.take()),
        }
    }

    fn ms(took: Duration) -> f64 {
        (took.as_secs_f64() * 10_000.0).round() / 10.0
    }
}
