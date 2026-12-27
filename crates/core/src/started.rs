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

    pub fn current(fallback: fn() -> String) -> String {
        Self::resolve(std::env::var("PRW_VERSION").ok(), Self::version(), fallback)
    }

    pub fn resolve(
        env_version: Option<String>,
        kept: Option<&str>,
        fallback: impl FnOnce() -> String,
    ) -> String {
        if let Some(fixed) = env_version.filter(|v| !v.is_empty()) {
            return fixed;
        }
        kept.map_or_else(fallback, str::to_string)
    }
}

#[cfg(test)]
#[path = "tests/started.rs"]
mod tests;
