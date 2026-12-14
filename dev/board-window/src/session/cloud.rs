use super::clock::Clock;
use super::config::SessionConfig;
use super::sessions::Sessions;
use super::sourcefile::SourceFile;
use super::state::SessionState;

pub const BLOCKER: &str = "Cloud needs the Claude GitHub App on st4s1k/pr-watch (github.com/apps/claude): the maintainer installs it.";
const LOOK: u64 = 60;
const LOOK_SECONDS: f64 = 60.0;
const LINK: &str = "https://claude.ai/code/session_";

#[derive(Clone, Debug, PartialEq)]
pub struct CloudTask {
    pub task: String,
    pub branch: String,
    pub wait_minutes: f64,
}

#[derive(Debug, PartialEq)]
pub enum CloudEnd {
    Built(String),
    Failed(String),
    NeedsApp,
    Blocked(String),
    Silent,
    Stopped,
}

pub struct Cloud;

impl Cloud {
    pub fn run(
        clock: &dyn Clock,
        state: &dyn SessionState,
        config: &dyn SessionConfig,
        sessions: &dyn Sessions,
        t: &CloudTask,
        (answer, ends, item): (&str, &str, &str),
    ) -> (CloudEnd, u64) {
        let start = sessions.cloud_start(&t.task);
        let Some(link) = Self::link_of(&start.said) else {
            let end = if start.names_app() {
                CloudEnd::NeedsApp
            } else {
                CloudEnd::Blocked(start.words())
            };
            return (end, 0);
        };
        state.write(&format!("{answer}.source"), &SourceFile::cloud(&link));
        let worker = config.worker_key();
        let started = if worker.is_empty() {
            format!("{}\n", clock.seconds())
        } else {
            format!("{}\n{worker}\n", clock.seconds())
        };
        state.write(&format!("{answer}.cloud"), &started);
        state.say(&format!("  build session: cloud {link} on {}", t.branch));
        let (mut waited, limit) = (0.0, t.wait_minutes * 60.0);
        let mut peak = 0;
        let end = loop {
            peak = peak.max(config.ram_used().unwrap_or(0));
            if let Some(end) = Self::tip_end(sessions, &t.branch) {
                break end;
            }
            if state.came(ends) || (!item.is_empty() && state.item_parked(item)) {
                break CloudEnd::Stopped;
            }
            if waited >= limit {
                state.say(&format!("  build session: cloud session silent, {link}"));
                break CloudEnd::Silent;
            }
            clock.sleep(LOOK);
            waited += LOOK_SECONDS;
        };
        state.write(&format!("{answer}.cloud"), "");
        (end, peak)
    }

    pub fn names_macos(why: &str) -> bool {
        why.to_lowercase().contains("macos")
    }

    fn tip_end(sessions: &dyn Sessions, branch: &str) -> Option<CloudEnd> {
        let (parent, message) = sessions.cloud_tip(branch)?;
        let last = message
            .lines()
            .rev()
            .map(str::trim)
            .find(|line| !line.is_empty())?;
        match last.split_once(' ') {
            None if last == "READY" && !parent.is_empty() => Some(CloudEnd::Built(parent)),
            None if last == "FAILED" => Some(CloudEnd::Failed(String::new())),
            Some(("FAILED", why)) => Some(CloudEnd::Failed(why.trim().to_string())),
            _ => None,
        }
    }

    fn link_of(out: &str) -> Option<String> {
        let uploads = ["bundle", "Not uploading"]
            .iter()
            .any(|word| out.to_lowercase().contains(&word.to_lowercase()));
        let from = out.find(LINK).filter(|_| !uploads)?;
        let rest = &out[from + LINK.len()..];
        let id = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        (id > 0).then(|| out[from..from + LINK.len() + id].to_string())
    }
}
