pub struct QueueBy;

impl QueueBy {
    const BY_RUNNER: &'static str = "the runner";

    pub(super) fn runner_named() -> bool {
        std::env::var("QUEUE_BY").is_ok_and(|by| by == Self::BY_RUNNER)
    }

    pub(super) fn by_runner() {
        if std::env::var_os("QUEUE_BY").is_none_or(|by| by.is_empty()) {
            std::env::set_var("QUEUE_BY", Self::BY_RUNNER);
        }
    }

    pub(crate) fn as_runner<T>(f: impl FnOnce() -> T) -> T {
        let ours = std::env::var_os("QUEUE_BY").is_none_or(|by| by.is_empty());
        if ours {
            std::env::set_var("QUEUE_BY", Self::BY_RUNNER);
        }
        let went = f();
        if ours {
            std::env::remove_var("QUEUE_BY");
        }
        went
    }

    pub(super) fn as_no_runner<T>(f: impl FnOnce() -> T) -> T {
        let ours = Self::runner_named();
        if ours {
            std::env::remove_var("QUEUE_BY");
        }
        let went = f();
        if ours {
            std::env::set_var("QUEUE_BY", Self::BY_RUNNER);
        }
        went
    }
}

#[cfg(test)]
#[path = "tests/queueby.rs"]
mod tests;
