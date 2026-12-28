use eframe::egui::{Context, ViewportId};
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

#[derive(Clone)]
pub struct Wake(Arc<dyn Fn() + Send + Sync>);

impl Default for Wake {
    fn default() -> Self {
        Self::new(|| {})
    }
}

impl Wake {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }

    pub fn of_root(ctx: &Context) -> Self {
        let ctx = ctx.clone();
        Self::new(move || ctx.request_repaint_of(ViewportId::ROOT))
    }

    pub fn now(&self) {
        (self.0)();
    }

    pub fn on_thread<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Receiver<T> {
        let (send, receive) = mpsc::sync_channel(1);
        let wake = self.clone();
        std::thread::spawn(move || {
            if let Ok(answer) = panic::catch_unwind(AssertUnwindSafe(work)) {
                if let Err(why) = send.send(answer) {
                    tracing::debug!(%why, "wake thread receiver dropped");
                }
            }
            drop(send);
            wake.now();
        });
        receive
    }
}
