use prw_action::action::{Parsed, Update};
use prw_action::wire::{self, Args};
use prw_types::failure::{refused, Reply};
use serde_json::json;

use crate::app::App;

pub struct UpdateWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl UpdateWords<'_> {
    pub fn run(&self, said: Parsed<Update>) -> Reply {
        let adapters = self.app.adapters();
        let updates = prw_updates::Updates::of(
            self.app.state_dir(),
            adapters.git(),
            adapters.branches(),
            adapters.programs(),
            adapters.notifier(),
        );
        let answer = match said? {
            Update::Check => updates.look_now(),
            Update::Apply => updates.apply(prw_updates::How::Update),
            Update::Auto => updates.auto(),
            Update::Skills => updates.merge_installed(),
            Update::Releases => updates.releases(),
            Update::Status => json!({"ok": true, "update": updates.status()}),
        };
        if self.args.json() {
            return Ok(wire::json(answer));
        }
        match (answer["ok"] != false, answer["message"].as_str()) {
            (true, said) => Ok(format!("{}\n", said.unwrap_or("done"))),
            (false, said) => Err(refused(said.unwrap_or("not done"))),
        }
    }
}
