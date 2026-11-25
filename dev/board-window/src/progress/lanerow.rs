// One runner's row for /progress's "Running now" (runningnow.rs): what it does and then a state worth saying, else its state and
// what waits in its list, then the lines only it has.
use super::runningnow::ROOM;
use crate::gatewords::GateWords;
use crate::progress::lines::Lines;
use crate::reader::gateheld::GatePause;
use crate::reader::lanes::Stopped;
use crate::reader::runner::State;

/// A runner as a row needs it: its state, what it does, what waits in its list, its words when it waits for work
/// (`idle`) and the lines only it has (`more`)
pub struct LaneRow<'a> {
    pub state: &'a str,
    pub stopped: Option<&'a Stopped>,
    pub paused: Option<&'a GatePause>,
    pub doing: Vec<String>,
    pub count: usize,
    pub idle: Option<String>,
    pub more: Vec<String>,
}

impl LaneRow<'_> {
    /// A runner's lines: what it does and then a state worth saying, else its state and what waits
    /// ("11 in its list"); then its own lines. `by_you`: the board's Stop stopped everything
    pub fn lines(self, by_you: bool) -> Vec<String> {
        let mut state = match self.state {
            "off" => "not running (start it with prw-dev run start)".to_string(),
            "waiting" => "waiting for an item".to_string(),
            "stopping" => "stops after this item".to_string(),
            "restarting" => "restarts after this item".to_string(),
            _ => String::new(),
        };
        match (self.state, self.stopped, &self.idle) {
            ("stopped", Some(s), _) => state = LaneRow::stopped_words(s),
            ("off", _, _) if by_you => state = "stopped by you".into(),
            ("waiting", _, Some(idle)) => state = idle.clone(),
            ("paused", _, _) => state = LaneRow::room_wait(self.paused),
            _ => {}
        }
        let waits = if self.count > 0 {
            vec![format!("{} in its list", self.count)]
        } else {
            vec![]
        };
        let mut lines = if !self.doing.is_empty() {
            let mut lines = self.doing;
            if !state.is_empty() && self.state != "waiting" {
                lines.push(state);
            }
            lines
        } else {
            std::iter::once(if state.is_empty() {
                "running".to_string()
            } else {
                state
            })
            .chain(waits)
            .collect()
        };
        lines.extend(self.more);
        lines
    }

    /// A runner's state as the lines name it
    pub fn state_word(s: State) -> &'static str {
        match s {
            State::Restarting => "restarting",
            State::Stopped => "stopped",
            State::Off => "off",
            State::Stopping => "stopping",
            State::Paused => "paused",
            State::Building => "building",
            State::Shipping => "shipping",
            State::Running => "running",
            State::Waiting => "waiting",
        }
    }

    /// A runner's stop: since when, why, on which item
    fn stopped_words(s: &Stopped) -> String {
        let why = format!("stopped since {}: {}", s.time, s.why);
        if !s.item.is_empty() && Lines::width(&why) < ROOM - 30 {
            Lines::fit(&format!("{why} (on \""), &s.item, "\")", ROOM)
        } else {
            why
        }
    }

    /// A runner's wait at the gate in words: "Waits for room · 02:10"
    fn room_wait(p: Option<&GatePause>) -> String {
        p.map_or("Waits for room".into(), |p| GateWords::hold(p).0)
    }
}
