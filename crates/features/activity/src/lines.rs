use std::fs;

use prw_core::archivedday::ArchivedDay;
use prw_types::clock;
use prw_types::statedir::StateDir;

pub struct LogFile<'a> {
    pub state_dir: &'a StateDir,
    pub name: &'a str,
}

impl LogFile<'_> {
    pub(crate) fn is_entry(line: &str) -> bool {
        line.len() > 20
            && line.is_char_boundary(20)
            && line.get(..10).and_then(clock::parse).is_some()
            && line.as_bytes()[10] == b'T'
            && line.as_bytes()[19] == b'Z'
            && line.as_bytes()[20] == b' '
    }

    pub fn path(&self) -> Option<std::path::PathBuf> {
        match self.name {
            "events" | "actions" => Some(self.state_dir.log(self.name)),
            "errors" => Some(self.state_dir.db()),
            _ => None,
        }
    }

    pub(crate) fn archived(&self, keep_days: u32, now: i64) -> Vec<String> {
        let mut days: Vec<ArchivedDay> = fs::read_dir(self.state_dir.archive())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| ArchivedDay::packed(&entry.path()))
            .filter(|kept| kept.name == self.name && !kept.expired(now, keep_days))
            .collect();
        days.sort_by(|one, other| one.day.cmp(&other.day));
        days.iter()
            .filter_map(|kept| kept.text().ok())
            .flat_map(|text| Self::entries(&text))
            .collect()
    }

    pub(crate) fn all(&self, keep_days: u32, now: i64) -> Vec<String> {
        let mut lines = self.archived(keep_days, now);
        let today = fs::read(self.state_dir.log(self.name)).unwrap_or_default();
        lines.extend(Self::entries(&String::from_utf8_lossy(&today)));
        lines
    }

    fn entries(text: &str) -> Vec<String> {
        text.lines()
            .filter(|line| Self::is_entry(line))
            .map(String::from)
            .collect()
    }
}

#[cfg(test)]
#[path = "tests/lines.rs"]
mod tests;
