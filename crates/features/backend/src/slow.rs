use std::time::Duration;

use prw_core::log;

const OVER: Duration = Duration::from_secs(1);

pub struct Slow;

impl Slow {
    pub fn line(what: &str, took: Duration) -> Option<String> {
        (took > OVER).then(|| format!("serve: slow {what}: {:.1} s", took.as_secs_f64()))
    }

    pub fn note(what: &str, took: Duration) {
        if let Some(line) = Self::line(what, took) {
            log::action(&line);
        }
    }
}

#[cfg(test)]
#[path = "tests/slow.rs"]
mod tests;
