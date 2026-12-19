use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use num_traits::ToPrimitive;
use prw_types::clock;
use prw_types::computer::Computer;
use tracing::Span;

const BYTES_PER_MB: f64 = 1_048_576.0;

pub trait Meter: Send + Sync {
    fn cpu(&self) -> Option<Duration>;
    fn child_cpu(&self) -> Option<Duration>;
    fn footprint(&self) -> Option<u64>;
}

struct Own;

impl Meter for Own {
    fn cpu(&self) -> Option<Duration> {
        Computer::own_cpu()
    }

    fn child_cpu(&self) -> Option<Duration> {
        Computer::child_cpu()
    }

    fn footprint(&self) -> Option<u64> {
        Computer::own_footprint()
    }
}

struct Last {
    at: Instant,
    cpu: Option<Duration>,
    child_cpu: Option<Duration>,
}

pub struct Gauge {
    meter: Box<dyn Meter>,
    last: Mutex<Option<Last>>,
}

pub struct Lap<'a> {
    gauge: &'a Gauge,
    span: &'a Span,
    cpu: Option<Duration>,
    child_cpu: Option<Duration>,
}

impl Gauge {
    pub fn own() -> Gauge {
        Self::with(Box::new(Own))
    }

    pub fn with(meter: Box<dyn Meter>) -> Gauge {
        Gauge {
            meter,
            last: Mutex::new(None),
        }
    }

    pub fn lap<'a>(&'a self, span: &'a Span) -> Lap<'a> {
        let (now, cpu, child_cpu) = (clock::begin(), self.meter.cpu(), self.meter.child_cpu());
        if let Some(last) = self.last().as_ref() {
            span.record("rest_ms", Self::ms(now.saturating_duration_since(last.at)));
            if let Some((then, cpu)) = last.cpu.zip(cpu) {
                span.record("rest_cpu_ms", Self::ms(cpu.saturating_sub(then)));
            }
            if let Some((then, child_cpu)) = last.child_cpu.zip(child_cpu) {
                span.record(
                    "rest_child_cpu_ms",
                    Self::ms(child_cpu.saturating_sub(then)),
                );
            }
        }
        Lap {
            gauge: self,
            span,
            cpu,
            child_cpu,
        }
    }

    fn ms(took: Duration) -> f64 {
        (took.as_secs_f64() * 10_000.0).round() / 10.0
    }

    fn last(&self) -> MutexGuard<'_, Option<Last>> {
        self.last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Lap<'_> {
    pub fn end(self) {
        let cpu = self.gauge.meter.cpu();
        let child_cpu = self.gauge.meter.child_cpu();
        if let Some((began, ended)) = self.cpu.zip(cpu) {
            self.span
                .record("cpu_ms", Gauge::ms(ended.saturating_sub(began)));
        }
        if let Some((began, ended)) = self.child_cpu.zip(child_cpu) {
            self.span
                .record("child_cpu_ms", Gauge::ms(ended.saturating_sub(began)));
        }
        if let Some(bytes) = self.gauge.meter.footprint() {
            let mb = bytes.to_f64().unwrap_or_default() / BYTES_PER_MB;
            self.span.record("mem_mb", (mb * 10.0).round() / 10.0);
        }
        *self.gauge.last() = Some(Last {
            at: clock::begin(),
            cpu,
            child_cpu,
        });
    }
}
