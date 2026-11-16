// A part that ran in a process of its own before it moved here: it still cannot end its caller.

/// What a part answered when it ran in this process
pub struct Survived;

impl Survived {
    /// `part`'s answer; none when it panicked (the panic says itself on the pane)
    pub fn of<T>(part: impl FnOnce() -> T) -> Option<T> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(part)).ok()
    }
}
