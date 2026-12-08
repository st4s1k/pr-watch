use std::time::Duration;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use prw_core::log;
use prw_types::clock;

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

    pub async fn request(request: Request, next: Next) -> Response {
        let what = format!("request {} {}", request.method(), request.uri().path());
        let began = clock::begin();
        let response = next.run(request).await;
        Self::note(&what, Duration::from_secs_f64(clock::elapsed(began)));
        response
    }
}

#[cfg(test)]
#[path = "tests/slow.rs"]
mod tests;
