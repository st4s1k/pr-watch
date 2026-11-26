use crate::control::builder::LaneBuilder;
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
    pub builder: u32,
}

impl Lane {
    pub fn of(lane: &str, builder: &str, who: &str, folder: &str) -> Lane {
        let state = Self::state_of(lane);
        let n = if state == "tools" {
            1
        } else {
            builder.parse::<u32>().unwrap_or(1).max(1)
        };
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
            LaneBuilder::folders(dev, n)
        } else {
            (dev.to_string(), fix.to_string())
        };
        Lane {
            dev,
            fix,
            builder: n,
            env: lane.to_string(),
            who: if who.is_empty() {
                Self::runner(state).to_string()
            } else {
                who.to_string()
            },
            tag: LaneBuilder::tag(state, n),
            marks: LaneBuilder::marks(own, state, n),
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

    fn runner(state: &str) -> &'static str {
        LANES
            .iter()
            .take(RUNNERS)
            .find(|l| l.1 == state)
            .map_or(LANES[0].3, |l| l.3)
    }
}
