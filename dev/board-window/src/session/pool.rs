use crate::reader::sources::Step;
use crate::Error;
use jiff::Timestamp;
use std::fs;
use std::path::Path;

pub struct KeyRest;

impl KeyRest {
    pub const QUOTA_WHY: &'static str = "quota";

    pub fn until_file(step: Step) -> String {
        format!("antigravity-{}-until", Self::part(step))
    }

    pub fn why_file(step: Step) -> String {
        format!("antigravity-{}-why", Self::part(step))
    }

    pub fn why(state: &Path, step: Step) -> String {
        fs::read_to_string(state.join(Self::why_file(step)))
            .map_or_else(|_| String::new(), |text| text.trim().to_string())
    }

    fn misses_file(step: Step) -> String {
        format!("antigravity-{}-misses", Self::part(step))
    }

    fn part(step: Step) -> String {
        step.word().trim_start_matches("antigravity-").to_string()
    }

    pub fn of_text(text: &str, file: &str) -> Result<Option<i64>, Error> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        match text.parse::<i64>() {
            Ok(0) => Ok(None),
            Ok(n) => Ok(Some(n)),
            Err(_) => Err(Error::Unread(format!(
                "state/{file}: \"{text}\" is not a number of seconds"
            ))),
        }
    }

    pub fn until(state: &Path, step: Step, now: Timestamp) -> Option<i64> {
        let text = fs::read_to_string(state.join(Self::until_file(step))).ok()?;
        let until = Self::of_text(&text, &Self::until_file(step)).ok()??;
        (until > now.as_second()).then_some(until)
    }

    pub fn ready(state: &Path, step: Step, now: Timestamp) -> bool {
        super::masters::Masters::of(state).is_on(step) && Self::until(state, step, now).is_none()
    }

    pub fn earliest(state: &Path, steps: &[Step], now: Timestamp) -> Option<i64> {
        steps
            .iter()
            .filter(|step| matches!(step, Step::Agy(..)))
            .filter_map(|step| Self::until(state, *step, now))
            .min()
    }

    pub fn rest(state: &Path, step: Step, until: i64, why: &str, now: Timestamp) -> bool {
        let ahead = Self::until(state, step, now);
        if ahead.is_none_or(|ahead| until > ahead) {
            let _ = fs::write(state.join(Self::until_file(step)), format!("{until}\n"));
            let _ = fs::write(state.join(Self::why_file(step)), format!("{why}\n"));
        }
        Self::no_miss(state, step);
        ahead.is_none()
    }

    pub fn missed(state: &Path, step: Step) -> u32 {
        let misses = state.join(Self::misses_file(step));
        let before = fs::read_to_string(&misses)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok());
        let count = before.unwrap_or(0) + 1;
        let _ = fs::write(misses, format!("{count}\n"));
        count
    }

    pub fn no_miss(state: &Path, step: Step) {
        let _ = fs::remove_file(state.join(Self::misses_file(step)));
    }

    pub fn clear(state: &Path, step: Step) {
        let _ = fs::remove_file(state.join(Self::until_file(step)));
        let _ = fs::remove_file(state.join(Self::why_file(step)));
        Self::no_miss(state, step);
    }
}
