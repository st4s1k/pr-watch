use crate::control::worker::LaneWorker;
use crate::reader::doctors::{LANES, RUNNERS};

#[derive(Clone)]
pub struct Lane {
    pub env: String,
    pub who: String,
    pub tag: String,
    pub marks: String,
    pub folder: String,
    pub dev: String,
    pub fix: String,
    pub worker: u32,
}

impl Lane {
    pub fn of(lane: &str, worker: &str, who: &str, folder: &str) -> Lane {
        let state = Self::state_of(lane);
        let n = worker.parse::<u32>().unwrap_or(1).max(1);
        let own = match state {
            "queue" | "tools" => "",
            own => own,
        };
        let (dev, fix) = match state {
            "queue" | "tools" => ("dev", "fix"),
            "bugs" => ("bugs", "bugfix"),
            "testfix" => ("testfix", "testfix-fix"),
            _ => ("refactor", "refactor-fix"),
        };
        let (dev, fix) = if n >= 2 {
            LaneWorker::folders(if state == "tools" { state } else { dev }, n)
        } else {
            (dev.to_string(), fix.to_string())
        };
        Lane {
            dev,
            fix,
            worker: n,
            env: lane.to_string(),
            who: if who.is_empty() {
                Self::runner(state).to_string()
            } else {
                who.to_string()
            },
            tag: LaneWorker::tag(state, n),
            marks: LaneWorker::marks(own, state, n),
            folder: if folder.is_empty() {
                crate::read::folder(state).to_string()
            } else {
                folder.to_string()
            },
        }
    }

    pub(crate) fn is_runner(who: &str) -> bool {
        LANES.iter().take(RUNNERS).any(|l| l.3 == who)
    }

    pub(crate) fn state_of(lane: &str) -> &str {
        if matches!(lane, "bugs" | "testfix" | "tools" | "refactor") {
            lane
        } else {
            "queue"
        }
    }

    pub fn tmux(&self) -> String {
        let state = Self::state_of(&self.env);
        let base = LANES
            .iter()
            .take(RUNNERS)
            .find(|l| l.1 == state)
            .map_or(LANES[0].4, |l| l.4);
        LaneWorker::tmux(base, self.worker)
    }

    fn runner(state: &str) -> &'static str {
        LANES
            .iter()
            .take(RUNNERS)
            .find(|l| l.1 == state)
            .map_or(LANES[0].3, |l| l.3)
    }
}

pub fn tree_of(key: &str) -> String {
    let worker = LaneWorker::of_key(key);
    let state = worker.map_or(key, |w| w.row.1);
    let n = worker.map_or(1, |w| w.n);
    if state == "tools" && n < 2 {
        "tools".to_string()
    } else {
        Lane::of(state, &n.to_string(), "", "").dev
    }
}
