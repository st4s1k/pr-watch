use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
#[cfg(any(test, feature = "mocks"))]
use std::sync::atomic::{AtomicUsize, Ordering};

use prw_types::clock;
use prw_types::conversationid::ConversationId;

use super::logentry::LogEntry;
use super::logwho::LogWho;
use super::Cli;

#[cfg(any(test, feature = "mocks"))]
static LISTED: AtomicUsize = AtomicUsize::new(0);
#[cfg(any(test, feature = "mocks"))]
static OPENED: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionLog {
    cli: Cli,
    path: PathBuf,
}

impl SessionLog {
    pub fn of(cli: Cli, folder: &Path, id: &ConversationId) -> Option<Self> {
        let path = cli.conversation_log(folder, id).or_else(|| {
            (cli == Cli::Claude)
                .then(|| Self::claude_by_id(id))
                .flatten()
        })?;
        Some(Self { cli, path })
    }

    pub fn at(cli: Cli, path: impl Into<PathBuf>) -> Self {
        Self {
            cli,
            path: path.into(),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn cli(&self) -> Cli {
        self.cli
    }

    pub fn entries(&self) -> Vec<LogEntry> {
        fs::read_to_string(&self.path)
            .ok()
            .map_or_else(Vec::new, |text| Self::parse(self.cli, &text))
    }

    pub fn tail_entries(&self, limit: u64) -> Vec<LogEntry> {
        let Some(text) = Self::read_tail(&self.path, limit) else {
            return Vec::new();
        };
        Self::parse(self.cli, &text)
    }

    pub fn last_answer(&self) -> Option<String> {
        self.entries()
            .into_iter()
            .rev()
            .find(|entry| entry.who == LogWho::Model && !entry.text.is_empty())
            .map(|entry| entry.text)
    }

    pub fn parse_time(raw: &str) -> Option<i64> {
        let whole = raw.split('.').next()?.trim_end_matches('Z');
        clock::parse(&format!("{whole}Z"))
    }

    pub fn parse(cli: Cli, text: &str) -> Vec<LogEntry> {
        cli.provider().parse_log(text)
    }

    pub fn parse_any(text: &str) -> Vec<LogEntry> {
        let is_agy = text
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .any(|row| {
                matches!(
                    row["type"].as_str(),
                    Some("USER_INPUT" | "PLANNER_RESPONSE" | "GENERIC")
                )
            });
        let cli = if is_agy { Cli::Agy } else { Cli::Claude };
        Self::parse(cli, text)
    }

    fn read_tail(path: &Path, limit: u64) -> Option<String> {
        let mut file = fs::File::open(path).ok()?;
        let end = file.metadata().ok()?.len();
        file.seek(SeekFrom::Start(end.saturating_sub(limit))).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn folders_listed() -> usize {
        LISTED.load(Ordering::SeqCst)
    }

    #[cfg(any(test, feature = "mocks"))]
    pub fn folders_opened() -> usize {
        OPENED.load(Ordering::SeqCst)
    }

    pub fn claude_folders() -> Vec<PathBuf> {
        #[cfg(any(test, feature = "mocks"))]
        LISTED.fetch_add(1, Ordering::SeqCst);
        let Some(dir) = Cli::claude_dir() else {
            return Vec::new();
        };
        fs::read_dir(dir.join("projects"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|folder| folder.path())
            .collect()
    }

    pub fn may_be_elsewhere(cli: Cli) -> bool {
        cli == Cli::Claude
    }

    fn claude_by_id(id: &ConversationId) -> Option<PathBuf> {
        Self::claude_by_ids(&[id]).remove(id.as_str())
    }

    pub fn claude_by_ids(ids: &[&ConversationId]) -> HashMap<String, PathBuf> {
        let names: HashMap<String, &ConversationId> =
            ids.iter().map(|id| (format!("{id}.jsonl"), *id)).collect();
        let mut found = HashMap::new();
        if names.is_empty() {
            return found;
        }
        for folder in Self::claude_folders() {
            #[cfg(any(test, feature = "mocks"))]
            OPENED.fetch_add(1, Ordering::SeqCst);
            for file in fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                if let Some(id) = names.get(&name) {
                    found.entry(id.to_string()).or_insert_with(|| file.path());
                }
            }
            if found.len() == names.len() {
                break;
            }
        }
        found
    }
}
