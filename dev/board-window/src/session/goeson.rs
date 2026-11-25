// Why a session with no result line goes on in the same session.
use super::ends::Ends;
use super::texts::{Texts, BACKGROUND_PROMPT};
use super::{World, AFTER_DROP};

/// Why a session with no result line goes on in the same session: its queue.log words, what it is told, the seconds before
/// it goes on
pub struct GoesOn {
    pub said: &'static str,
    pub prompt: String,
    pub wait: u64,
}

impl GoesOn {
    /// Which of those (claude -p's own words before a guess from the network's), none when it ended for another reason
    pub fn of(w: &mut dyn World, text: &str, err: &str, on_agy: bool) -> Option<GoesOn> {
        if w.paused() {
            return Some(GoesOn {
                said: "cut off (paused by you)",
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
