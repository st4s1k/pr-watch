pub struct PauseSpan;

impl PauseSpan {
    pub fn of(what: &str) -> tracing::Span {
        tracing::info_span!("wait", "for" = "paused", what)
    }
}
