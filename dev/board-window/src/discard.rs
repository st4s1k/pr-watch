use std::any::Any;
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};

type Old = Box<dyn Any + Send>;

pub struct Discard(SyncSender<Old>);

impl Default for Discard {
    fn default() -> Self {
        Self::with_capacity(8)
    }
}

impl Discard {
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        let (send, old) = sync_channel::<Old>(capacity);
        std::thread::spawn(move || old.into_iter().for_each(drop));
        Discard(send)
    }

    pub fn later(&self, old: impl Any + Send) {
        if let Err(TrySendError::Full(old) | TrySendError::Disconnected(old)) =
            self.0.try_send(Box::new(old))
        {
            drop(old);
        }
    }
}

#[cfg(test)]
#[path = "tests/discard.rs"]
mod tests;
