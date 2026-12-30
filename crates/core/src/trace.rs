use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Metadata, Subscriber};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;

use prw_types::clock;

use crate::log::append;

const LONGEST: usize = 200;
const INHERITED: [&str; 4] = ["item", "lane", "session", "sid"];

static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    #[serde(skip)]
    pub at: String,
    pub name: String,
    pub ms: u64,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(flatten)]
    pub fields: Map<String, Value>,
}

impl Line {
    pub fn parse(text: &str) -> Option<Self> {
        let (at, object) = text.split_once(' ')?;
        let line: Self = serde_json::from_str(object).ok()?;
        Some(Self {
            at: at.to_string(),
            ..line
        })
    }

    fn text(&self) -> Option<String> {
        let object = serde_json::to_string(self).ok()?;
        Some(format!("{} {object}\n", self.at))
    }
}

struct Open {
    at: i64,
    start: Instant,
    n: u64,
    fields: Fields,
}

impl Open {
    fn id(&self) -> String {
        format!("{}.{}", std::process::id(), self.n)
    }
}

#[derive(Default)]
struct Fields(Map<String, Value>);

impl Fields {
    fn put(&mut self, field: &Field, value: Value) {
        self.0.insert(field.name().to_string(), value);
    }

    fn text(&mut self, field: &Field, value: &str) {
        let clean = if !value.is_empty()
            && value != "\"\""
            && crate::redact::Redact::is_secret_key(field.name())
        {
            crate::redact::Redact::BLANK.to_string()
        } else {
            crate::redact::Redact(value).text()
        };
        self.put(
            field,
            clean.chars().take(LONGEST).collect::<String>().into(),
        );
    }
}

impl Visit for Fields {
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.put(field, value.into());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, value.into());
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.put(field, value.into());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, value.into());
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.text(field, value);
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.text(field, &format!("{value:?}"));
    }
}

struct TraceFile {
    path: PathBuf,
}

impl TraceFile {
    fn ours(meta: &Metadata<'_>) -> bool {
        meta.is_span() && meta.target().starts_with("prw")
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for TraceFile {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        let Some(span) = context.span(id) else { return };
        let mut fields = Fields::default();
        attributes.record(&mut fields);
        span.extensions_mut().insert(Open {
            at: clock::wall_ms(),
            start: Instant::now(),
            n: NEXT.fetch_add(1, Ordering::Relaxed),
            fields,
        });
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, context: Context<'_, S>) {
        let Some(span) = context.span(id) else { return };
        if let Some(open) = span.extensions_mut().get_mut::<Open>() {
            values.record(&mut open.fields);
        };
    }

    fn on_close(&self, id: Id, context: Context<'_, S>) {
        let Some(span) = context.span(&id) else {
            return;
        };
        let Some(open) = span.extensions_mut().remove::<Open>() else {
            return;
        };
        let ms = u64::try_from(open.start.elapsed().as_millis()).unwrap_or(u64::MAX);
        let mut line = Line {
            at: clock::stamp_ms(open.at),
            name: span.name().to_string(),
            ms,
            id: open.id(),
            parent: None,
            fields: open.fields.0,
        };
        for above in span.scope().skip(1) {
            let extensions = above.extensions();
            let Some(held) = extensions.get::<Open>() else {
                continue;
            };
            line.parent.get_or_insert_with(|| held.id());
            for key in INHERITED {
                if let Some(value) = held.fields.0.get(key) {
                    line.fields
                        .entry(key.to_string())
                        .or_insert_with(|| value.clone());
                }
            }
        }
        if let Some(text) = line.text() {
            append(&self.path, &text);
        }
    }
}

pub fn subscriber(path: &Path) -> impl Subscriber + Send + Sync {
    tracing_subscriber::registry().with(
        TraceFile {
            path: path.to_path_buf(),
        }
        .with_filter(filter_fn(TraceFile::ours)),
    )
}

pub fn start(path: &Path) {
    if tracing::subscriber::set_global_default(subscriber(path)).is_err() {
        tracing::debug!("global tracing subscriber already set");
    }
}

#[cfg(test)]
#[path = "tests/trace.rs"]
mod tests;
