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
            Update::Check => prw_updates::look_now(state_dir),
            Update::Apply => prw_updates::apply(state_dir, "update"),
            Update::Auto => prw_updates::auto(state_dir),
            Update::Skills => prw_updates::merge_installed(state_dir),
            Update::Status => json!({"ok": true, "update": prw_updates::status(state_dir)}),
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
