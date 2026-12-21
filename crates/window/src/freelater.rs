use std::cell::Cell;
use std::thread;

thread_local! {
    static HANDED: Cell<usize> = const { Cell::new(0) };
}

pub struct FreeLater;

impl FreeLater {
    pub fn hand<T: Send + 'static>(old: T) {
        HANDED.set(HANDED.get() + 1);
        let _ = thread::Builder::new()
            .name("prw-free".into())
            .spawn(move || drop(old));
    }

    pub fn handed() -> usize {
        HANDED.get()
    }
}
