//! What the review kept of a finding, as the fix session reads it: its place, title, problem and fix.
use prw_core::keep;
use prw_pr::engine::Ctx;
use prw_pr::items::DETAIL;
use serde_json::Value;

/// The review's kept finding, read by its key and id.
pub(crate) struct Finding;

impl Finding {
    fn detail(ctx: &Ctx, key: &str, id: &str) -> Option<Value> {
        let text = keep::Keep::on(ctx.conn)
            .note_get(DETAIL, &format!("{key}/{id}"))
            .ok()??;
        serde_json::from_str(&text).ok()
    }

    fn field<'a>(found: &'a Value, name: &str) -> &'a str {
        found[name].as_str().unwrap_or_default().trim()
    }

    /// A finding of the code is at `file:line`; one about the description or the title has no file.
    pub fn about_description(ctx: &Ctx, key: &str, id: &str) -> bool {
        Self::detail(ctx, key, id).is_some_and(|found| Self::field(&found, "file").is_empty())
    }

    /// "<place>: <title>. Problem: <problem> Fix: <fix>" in one line; none while the review kept nothing.
    pub fn text(ctx: &Ctx, key: &str, id: &str) -> Option<String> {
        let found = Self::detail(ctx, key, id)?;
        let place = match Self::field(&found, "file") {
            "" => Self::field(&found, "where").to_string(),
            file => format!("{file}:{}", found["line"]),
        };
        let mut text = format!(
            "{place}: {}.",
            Self::field(&found, "title").trim_end_matches('.')
        );
        for (label, name) in [("Problem", "problem"), ("Fix", "fix")] {
            if !Self::field(&found, name).is_empty() {
                text.push_str(&format!(" {label}: {}", Self::field(&found, name)));
            }
        }
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}
