//! The words of the updates: `prw update check | apply | auto | skills | status [--json]`. What each
//! does is in prw-updates; the page's buttons call the same functions. The call is parsed in prw-core (`Update`).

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
        let state_dir = self.state_dir;
        let answer = match said? {
            Update::Check => prw_updates::Look::of(state_dir).look_now(),
            Update::Apply => prw_updates::Apply::new(state_dir, prw_updates::How::Update).run(),
            Update::Auto => prw_updates::Auto::new(state_dir).run(),
            Update::Skills => {
                prw_updates::Apply::new(state_dir, prw_updates::How::Update).merge_installed()
            }
            Update::Status => {
                json!({"ok": true, "update": prw_updates::Look::of(state_dir).status()})
            }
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
