use super::World;
use crate::hookspan::HookSpan;
use crate::Error;
use serde_json::Value;
use std::io::{IsTerminal, Read};
use std::path::Path;

pub struct GateHook;

impl GateHook {
    fn payload() -> Option<Value> {
        let mut stdin = std::io::stdin();
        if stdin.is_terminal() {
            return None;
        }
        let mut text = String::new();
        stdin.read_to_string(&mut text).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let span = HookSpan::open("usage-gate", Self::payload().as_ref());
        let done = World::run(tools, args);
        span.verdict(if done.is_ok() { "allow" } else { "deny" });
        done
    }
}
