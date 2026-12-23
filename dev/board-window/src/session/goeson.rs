use super::ends::Ends;
use super::state::SessionState;
use super::texts::{Texts, BACKGROUND_PROMPT};
use super::AFTER_DROP;
use crate::control::holds::Bar;
use crate::watchdog::pressure::CROWDED_WHY;

pub struct GoesOn {
    pub said: &'static str,
    pub prompt: String,
    pub wait: u64,
}

impl GoesOn {
    pub fn of(state: &dyn SessionState, text: &str, err: &str, on_agy: bool) -> Option<GoesOn> {
        if state.paused() == Some(Bar::Paused) {
            return Some(GoesOn {
                said: if state.mac_wait() == Some(CROWDED_WHY) {
                    "cut off (process count high)"
                } else {
                    "cut off (paused by you)"
                },
                prompt: Texts::cut_off(true),
                wait: 0,
            });
        }
        if !on_agy && Ends::background_stopped(err) {
            return Some(GoesOn {
                said: "ended while its background task ran (claude -p stopped it)",
                prompt: BACKGROUND_PROMPT.to_string(),
                wait: 0,
            });
        }
        Ends::offline(text, err).then(|| GoesOn {
            said: "cut off (the network or the API)",
            prompt: Texts::cut_off(false),
            wait: AFTER_DROP,
        })
    }
}
