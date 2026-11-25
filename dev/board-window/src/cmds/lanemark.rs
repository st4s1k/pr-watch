// `lane-mark <lane> <kind> <text>`: the devboard's Mark all seen. That lane's mark of that kind is kept in
// state/lane-<lane>.json (the file the runners and the watchdog write, under the same lock). Twin of
// setLaneMark in runner/ts/lanestate.mjs.
use super::files::update_record;
use crate::cmds::devhome::DevHome;
use crate::error::Error;
use crate::reader::holds::PAUSE_ROWS;
use serde_json::Value;
use std::path::Path;

const KINDS: [&str; 5] = ["seen", "tries", "shipped", "doneSeen", "pause-here"];
pub const USAGE: &str = "usage: lane-mark <lane> <kind> <text>";

/// A lane's mark file, as one type
pub struct LaneMark;

impl LaneMark {
    /// The lane's file in state/: lane-<id>.json once the ids are taken (.lane-ids), else lane-<state name>.json
    pub(crate) fn file_name(state: &Path, lane: &str) -> String {
        let name = if lane.is_empty() || lane == "runner" {
            "queue"
        } else {
            lane
        }; // the features runner is queue
        let moved = state.join(".lane-ids").exists();
        let id = PAUSE_ROWS
            .iter()
            .find(|(_, state)| *state == name)
            .filter(|_| moved)
            .map_or(name, |(id, _)| *id);
        format!("lane-{id}.json")
    }

    pub fn run(tools: &Path, args: &[String]) -> Result<String, Error> {
        let at = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let (lane, kind, text) = (at(0), at(1), at(2));
        if !KINDS.contains(&kind) {
            return Err(Error::Usage(USAGE.into()));
        }
        let state = DevHome::of(&tools).join("state");
        update_record(&state.join(Self::file_name(&state, lane)), |marks| {
            marks.insert(kind.into(), Value::String(format!("{text}\n")));
        })?;
        Ok(String::new())
    }
}
