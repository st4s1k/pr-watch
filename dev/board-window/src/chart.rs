// The week chart's numbers the window makes itself from the read's usage figures: where builds stop as a staircase
// (keepsteps.rs) and the builds' line with the week from now (budget.rs), as usage.chart.steps and usage.chart.plan. The
// read carries the rest of usage.chart (the gate's room, each day). Pure: the clock is the series' last point and the
// pace line's read time, never the wall clock (the maintainer, 2026-10-29: the chart's numbers are computed in Rust).
use crate::budget::{budget_plan, Plan};
use crate::keepsteps::keep_steps;
use jiff::tz::TimeZone;
use serde_json::{json, Value};

/// The read with its usage.chart.steps and usage.chart.plan made, in this Mac's time zone
pub fn fill(read: &mut Value) {
    fill_in(read, &TimeZone::system());
}

/// The same in `tz`; none when the read has no week series
pub fn fill_in(read: &mut Value, tz: &TimeZone) {
    let u = &read["usage"];
    if !u["series"].is_object() {
        return;
    }
    let steps = keep_steps(u, tz).map_or(Value::Null, |s| s.iter().map(|s| s.json()).collect());
    let plan = budget_plan(u, &u["chart"]["room"], tz).map_or(json!({}), |p| plan_json(&p));
    read["usage"]["chart"]["steps"] = steps;
    read["usage"]["chart"]["plan"] = plan;
}

fn plan_json(p: &Plan) -> Value {
    json!({ "line": p.line, "dot": p.dot, "path": p.path, "out": p.out, "waits": p.waits, "back": p.back, "at": p.at,
        "share": p.share, "free": p.free, "others": p.others })
}
