use std::sync::OnceLock;

static NAME: OnceLock<&'static str> = OnceLock::new();

pub struct Binary;

impl Binary {
    pub fn set(name: &'static str) {
        NAME.get_or_init(|| name);
    }

    pub fn name() -> &'static str {
        NAME.get().copied().unwrap_or("ticket-workflow")
    }

    pub fn said(text: &str) -> String {
        text.replace("{bin}", Self::name())
    }
}
