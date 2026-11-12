//! `App::serve`: `prw serve`, the page's server, with the switch's steps before it starts and once it listens.
use prw_core::wire::{Args, Reply};

use super::App;

impl App {
    pub(super) fn serve(self, args: &Args) -> Reply {
        prw_switch::on_start(&self.state_dir, &self.registry);
        let kept = self.state_dir.clone();
        prw_serve::run(
            &self.state_dir,
            args,
            self.registry,
            Box::new(move || prw_switch::on_listen(&kept)),
        )
    }
}
