//! The words of the updates: `prw update check | apply [--jobs ask|wait|finish|stop] | auto | status [--json]`. What each
//! does is in prw-updates; the page's buttons call the same functions.
use std::path::Path;

use prw_core::wire::{self, refused, usage, Args, Reply};
use prw_updates::How;
use serde_json::json;

pub fn run(state_dir: &Path, args: &Args, rest: &[&str]) -> Reply {
    let jobs = match args.flag("--jobs") {
        None => How::Ask,
        Some(word) => How::parse(word)
            .ok_or_else(|| usage(format!("--jobs {word}: ask, wait, finish or stop")))?,
    };
    let answer = match rest {
        ["check"] => prw_updates::look_now(state_dir),
        ["apply"] => prw_updates::apply(state_dir, "update", jobs),
        ["auto"] => prw_updates::auto(state_dir),
        ["status"] => json!({"ok": true, "update": prw_updates::status(state_dir)}),
        _ => {
            return Err(usage(
                "prw update check | apply [--jobs ask|wait|finish|stop] | auto | status",
            ))
        }
    };
    if args.json() {
        return Ok(wire::json(answer));
    }
    match (answer["ok"] != false, answer["message"].as_str()) {
        (true, said) => Ok(format!("{}\n", said.unwrap_or("done"))),
        (false, said) => Err(refused(said.unwrap_or("not done"))),
    }
}
