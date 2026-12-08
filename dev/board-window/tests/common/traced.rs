use prw_core::trace::{self, Line};
use std::path::Path;

pub fn traced<T>(name: &str, work: impl FnOnce() -> T) -> (T, Vec<Line>) {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("traced-{name}-{}.log", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let done = tracing::subscriber::with_default(trace::subscriber(&path), work);
    let lines = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter_map(Line::parse)
        .collect();
    (done, lines)
}
