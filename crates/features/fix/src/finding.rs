use prw_pr::engine::Ctx;
use prw_pr::items::DETAIL;
use prw_store::keep;
use serde_json::Value;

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

    pub fn about_description(ctx: &Ctx, key: &str, id: &str) -> bool {
        Self::detail(ctx, key, id).is_some_and(|found| Self::field(&found, "file").is_empty())
    }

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
            let value = Self::field(&found, name);
            if !value.is_empty() {
                text.push(' ');
                text.push_str(label);
                text.push_str(": ");
                text.push_str(value);
            }
        }
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}
