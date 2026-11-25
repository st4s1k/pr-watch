// The runner that ships: its names and folders by its lane (LANE).
use crate::control::builder::LaneBuilder;
use crate::reader::doctors::{LANES, RUNNERS};

/// The runner that ships: its lane as LANE names it ("" the feature runner), who it is in a lock ("the bug runner"), its
/// queue.log tag, the lane whose file keeps the last sha it shipped, its queue folder, and the names of its build and fix
/// folders among the work folders (twin of `OWN` and `folders()` in runner/ts/world.mjs)
#[derive(Clone)]
pub struct Lane {
    pub env: String,
    pub who: String,
    pub tag: String,
    pub marks: String,
    pub folder: String,
    pub dev: String,
    pub fix: String,
    pub builder: u32, // this builder's number in its lane: 1, or 2 and up for the lane's other builders
}

impl Lane {
    /// `lane`: LANE; `builder`: BUILDER ("2" and up are a build lane's other builders); `who`: WHO, another name in a lock (a
    /// doctor's push says so); `folder`: the queue folder a park looks in, "" for the lane's own
    pub fn of(lane: &str, builder: &str, who: &str, folder: &str) -> Lane {
        let state = Self::state_of(lane);
        let n = if state == "tools" {
            1
        } else {
            builder.parse::<u32>().unwrap_or(1).max(1)
        }; // the tools runner has one builder
        let own = match state {
            "queue" | "tools" => "", // the tools runner shares the feature runner's mark
            own => own,
        };
        let (dev, fix) = match state {
            "queue" | "tools" => ("dev", "fix"), // the tools runner's ship by hand uses the feature runner's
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

    /// Whether a lock's holder or waiter is one of the runners (any other names itself in its wait: "a doctor waits for …")
    pub(crate) fn is_runner(who: &str) -> bool {
        LANES.iter().take(RUNNERS).any(|l| l.3 == who)
    }

    /// A runner's state name by its lane as LANE names it: its own, and "queue" for the feature runner
    pub(crate) fn state_of(lane: &str) -> &str {
        if matches!(lane, "bugs" | "testfix" | "tools" | "refactor") {
            lane
        } else {
            "queue"
        }
    }

    /// A runner's name in a lock by its lane (twin of `RUNNERS` in hold.ts); a lane that is no runner's is the feature runner
    fn runner(state: &str) -> &'static str {
        LANES
            .iter()
            .take(RUNNERS)
            .find(|l| l.1 == state)
            .map_or(LANES[0].3, |l| l.3)
    }
}
