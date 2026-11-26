use crate::Error;
use jiff::Timestamp;
use std::fs;
use std::path::Path;

pub struct KeyRest;

impl KeyRest {
    pub const FILE: &str = "antigravity-key-until";
    pub const WHY: &str = "antigravity-key-why";
    const MISSES: &str = "antigravity-key-misses";

    pub fn of_text(text: &str) -> Result<Option<i64>, Error> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        match text.parse::<i64>() {
            Ok(0) => Ok(None),
            Ok(n) => Ok(Some(n)),
            Err(_) => Err(Error::Unread(format!(
                "state/{}: \"{text}\" is not a number of seconds",
                Self::FILE
            ))),
        }
    }

    pub fn until(state: &Path, now: Timestamp) -> Option<i64> {
        let text = fs::read_to_string(state.join(Self::FILE)).ok()?;
        let until = Self::of_text(&text).ok()??;
        (until > now.as_second()).then_some(until)
    }

    pub fn ready(state: &Path, now: Timestamp) -> bool {
        state.join("antigravity.on").exists() && Self::until(state, now).is_none()
    }

    pub fn rest(state: &Path, until: i64, why: &str, now: Timestamp) -> bool {
        let ahead = Self::until(state, now);
        if ahead.is_none_or(|ahead| until > ahead) {
            let _ = fs::write(state.join(Self::FILE), format!("{until}\n"));
            let _ = fs::write(state.join(Self::WHY), format!("{why}\n"));
        }
        Self::no_miss(state);
        ahead.is_none()
    }

    pub fn missed(state: &Path) -> u32 {
        let misses = state.join(Self::MISSES);
        let before = fs::read_to_string(&misses)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok());
        let count = before.unwrap_or(0) + 1;
        let _ = fs::write(misses, format!("{count}\n"));
        count
    }

    pub fn no_miss(state: &Path) {
        let _ = fs::remove_file(state.join(Self::MISSES));
    }
}
