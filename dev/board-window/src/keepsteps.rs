use crate::gate::{keep_line, pace_ms};
use crate::reader::gaterule::Mode;
use crate::reader::usage::Usage;
use jiff::tz::TimeZone;
use num_traits::ToPrimitive;
use serde_json::{json, Value};

pub struct Step {
    pub from: f64,
    pub to: f64,
    pub y: f64,
}

impl Step {
    pub fn json(&self) -> Value {
        json!({ "from": self.from, "to": self.to, "y": self.y })
    }
}

pub fn keep_steps(u: &Usage, tz: &TimeZone) -> Option<Vec<Step>> {
    let flat = keep_line(u)?;
    let from = match u.gate.mode {
        Mode::Workdays => {
            let pace = pace_ms(u, tz)?;
            pace.x(pace.now.to_f64()?).max(0.0)
        }
        Mode::Whole | Mode::Calendar => 0.0,
    };
    Some(vec![Step {
        from,
        to: 100.0,
        y: flat,
    }])
}

pub fn steps_in(steps: &[Step], from: f64, to: f64) -> Vec<Step> {
    steps
        .iter()
        .filter(|st| st.to > from && st.from < to)
        .map(|st| Step {
            from: st.from.max(from),
            to: st.to.min(to),
            y: st.y,
        })
        .collect()
}
