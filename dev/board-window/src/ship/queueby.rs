// Who moves an item in the queue's own line, for a ship and a doctor's push: QUEUE_BY, set for this command's own queue moves.

/// Who moves an item in the queue's own line, for a ship and a doctor's push
pub struct QueueBy;

impl QueueBy {
    const BY_RUNNER: &'static str = "the runner";

    /// This command's queue moves are said as the runner's (QUEUE_BY is `BY_RUNNER`)
    pub(super) fn runner_named() -> bool {
        std::env::var("QUEUE_BY").is_ok_and(|by| by == Self::BY_RUNNER)
    }

    /// The queue's line says the runner moved the item (as node's push did), so a part's new words go in while its item still reads
    /// as building. Set for this command's own queue moves, unless its caller named another
    pub(super) fn by_runner() {
        if std::env::var_os("QUEUE_BY").is_none_or(|by| by.is_empty()) {
            std::env::set_var("QUEUE_BY", Self::BY_RUNNER);
        }
    }

    /// `f` run as the runner: the queue's own line says the runner moved the item. QUEUE_BY is set for this call alone, unless its
    /// caller named another: a session started later must not get it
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

    /// `f` run as no runner: a session started in this process is none, so the QUEUE_BY this command set for its own queue moves
    /// does not reach it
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
