use std::future::Future;
use std::pin::Pin;
use std::time::Instant;

pub type Sleeping = Pin<Box<dyn Future<Output = ()> + Send>>;

pub trait Clock: Send + Sync {
    fn now(&self) -> i64;

    fn begin(&self) -> Instant;

    fn elapsed(&self, since: Instant) -> f64;

    fn sleep(&self, secs: f64) -> Sleeping;
}
