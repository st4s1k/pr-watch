use std::sync::OnceLock;

static KEPT: OnceLock<Option<String>> = OnceLock::new();

pub struct Started;

impl Started {
    pub fn keep(read: fn() -> String) {
        KEPT.get_or_init(|| Some(read()).filter(|v| !v.is_empty() && v != "unknown"));
    }

    pub fn version() -> Option<&'static str> {
        KEPT.get().and_then(|kept| kept.as_deref())
    }
}

#[cfg(test)]
#[path = "tests/started.rs"]
mod tests;
