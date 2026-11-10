// The week chart's numbers the window makes itself from the read's usage figures, all of usage.chart: where the week runs out (out), the gate's room
// (room.rs), where builds stop as a staircase (keepsteps.rs), the builds' line with the week from now (budget.rs) and each
// day the chart offers (days.rs). The read carries none of them. Pure: the clock is the series' last point and the pace
// line's read time, never the wall clock (the maintainer, 2026-10-29: the chart's numbers are computed in Rust).
use crate::budget::{budget_plan, Plan};
use crate::days::days;
use crate::keepsteps::keep_steps;
use crate::limits::limits;
use crate::read::usage;
use crate::room::room_of;
use crate::zigzag::week_path;
use jiff::tz::TimeZone;
use serde_json::{json, Value};

/// The read with its usage.chart made, in this Mac's time zone
pub fn fill(read: &mut Value) {
    fill_in(read, &TimeZone::system());
}

/// The same in `tz`; nothing when the read has no week series
pub fn fill_in(read: &mut Value, tz: &TimeZone) {
    let u = usage(read);
    if u.series().is_none() {
        return;
    }
    let room = room_of(read, &u, tz);
    let steps = keep_steps(&u, tz).map_or(Value::Null, |s| s.iter().map(|s| s.json()).collect());
    let plan = budget_plan(&u, &room, tz).map_or(json!({}), |p| plan_json(&p));
    let days = days(&u, &room, tz);
    // where the week runs out, from the path the Day view draws, so the card and the red mark agree in every mode
    let path = week_path(&u, &room, tz);
    let out = path.as_ref().and_then(|z| z.out);
    let zig = path.map_or(Value::Null, |z| json!(z.path)); // the week from now, the dotted line on the Usage chart
    read["usage"]["chart"] = json!({ "room": room, "steps": steps, "plan": plan, "days": days, "out": out,
        "zig": zig, "limits": limits(&u, &room, tz) });
}

fn plan_json(p: &Plan) -> Value {
    json!({ "line": p.line, "dot": p.dot, "path": p.path, "out": p.out, "waits": p.waits, "back": p.back, "at": p.at,
        "share": p.share, "free": p.free, "others": p.others })
}
