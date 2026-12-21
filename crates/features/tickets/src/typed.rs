use std::cell::RefCell;

use serde::de::DeserializeOwned;
use serde_json::Value;

thread_local! {
    static REFUSED: RefCell<Option<serde_json::Error>> = const { RefCell::new(None) };
}

pub(crate) struct Typed;

impl Typed {
    pub(crate) fn of<T: DeserializeOwned + Default>(part: Value) -> T {
        serde_json::from_value(part).unwrap_or_else(|why| {
            tracing::warn!("a part of a ticket's row does not read as its type: {why}");
            REFUSED.with(|refused| {
                refused.borrow_mut().get_or_insert(why);
            });
            T::default()
        })
    }

    pub(crate) fn read<T>(build: impl FnOnce() -> T) -> (T, Option<serde_json::Error>) {
        REFUSED.with(|refused| refused.borrow_mut().take());
        let built = build();
        (built, REFUSED.with(|refused| refused.borrow_mut().take()))
    }
}
