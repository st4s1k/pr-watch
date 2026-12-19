use std::fmt::Debug;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde_json::{Map, Value};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Subscriber};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;

use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::budget::{Budget, Over, BUDGETS};
use crate::log::{Logs, SPANS};
use crate::overs::Overs;

pub type OverHook = fn(&StateDir, &Over);

static HOOK: OnceLock<OverHook> = OnceLock::new();

struct Fields<'a>(&'a mut Map<String, Value>);

impl Visit for Fields<'_> {
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.0.insert(field.name().into(), value.into());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.0.insert(field.name().into(), value.into());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.0.insert(field.name().into(), value.into());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.0.insert(field.name().into(), value.into());
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().into(), value.into());
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.0
            .insert(field.name().into(), format!("{value:?}").into());
    }
}

#[repr(C)]
struct Ts {
    sec: i64,
    nsec: i64,
}

extern "C" {
    fn clock_gettime(clock: u32, ts: *mut Ts) -> i32;
}

pub fn process_cpu_ms() -> f64 {
    let mut ts = Ts { sec: 0, nsec: 0 };
    unsafe { clock_gettime(12, &mut ts) };
    ts.sec as f64 * 1000.0 + ts.nsec as f64 / 1e6
}

pub fn thread_cpu_ms() -> f64 {
    let mut ts = Ts { sec: 0, nsec: 0 };
    unsafe { clock_gettime(16, &mut ts) };
    ts.sec as f64 * 1000.0 + ts.nsec as f64 / 1e6
}

struct Open {
    began: Instant,
    cpu0: f64,
    tcpu0: f64,
    thread: std::thread::ThreadId,
    fields: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpanWindow {
    pub start_ms: f64,
    pub end_ms: f64,
}

impl SpanWindow {
    pub fn from_line(close_ms: f64, ms: f64) -> Self {
        Self {
            start_ms: close_ms - ms.max(0.0),
            end_ms: close_ms,
        }
    }
}

pub struct Spans {
    state: StateDir,
    follow_active: bool,
    overs: Mutex<Overs>,
    budgets: &'static [Budget],
    hook: Option<OverHook>,
}

impl Spans {
    pub fn new(state: &StateDir) -> Self {
        Self {
            state: state.clone(),
            follow_active: false,
            overs: Mutex::new(Overs::default()),
            budgets: BUDGETS,
            hook: HOOK.get().copied(),
        }
    }

    pub(crate) fn active(state: &StateDir) -> Self {
        Self {
            follow_active: true,
            ..Self::new(state)
        }
    }

    pub fn over_budget_to(hook: OverHook) {
        let _ = HOOK.set(hook);
    }

    #[must_use]
    pub fn with_budgets(mut self, budgets: &'static [Budget]) -> Self {
        self.budgets = budgets;
        self
    }

    #[must_use]
    pub fn with_hook(mut self, hook: OverHook) -> Self {
        self.hook = Some(hook);
        self
    }

    pub fn layer<S: Subscriber + for<'a> LookupSpan<'a>>(self) -> impl Layer<S> {
        self.with_filter(filter_fn(|meta| meta.target() == SPANS))
    }

    pub fn caught<T>(state: &StateDir, work: impl FnOnce() -> T) -> (T, Vec<Map<String, Value>>) {
        let subscriber = tracing_subscriber::registry().with(Self::new(state).layer());
        let done = tracing::subscriber::with_default(subscriber, work);
        let text = std::fs::read_to_string(state.log(SPANS)).unwrap_or_default();
        (done, Self::parsed(&text))
    }

    pub fn parsed(text: &str) -> Vec<Map<String, Value>> {
        text.lines()
            .filter_map(|line| line.split_once(' '))
            .filter_map(|(_, json)| serde_json::from_str(json).ok())
            .collect()
    }

    pub fn uncovered_ms(round: SpanWindow, children: &[SpanWindow]) -> f64 {
        let round_len = (round.end_ms - round.start_ms).max(0.0);
        if round_len == 0.0 {
            return 0.0;
        }
        let mut clipped: Vec<SpanWindow> = children
            .iter()
            .filter_map(|child| {
                let start_ms = child.start_ms.max(round.start_ms);
                let end_ms = child.end_ms.min(round.end_ms);
                (end_ms > start_ms).then_some(SpanWindow { start_ms, end_ms })
            })
            .collect();
        clipped.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        let mut covered = 0.0;
        let mut current: Option<SpanWindow> = None;
        for next in clipped {
            match current {
                Some(ref mut prev) if next.start_ms <= prev.end_ms => {
                    if next.end_ms > prev.end_ms {
                        prev.end_ms = next.end_ms;
                    }
                }
                Some(prev) => {
                    covered += prev.end_ms - prev.start_ms;
                    current = Some(next);
                }
                None => current = Some(next),
            }
        }
        if let Some(prev) = current {
            covered += prev.end_ms - prev.start_ms;
        }
        (round_len - covered).max(0.0)
    }

    fn state_dir(&self) -> StateDir {
        if self.follow_active {
            crate::log::active_dir().unwrap_or_else(|| self.state.clone())
        } else {
            self.state.clone()
        }
    }

    fn write(&self, fields: Map<String, Value>) {
        let name = fields.get("span").and_then(Value::as_str).map(String::from);
        let ms = fields.get("ms").and_then(Value::as_f64);
        let step = fields
            .get("step")
            .and_then(Value::as_str)
            .zip(fields.get("step_ms").and_then(Value::as_f64))
            .map(|(name, ms)| (name.to_string(), ms));
        let dir = self.state_dir();
        Logs::new(&dir).line(SPANS, &Value::Object(fields).to_string());
        if let (Some(name), Some(ms)) = (name, ms) {
            self.check(&dir, &name, ms, step);
        }
    }

    fn check(&self, dir: &StateDir, name: &str, ms: f64, step: Option<(String, f64)>) {
        let Some(mut over) = Budget::of(self.budgets, name).and_then(|budget| budget.passed_by(ms))
        else {
            return;
        };
        over.step = step;
        let Some(hook) = self.hook else { return };
        let due = self
            .overs
            .lock()
            .is_ok_and(|mut overs| overs.due(name, clock::now()));
        if due {
            hook(dir, &over);
        }
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Spans {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let mut fields = Map::new();
        attrs.record(&mut Fields(&mut fields));
        if let Some(span) = ctx.span(id) {
            span.extensions_mut().insert(Open {
                began: Instant::now(),
                cpu0: process_cpu_ms(),
                tcpu0: thread_cpu_ms(),
                thread: std::thread::current().id(),
                fields,
            });
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(id) {
            if let Some(open) = span.extensions_mut().get_mut::<Open>() {
                values.record(&mut Fields(&mut open.fields));
            }
        }
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut fields = Map::new();
        event.record(&mut Fields(&mut fields));
        if fields.contains_key("span") && fields.contains_key("ms") {
            self.write(fields);
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(&id) else { return };
        let name = span.name();
        let Some(open) = span.extensions_mut().remove::<Open>() else {
            return;
        };
        let mut fields = open.fields;
        fields.insert("span".into(), name.into());
        let ms = (open.began.elapsed().as_secs_f64() * 10_000.0).round() / 10.0;
        fields.insert("ms".into(), ms.into());
        // A part counts its own thread's CPU; the round (and a span closed on another thread) counts the process.
        let same = std::thread::current().id() == open.thread;
        let spent = if name == "check.round" || !same {
            fields.insert("cpu_clock".into(), "process".into());
            process_cpu_ms() - open.cpu0
        } else {
            thread_cpu_ms() - open.tcpu0
        };
        let cpu = (spent * 10.0).round() / 10.0;
        fields.entry("cpu_ms").or_insert(cpu.into());
        if name.starts_with("check.") {
            if let Some(bytes) = prw_types::computer::Computer::own_footprint() {
                let mb = (bytes as f64 / 1_048_576.0 * 10.0).round() / 10.0;
                fields.entry("mem_mb").or_insert(mb.into());
            }
        }
        self.write(fields);
    }
}

#[cfg(test)]
#[path = "tests/spans.rs"]
mod tests;
