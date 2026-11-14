//! What config.json says about reviews: the Automatic review switch and each repo's own, the limits, how many passes
//! run at once per queue and what the busy question does. Read only, as the page saved them.
use prw_core::config::Settings;
use prw_core::statedir::StateDir;

/// The queues of passes, each with its own workers: `prs` is other people's PRs.
pub const QUEUES: [(&str, &str); 2] = [("prs", "PR-review"), ("mine", "My PRs")];
const AT_ONCE_MOST: u64 = 8;
const MAX_WAIT: i64 = 900;
const QUIET_MINUTES: i64 = 5;
pub const MOST: u64 = AT_ONCE_MOST;
/// A raise to more workers than this asks, with its cost, even when "add" is the kept answer.
pub const ALWAYS_PAST: u64 = 4;
/// Fewer reviews than this known: a cost says "not known yet".
pub const COST_LEAST: u64 = 3;

pub struct Rules {
    pub on: bool,
    /// `auto_review.background`: off, no pass starts by itself (a pass you asked for still does).
    pub background: bool,
    pub max_lines: Option<u32>,
    pub max_per_day: Option<u32>,
    /// Seconds a PR may wait behind smaller ones before it goes ahead of them; 0: smallest first only.
    pub max_wait: i64,
    /// Seconds a pass waits for the author or for the pushes to stop (`quiet_minutes`); 0: no wait.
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
            on: review["on"].as_bool().unwrap_or(true),
            background: review["background"].as_bool().unwrap_or(true),
            max_lines: Self::number(&review, "max_lines").and_then(|n| u32::try_from(n).ok()),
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

    /// Why a PR of `lines` lines does not get a pass, if it is over the size limit.
    pub(crate) fn too_big(&self, lines: u32) -> Option<String> {
        self.max_lines
            .filter(|max| lines > *max)
            .map(|max| format!("{lines} lines is over the limit of {max} lines"))
    }

    /// Automatic review takes the PRs of `repo` by itself: the global switch and the repo's own (on until it is turned
    /// off).
    pub(crate) fn auto_on(&self, state_dir: &StateDir, repo: &str) -> bool {
        let entry = Settings::of(state_dir).setting("repos");
        let own = entry
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| {
                one["name"].as_str() == Some(repo)
                    || one["repo"]
                        .as_str()
                        .is_some_and(|full| full.rsplit('/').next() == Some(repo))
            })
            .and_then(|one| one["auto_review"].as_bool());
        self.on && own.unwrap_or(true)
    }

    /// Private review: your own PRs get a review by themselves (`auto_review.mine.on`, on until it is turned off).
    pub(crate) fn mine_on(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).setting("auto_review")["mine"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    /// Your own PRs of `repo` get a private review by themselves: Automatic review is on for the repo and so is Private
    /// review.
    pub(crate) fn private_on(&self, state_dir: &StateDir, repo: &str) -> bool {
        self.auto_on(state_dir, repo) && Self::mine_on(state_dir)
    }

    /// How many passes of `queue` run at once (1 to 8, 1 unless the settings say more).
    pub(crate) fn at_once(state_dir: &StateDir, queue: &str) -> usize {
        let found = Settings::of(state_dir).setting("auto_review")["at_once"][queue].as_u64();
        usize::try_from(
            found
                .filter(|n| (1..=AT_ONCE_MOST).contains(n))
                .unwrap_or(1),
        )
        .unwrap_or(1)
    }

    /// What a PR sent to the front of a full queue does: `ask`, `pause`, `add` or `wait`.
    pub(crate) fn when_busy(state_dir: &StateDir) -> String {
        match Settings::of(state_dir).setting("auto_review")["when_busy"].as_str() {
            Some(how @ ("pause" | "add" | "wait")) => how.into(),
            _ => "ask".into(),
        }
    }

    /// The queue's name in words, and whether it is one.
    pub(crate) fn worker(queue: &str) -> Option<&'static str> {
        QUEUES
            .iter()
            .find(|(name, _)| *name == queue)
            .map(|(_, worker)| *worker)
    }

    /// The queue's reviews in words, for the cost line.
    pub(crate) fn reviews_in(queue: &str) -> &'static str {
        if queue == "mine" {
            "private reviews of your PRs"
        } else {
            "PR reviews"
        }
    }

    /// Your own PRs of the repo get a private review by themselves.
    pub fn private_review_on(state_dir: &StateDir, repo: &str) -> bool {
        Self::read(state_dir).private_on(state_dir, repo)
    }
}
