use prw_core::config::Settings;
use prw_types::statedir::StateDir;

pub const QUEUES: [(&str, &str); 2] = [("prs", "PR-review"), ("mine", "My PRs")];
const AT_ONCE_MOST: u64 = 8;
const MAX_WAIT: i64 = 900;
const QUIET_MINUTES: i64 = 5;
pub const MOST: u64 = AT_ONCE_MOST;
pub const ALWAYS_PAST: u64 = 4;
pub const COST_LEAST: u64 = 3;

pub struct Rules {
    pub on: bool,
    pub background: bool,
    pub max_lines: Option<u32>,
    pub max_per_day: Option<u32>,
    pub max_wait: i64,
    pub quiet: i64,
    pub hours: Option<(u32, u32)>,
}

impl Rules {
    fn number(setting: &serde_json::Value, key: &str) -> Option<u64> {
        setting[key].as_u64().filter(|n| *n > 0)
    }

    pub(crate) fn read(state_dir: &StateDir) -> Rules {
        let settings = Settings::of(state_dir);
        let review = settings.setting("auto_review");
        Rules {
            on: settings.auto_review(),
            background: review["background"].as_bool().unwrap_or(true),
            max_lines: settings.review_max_lines(),
            max_per_day: Self::number(&review, "max_per_day").and_then(|n| u32::try_from(n).ok()),
            max_wait: review["max_wait"].as_i64().unwrap_or(MAX_WAIT).max(0),
            quiet: review["quiet_minutes"]
                .as_i64()
                .unwrap_or(QUIET_MINUTES)
                .max(0)
                * 60,
            hours: settings.working_hours(),
        }
    }

    pub(crate) fn too_big(&self, lines: u32) -> Option<String> {
        self.max_lines
            .filter(|max| lines > *max)
            .map(|max| format!("{lines} lines is over the limit of {max} lines"))
    }

    pub(crate) fn auto_on(&self, state_dir: &StateDir, repo: &str) -> bool {
        self.on
            && repo
                .parse()
                .is_ok_and(|name| Settings::of(state_dir).repo_review_on(&name))
    }

    pub(crate) fn mine_on(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).setting("auto_review")["mine"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    pub(crate) fn private_on(&self, state_dir: &StateDir, repo: &str) -> bool {
        self.auto_on(state_dir, repo) && Self::mine_on(state_dir)
    }

    pub(crate) fn at_once(state_dir: &StateDir, queue: &str) -> usize {
        let found = Settings::of(state_dir).setting("auto_review")["at_once"][queue].as_u64();
        usize::try_from(
            found
                .filter(|n| (1..=AT_ONCE_MOST).contains(n))
                .unwrap_or(1),
        )
        .unwrap_or(1)
    }

    pub(crate) fn when_busy(state_dir: &StateDir) -> String {
        match Settings::of(state_dir).setting("auto_review")["when_busy"].as_str() {
            Some(how) if Self::is_way(how) => how.into(),
            _ => "ask".into(),
        }
    }

    pub(crate) fn is_way(how: &str) -> bool {
        matches!(how, "pause" | "add" | "wait")
    }

    pub(crate) fn worker(queue: &str) -> Option<&'static str> {
        QUEUES
            .iter()
            .find(|(name, _)| *name == queue)
            .map(|(_, worker)| *worker)
    }

    pub(crate) fn reviews_in(queue: &str) -> &'static str {
        if queue == "mine" {
            "private reviews of your PRs"
        } else {
            "PR reviews"
        }
    }

    pub fn private_review_on(state_dir: &StateDir, repo: &str) -> bool {
        Self::read(state_dir).private_on(state_dir, repo)
    }
}
