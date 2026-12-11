use crate::days::days;
use crate::gate::{week_line_path, week_room};
use crate::keepsteps::keep_steps;
use crate::limits::Limits;
use crate::paceview::PaceView;
use crate::read::usage;
use crate::reader::usage::Usage;
use crate::room::Room;
use crate::spend::lift_of;
use crate::zigzag::week_path_with;
use jiff::tz::TimeZone;
use serde_json::{json, Value};

pub struct Chart;

impl Chart {
    pub fn fill(read: &mut Value) {
        Self::fill_in(read, &TimeZone::system());
    }

    pub fn fill_in(read: &mut Value, tz: &TimeZone) {
        let u = usage(read);
        if u.series().is_some() {
            read["usage"]["chart"] = Self::of(read, &u, tz);
        }
        PaceView::fill(read, tz);
    }

    pub fn of(read: &Value, u: &Usage, tz: &TimeZone) -> Value {
        let room = Room::of(read, u, tz);
        let lift = lift_of(read, u, tz);
        let steps = keep_steps(u, tz).map_or(Value::Null, |s| {
            s.iter().map(super::keepsteps::Step::json).collect()
        });
        let days = days(u, &room, lift.as_ref(), tz);
        let path = week_path_with(u, lift.as_ref());
        let out = path.as_ref().and_then(|z| z.out);
        let out_base = lift
            .as_ref()
            .and_then(|_| week_path_with(u, None).and_then(|z| z.out));
        let zig = path.map_or(Value::Null, |z| json!(z.path));
        json!({ "zone": tz.iana_name(), "room": room, "steps": steps, "days": days, "out": out,
            "out_base": out_base, "zig": zig, "week_line": week_line_path(u, tz),
            "week_room": week_room(u, tz).map(|(y, words)| json!({ "y": y, "words": words })),
            "limits": Limits::limits(u, &room, lift.as_ref(), tz) })
    }
}
