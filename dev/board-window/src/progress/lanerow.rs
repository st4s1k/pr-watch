use super::runningnow::ROOM;
use crate::gatewords::GateWords;
use crate::progress::lines::Lines;
use crate::reader::gateheld::GatePause;
use crate::reader::lanes::Stopped;
use crate::reader::runner::State;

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
            ("waiting", _, Some(idle)) => state.clone_from(idle),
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

    fn stopped_words(s: &Stopped) -> String {
        let why = format!("stopped since {}: {}", s.time, s.why);
        if !s.item.is_empty() && Lines::width(&why) < ROOM - 30 {
            Lines::fit(&format!("{why} (on \""), &s.item, "\")", ROOM)
        } else {
            why
        }
    }

    fn room_wait(p: Option<&GatePause>) -> String {
        p.map_or("Waits for room".into(), |p| GateWords::hold(p).0)
    }
}
