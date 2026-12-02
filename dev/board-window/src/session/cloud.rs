use super::sourcefile::SourceFile;
use super::World;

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
        w: &mut dyn World,
        t: &CloudTask,
        (answer, ends, item): (&str, &str, &str),
    ) -> CloudEnd {
        let start = w.cloud_start(&t.task);
        let Some(link) = Self::link_of(&start.said) else {
            return if start.names_app() {
                CloudEnd::NeedsApp
            } else {
                CloudEnd::Blocked(start.words())
            };
        };
        w.write(&format!("{answer}.source"), &SourceFile::cloud(&link));
        let started = format!("{}\n", w.seconds());
        w.write(&format!("{answer}.cloud"), &started);
        w.say(&format!("  build session: cloud {link} on {}", t.branch));
        let (mut waited, limit) = (0.0, t.wait_minutes * 60.0);
        let mut peak = 0;
        let end = loop {
            peak = peak.max(w.ram_used().unwrap_or(0));
            if let Some(end) = Self::tip_end(w, &t.branch) {
                break end;
            }
            if w.came(ends) || (!item.is_empty() && w.item_parked(item)) {
                break CloudEnd::Stopped;
            }
            if waited >= limit {
                w.say(&format!("  build session: cloud session silent, {link}"));
                break CloudEnd::Silent;
            }
            w.sleep(LOOK);
            waited += LOOK_SECONDS;
        };
        w.write(&format!("{answer}.cloud"), "");
        if peak > 0 {
            w.write(&format!("{answer}.ram"), &format!("{peak}\n"));
        }
        end
    }

    pub fn names_macos(why: &str) -> bool {
        why.to_lowercase().contains("macos")
    }

    fn tip_end(w: &mut dyn World, branch: &str) -> Option<CloudEnd> {
        let (parent, message) = w.cloud_tip(branch)?;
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
