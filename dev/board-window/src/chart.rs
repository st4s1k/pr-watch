use crate::budget::budget_plan;
use crate::days::days;
use crate::gate::week_line_path;
use crate::keepsteps::keep_steps;
use crate::limits::Limits;
use crate::read::usage;
use crate::room::Room;
use crate::zigzag::week_path;
use jiff::tz::TimeZone;
use serde_json::{json, Value};

pub struct Chart;

impl Chart {
    pub fn fill(read: &mut Value) {
        Self::fill_in(read, &TimeZone::system());
    }

    pub fn fill_in(read: &mut Value, tz: &TimeZone) {
        let u = usage(read);
        if u.series().is_none() {
            return;
        }
        let room = Room::of(read, &u, tz);
        let steps =
            keep_steps(&u, tz).map_or(Value::Null, |s| s.iter().map(|s| s.json()).collect());
        let plan = budget_plan(&u, &room, tz).map_or(json!({}), |p| p.json());
        let days = days(&u, &room, tz);
        let path = week_path(&u, &room, tz);
        let out = path.as_ref().and_then(|z| z.out);
        let zig = path.map_or(Value::Null, |z| json!(z.path));
        read["usage"]["chart"] = json!({ "room": room, "steps": steps, "plan": plan, "days": days, "out": out,
            "zig": zig, "week_line": week_line_path(&u, tz), "limits": Limits::limits(&u, &room, tz) });
    }
}
