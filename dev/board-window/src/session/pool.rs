// Antigravity's quota pools and their files in state/: the master switch antigravity.on, antigravity-until (the seconds since 1970 a
// pool rests until after a refusal) and antigravity-misses (the sessions in a row that ended with no result and no refusal: two
// count as a refusal).
use super::agy::Agy;
use super::quota::Quota;
use super::Settings;
use jiff::Timestamp;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Antigravity's quota pools, each with its own refusal wait. A build or fix session tries Antigravity's Claude first, then
/// Gemini 4 Argon, then the Claude Code subscription (the maintainer, 2026-11-04: "agy claude -> agy argon -> claude code
/// subscription"); the docs sweep and the errors triage go to the Flash pool alone, then the subscription, when the model in
/// their settings is a Gemini one (2026-11-08); every other session only the Claude pool, then the subscription
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pool {
    Claude,
    Gemini,
    Flash,
}

impl Pool {
    pub const ALL: [Pool; 3] = [Pool::Claude, Pool::Gemini, Pool::Flash];

    /// Its word in a state file's name
    fn key(self) -> &'static str {
        match self {
            Pool::Claude => "claude",
            Pool::Gemini => "gemini",
            Pool::Flash => "flash",
        }
    }

    /// The family the quota read names it by
    pub fn family(self) -> &'static str {
        match self {
            Pool::Claude => "Claude and GPT models",
            Pool::Gemini => "Gemini 4 Argon",
            Pool::Flash => "Gemini Models",
        }
    }

    /// The pools a session of that label tries in turn; `s`: its settings (a Gemini model there picks the Flash pool)
    pub fn of_label(label: &str, s: Option<&Settings>) -> Vec<Pool> {
        match label {
            "build" | "fix" => vec![Pool::Claude, Pool::Gemini],
            "docsweep" | "triage" if s.is_some_and(|s| Agy::is_gemini(&s.model)) => vec![Pool::Flash],
            _ => vec![Pool::Claude],
        }
    }

    /// What a pool is called in the log and in the message (2026-11-04: "Antigravity refused" did not say which pool)
    pub fn name(self) -> &'static str {
        match self {
            Pool::Gemini => "Antigravity's Argon",
            Pool::Flash => "Antigravity's Flash",
            Pool::Claude => "Antigravity's Claude models",
        }
    }

    /// `name`'s file in state/; a pool's other than Claude's has its name before its last word (antigravity-gemini-until)
    fn file(self, state: &Path, name: &str) -> PathBuf {
        if self == Pool::Claude { state.join(name) } else { state.join(name.replace("antigravity-", &format!("antigravity-{}-", self.key()))) }
    }

    /// The file that says until when a pool rests after a refusal
    pub fn wait_file(self, state: &Path) -> PathBuf {
        self.file(state, "antigravity-until")
    }

    /// The number a state file holds: 0 when it holds none, nothing when the file is not there
    fn number_in(path: &Path) -> Option<i64> {
        fs::read_to_string(path).ok().map(|text| text.trim().parse::<f64>().map_or(0, |n| n as i64))
    }

    /// A wait of this pool still ahead that the devboard's last quota read (under 15 minutes old, newer than the wait) shows over:
    /// the pool has 10 % or more left. The wait file is removed. The devboard does the same after each read (stalewait.rs), but
    /// only while it is open (2026-11-07: Argon at 100 % stayed off for a day)
    fn stale_wait(self, state: &Path, now: Timestamp) -> bool {
        let Ok(text) = fs::read_to_string(state.join(".progress-quota.json")) else { return false };
        let Some(q) = Quota::of(&text, self, now) else { return false };
        let wait = self.wait_file(state);
        let written = fs::metadata(&wait).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let read_at = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["at"].as_f64()).unwrap_or(0.0);
        if q.percent < super::agy::TOO_LOW || written.is_none_or(|w| w.as_secs_f64() >= read_at) {
            return false;
        }
        fs::remove_file(wait).is_ok()
    }

    /// The switch is on and no wait of this pool runs at `now`
    pub fn ready(self, state: &Path, now: Timestamp) -> bool {
        if !state.join("antigravity.on").exists() {
            return false;
        }
        match Self::number_in(&self.wait_file(state)) {
            Some(until) => until * 1000 <= now.as_millisecond() || self.stale_wait(state, now),
            None => true, // no wait file
        }
    }

    /// This pool rests until `until` (seconds since 1970), the later of that and a wait already there; true when no wait was
    /// ahead before (the one that says it)
    pub fn rest(self, state: &Path, until: i64, now: Timestamp) -> bool {
        let wait = self.wait_file(state);
        let before = Self::number_in(&wait).unwrap_or(0);
        let _ = fs::write(wait, format!("{}\n", before.max(until)));
        self.no_miss(state);
        before * 1000 <= now.as_millisecond()
    }

    /// One more session in a row that ended with no result and no refusal: the count so far
    pub fn missed(self, state: &Path) -> u32 {
        let misses = self.file(state, "antigravity-misses");
        let count = Self::number_in(&misses).unwrap_or(0).max(0) as u32 + 1;
        let _ = fs::write(misses, format!("{count}\n"));
        count
    }

    /// A session on Antigravity answered: the run of misses ends
    pub fn no_miss(self, state: &Path) {
        let _ = fs::remove_file(self.file(state, "antigravity-misses"));
    }
}
