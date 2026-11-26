pub struct Survived;

impl Survived {
    pub fn of<T>(part: impl FnOnce() -> T) -> Option<T> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(part)).ok()
    }
}
