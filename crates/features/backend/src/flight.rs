use std::sync::{Arc, Condvar, Mutex, PoisonError};

use prw_cards::PageState;

#[derive(Default)]
pub(crate) struct Flight {
    landed: Mutex<Option<Result<Arc<PageState>, ()>>>,
    ready: Condvar,
}

impl Flight {
    pub(crate) fn land(&self, value: Option<Arc<PageState>>) {
        *self.landed.lock().unwrap_or_else(PoisonError::into_inner) = Some(value.ok_or(()));
        self.ready.notify_all();
    }

    pub(crate) fn wait(&self) -> Option<Arc<PageState>> {
        let landed = self.landed.lock().unwrap_or_else(PoisonError::into_inner);
        let landed = self
            .ready
            .wait_while(landed, |landed| landed.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        landed.clone().and_then(Result::ok)
    }
}
