use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct ShipEnv {
    pub lane: String,
    pub worker: String,
    pub who: String,
    pub work: Option<PathBuf>,
    pub home: PathBuf,
    pub repo: Option<PathBuf>,
    pub git: Option<PathBuf>,
    pub git_timeout_ms: Option<u64>,
    pub coalesce: Option<u64>,
}

impl ShipEnv {
    pub fn from_process() -> ShipEnv {
        let word = |name: &str| std::env::var(name).unwrap_or_default();
        let path = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        ShipEnv {
            lane: word("LANE"),
            worker: word("WORKER"),
            who: word("WHO"),
            work: path("PR_WATCH_WORK"),
            home: PathBuf::from(std::env::var_os("HOME").unwrap_or_default()),
            repo: path("PR_WATCH_REPO"),
            git: path("QUEUE_GIT"),
            git_timeout_ms: std::env::var_os("QUEUE_GIT_TIMEOUT_MS")
                .and_then(|v| v.to_str()?.parse::<u64>().ok())
                .filter(|n| *n > 0),
            coalesce: std::env::var("PRW_TRAIN_COALESCE")
                .ok()
                .and_then(|v| v.parse().ok()),
        }
    }
}
