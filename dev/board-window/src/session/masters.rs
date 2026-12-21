use crate::cmds::files::{pretty, put_unique, with_lock};
use crate::error::Error;
use crate::reader::sources::{Pool, Step, Way};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

pub const FILE: &str = "sources-on.json";
const LOCK: &str = "sources-on.json.lock";
const AGY_CLAUDE_API: Step = Step::Agy(Pool::Claude, Way::Api);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Masters {
    pub on: [bool; 6],
}

impl Default for Masters {
    fn default() -> Self {
        Self::SUBSCRIPTION
    }
}

impl Masters {
    pub const ALL: Masters = Masters { on: [true; 6] };
    pub const NONE: Masters = Masters { on: [false; 6] };
    pub const SUBSCRIPTION: Masters = Masters {
        on: [false, false, true, false, false, false],
    };

    pub const fn two(api: bool, agy: bool) -> Masters {
        Masters {
            on: [agy, agy, true, api, agy, agy],
        }
    }

    fn at(step: Step) -> usize {
        Step::ALL.iter().position(|s| *s == step).unwrap_or(2)
    }

    #[must_use]
    pub fn with(mut self, step: Step, on: bool) -> Masters {
        self.on[Self::at(step)] = on;
        self
    }

    pub fn is_on(self, step: Step) -> bool {
        self.on[Self::at(step)]
    }

    pub fn any_agy(self) -> bool {
        Step::AGY.iter().any(|step| self.is_on(*step))
    }

    pub fn none(self) -> bool {
        !self.on.iter().any(|on| *on)
    }

    pub fn of_text(text: Option<&str>, flags: (bool, bool)) -> (Masters, Option<String>) {
        let Some(text) = text else {
            return (
                Self::two(flags.0, flags.1).with(AGY_CLAUDE_API, false),
                None,
            );
        };
        match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(all)) => {
                let mut masters = Self::SUBSCRIPTION;
                for step in Step::ALL {
                    if let Some(on) = all.get(step.word()).and_then(Value::as_bool) {
                        masters = masters.with(step, on);
                    }
                }
                (masters, None)
            }
            Ok(_) => (
                Self::SUBSCRIPTION,
                Some(format!("state/{FILE}: is not an object")),
            ),
            Err(e) => (
                Self::SUBSCRIPTION,
                Some(format!("state/{FILE}: does not parse: {e}")),
            ),
        }
    }

    pub fn read(state: &Path) -> (Masters, Option<String>) {
        Self::of_text(
            fs::read_to_string(state.join(FILE)).ok().as_deref(),
            (
                state.join("api-key.on").exists(),
                state.join("antigravity.on").exists(),
            ),
        )
    }

    pub fn of(state: &Path) -> Masters {
        Self::read(state).0
    }

    fn json(self) -> Value {
        Value::Object(
            Step::ALL
                .iter()
                .map(|step| (step.word().to_string(), json!(self.is_on(*step))))
                .collect::<Map<String, Value>>(),
        )
    }

    pub fn set(state: &Path, step: Step, on: bool) -> Result<(), Error> {
        with_lock(&state.join(LOCK), || {
            let (masters, why) = Self::read(state);
            if let Some(why) = why {
                return Err(Error::Unread(why));
            }
            let next = masters.with(step, on);
            put_unique(&state.join(FILE), &(pretty(&next.json()) + "\n"))?;
            let _ = fs::remove_file(state.join("api-key.on"));
            let _ = fs::remove_file(state.join("antigravity.on"));
            Ok(())
        })?
    }
}
