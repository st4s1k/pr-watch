//! `App::serve`: `prw serve`, the page's server, with the switch's steps before it starts and once it listens. The
//! server's check loop gets the app as the one that checks.
use std::sync::Arc;

use prw_core::wire::{Args, Reply};

use super::App;

impl App {
    pub(super) fn serve(self, args: &Args) -> Reply {
        prw_switch::on_start(&self.state_dir, &self.registry);
        let app = Arc::new(self);
        let kept = app.state_dir.clone();
        prw_serve::run(
            &app.state_dir,
            args,
            app.registry.clone(),
            app.clone(),
            Box::new(move || prw_switch::on_listen(&kept)),
        )
    }
}
