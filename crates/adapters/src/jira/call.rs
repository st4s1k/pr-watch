use prw_types::ticketkey::TicketKey;
use tracing::span::EnteredSpan;

pub(super) struct JiraCall {
    kind: String,
    page: Option<usize>,
}

impl JiraCall {
    pub(super) fn of(method: &str, path: &str) -> Self {
        let bare = path.split('?').next().unwrap_or_default();
        let parts: Vec<&str> = bare.split('/').collect();
        let shape: Vec<String> = parts
            .iter()
            .enumerate()
            .map(
                |(at, part)| match at.checked_sub(1).map(|before| parts[before]) {
                    Some("api") => (*part).to_string(),
                    _ => Self::segment(part),
                },
            )
            .collect();
        Self {
            kind: format!("{method} {}", shape.join("/")),
            page: None,
        }
    }

    pub(super) fn page(self, number: usize) -> Self {
        Self {
            page: Some(number),
            ..self
        }
    }

    fn segment(part: &str) -> String {
        let (stem, tail) = part.split_at(part.find('.').unwrap_or(part.len()));
        if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
            "{n}".to_string()
        } else if stem.parse::<TicketKey>().is_ok() {
            format!("{{key}}{tail}")
        } else {
            part.to_string()
        }
    }

    pub(super) fn span(&self) -> EnteredSpan {
        let span = tracing::info_span!(
            target: "spans",
            "jira.call",
            kind = self.kind.as_str(),
            page = tracing::field::Empty,
            status = tracing::field::Empty,
            ok = tracing::field::Empty,
            why = tracing::field::Empty
        );
        if let Some(number) = self.page {
            span.record("page", number as u64);
        }
        span.entered()
    }
}
