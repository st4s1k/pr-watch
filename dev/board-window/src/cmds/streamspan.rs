use prw_core::cli::stream::StreamEvent;
use std::path::Path;
use tracing::field::Empty;
use tracing::Span;

pub(crate) struct StreamSpan(Span);

impl StreamSpan {
    pub(crate) fn session_of(answer: &Path) -> String {
        let name = answer
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        name.strip_suffix(".txt").unwrap_or(name).to_string()
    }

    pub(crate) fn over(answer: &Path) -> Self {
        Self(tracing::info_span!(
            "stream",
            session = Self::session_of(answer).as_str(),
            sid = Empty,
            model = Empty,
            turns = Empty,
            tokens_in = Empty,
            tokens_out = Empty,
            cache_read = Empty,
            cache_write = Empty,
            tokens = Empty,
            usd = Empty,
        ))
    }

    pub(crate) fn take(&self, event: &StreamEvent) {
        let span = &self.0;
        if let Some(id) = &event.session_id {
            span.record("sid", id.as_str());
        }
        if let Some(model) = event.model.as_ref().filter(|_| event.init) {
            span.record("model", model.as_str());
        }
        if let Some(turns) = event.turns {
            span.record("turns", turns);
        }
        if let Some(used) = event.usage {
            span.record("tokens_in", used.input);
            span.record("tokens_out", used.output);
            span.record("cache_read", used.cache_read);
            span.record("cache_write", used.cache_write);
            span.record("tokens", used.total());
        }
        if let Some(total) = event.tokens_total.filter(|total| *total > 0.0) {
            span.record("tokens", crate::whole::Whole::of(total));
        }
        if let Some(usd) = event.cost_usd {
            span.record("usd", usd);
        }
    }
}
