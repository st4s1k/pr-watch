// Antigravity's three quota pools (Claude, Gemini, Argon) and their files in state/: the master switch antigravity.on, antigravity-until (the seconds since 1970 a
// pool rests until after a refusal) and antigravity-misses (the sessions in a row that ended with no result and no refusal: two
// count as a refusal).
use jiff::Timestamp;
use std::fs;
use std::path::{Path, PathBuf};

/// Antigravity's three quota pools, each with its own refusal wait. Which pool a step draws on: reader/sources.rs `Step::pool`
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Pool {
    Claude,
    Gemini,
    Argon,
}

impl Pool {
    pub const ALL: [Pool; 3] = [Pool::Claude, Pool::Gemini, Pool::Argon];

    /// Its word in a state file's name
    fn key(self) -> &'static str {
        match self {
            Pool::Claude => "claude",
            Pool::Gemini => "gemini",
            Pool::Argon => "argon",
        }
    }

    /// What a pool is called in the log and in the message (2026-11-04: "Antigravity refused" did not say which pool)
    pub fn name(self) -> &'static str {
        match self {
            Pool::Gemini => "Antigravity's Gemini models",
            Pool::Claude => "Antigravity's Claude models",
            Pool::Argon => "Antigravity's Gemini 4 Argon",
        }
    }

    /// `name`'s file in state/; a pool's other than Claude's has its name before its last word (antigravity-gemini-until)
    fn file(self, state: &Path, name: &str) -> PathBuf {
        if self == Pool::Claude {
            state.join(name)
        } else {
            state.join(name.replace("antigravity-", &format!("antigravity-{}-", self.key())))
        }
    }

    /// The file that says until when a pool rests after a refusal
    pub fn wait_file(self, state: &Path) -> PathBuf {
        self.file(state, "antigravity-until")
    }

    /// The number a state file holds: 0 when it holds none, nothing when the file is not there
    fn number_in(path: &Path) -> Option<i64> {
        fs::read_to_string(path)
            .ok()
            .map(|text| text.trim().parse::<f64>().map_or(0, |n| n as i64))
    }

    /// The switch is on and no wait of this pool runs at `now`
    pub fn ready(self, state: &Path, now: Timestamp) -> bool {
        state.join("antigravity.on").exists() && self.waits_until(state, now).is_none()
    }

    /// When this pool's wait ends (seconds since 1970), while it is still ahead at `now`
    pub fn waits_until(self, state: &Path, now: Timestamp) -> Option<i64> {
        Self::number_in(&self.wait_file(state)).filter(|until| until * 1000 > now.as_millisecond())
    }

    pub fn rest(self, state: &Path, until: i64, now: Timestamp) -> bool {
        let wait = self.wait_file(state);
        let before = Self::number_in(&wait).unwrap_or(0);
        let _ = fs::write(wait, format!("{}\n", before.max(until)));
        self.no_miss(state);
        let said = self.file(state, "antigravity-said");
        let new = Self::number_in(&said) != Some(until);
        let _ = fs::write(said, format!("{until}\n"));
        before * 1000 <= now.as_millisecond() && new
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
