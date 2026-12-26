pub(crate) struct TestEnv;

impl TestEnv {
    pub(crate) fn var(name: &str) -> Option<String> {
        Self::var_when(cfg!(any(test, debug_assertions)), name)
    }

    pub(crate) fn is_set(name: &str) -> bool {
        Self::is_set_when(cfg!(any(test, debug_assertions)), name)
    }

    fn var_when(allowed: bool, name: &str) -> Option<String> {
        if !allowed {
            return None;
        }
        std::env::var(name).ok()
    }

    fn is_set_when(allowed: bool, name: &str) -> bool {
        allowed && std::env::var_os(name).is_some()
    }
}

#[cfg(test)]
#[path = "tests/testenv.rs"]
mod tests;
