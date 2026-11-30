use prw_core::action::{Parsed, Update};
use prw_core::statedir::StateDir;
use prw_core::wire::{self, refused, Args, Reply};
use serde_json::json;

pub struct UpdateWords<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) args: &'a Args,
}

impl UpdateWords<'_> {
    pub fn run(&self, said: Parsed<Update>) -> Reply {
        let updates = prw_updates::Updates::of(self.state_dir);
        let answer = match said? {
            Update::Check => updates.look_now(),
            Update::Apply => updates.apply(prw_updates::How::Update),
            Update::Auto => updates.auto(),
            Update::Skills => updates.merge_installed(),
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
