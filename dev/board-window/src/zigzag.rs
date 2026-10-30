// Where the week goes from now if builds keep coming: the twin of devboard/hooks/zigzag.ts zigzag and budget.ts weekPath
// (the maintainer, 2026-10-14: "worst case scenario is usage going straight up ... and then flatline until it reaches
// resume line, and then again up, zig-zagging"). It climbs at this week's usual pace up to the pause line, waits there
// until the resume line reaches it, climbs again, and so on; in the week's last 12 h, or with the gate off, it climbs
// straight on. Where it reaches 100 % is where the week runs out. While builds wait now, its first part is flat. Same
// float order as the TypeScript, so the numbers agree. x in % of the week's time, y in % of the week used.
use crate::budget::{budget_plan, climb_rate};
use crate::curve::{first_x, pause_y, shape_of, HOUR};
use crate::gate::{mode_now, own_mode, points_of, resume_of, At};
use crate::read::points;
use jiff::tz::TimeZone;
use serde_json::Value;

const ON: f64 = 1e-7; // a number this near a line, in % of the week used, is on it (a search ends to 1e-9)
const STEP: f64 = 0.5; // x, in % of the week's time, between the points along a curve

/// The week from now
pub struct Zig {
    pub path: Vec<At>,      // from now: each turn, the last where it ends
    pub out: Option<f64>,   // where it reaches 100 %; none when not before the reset
    pub meets: Option<f64>, // where it first reaches the pause line; none when it does not
    pub waits: bool,        // builds wait now: it starts flat
}

/// The zig-zag from now; none with no pace read yet
fn zigzag(u: &Value) -> Option<Zig> {
    let s = &u["series"];
    let pts = points(&s["points"]);
    let rate = climb_rate(&pts)?;
    let first = *pts.last()?;
    let k = rate / HOUR; // % used per % of time
    let (sh, from) = (shape_of(u), s["from"].as_f64().unwrap_or(0.0));
    let opens = s["opens"].as_f64().unwrap_or(100.0);
    let (pause, resume) = (points_of(u), resume_of(u));
    let pause_l = |x: f64| pause_y(&sh, from, x, 0.0); // the pause line, and the resume line under it
    let resume_l = |x: f64| pause_y(&sh, from, x, pause - resume);
    let on = mode_now(u) == "calendar";
    let holds = |x: f64| on && x < opens; // the gate holds before the week's last 12 h
    let reaches = |line: &dyn Fn(f64) -> f64, y: f64, at: f64| {
        first_x(|x| line(x) >= y - ON, at, 100.0).unwrap_or(f64::INFINITY) // where a line gets to y
    };
    let [mut x, mut y] = first;
    let mut path: Vec<At> = vec![[x, y]];
    let mut held = holds(x)
        && if u["gate_held"] == true {
            y > resume_l(x) + ON
        } else {
            y >= pause_l(x) - ON
        };
    let mut zig = Zig {
        path: vec![],
        out: None,
        meets: None,
        waits: held,
    };
    let mut n = 0;
    while n < 1000 && x < 100.0 && y < 100.0 {
        n += 1;
        if held && holds(x) {
            if resume < pause {
                x = reaches(&resume_l, y, x).min(opens).min(100.0); // flat till the resume line
            } else {
                // no gap, or the resume line off: flat till the pause line, then on it
                let flat = reaches(&pause_l, y, x).min(opens).min(100.0);
                if flat > x + 1e-9 {
                    x = flat; // none where it meets the line: it sits on it already
                    path.push([x, y]);
                }
                if holds(x) {
                    // on it, along the curve to where it reaches 100 % or the last 12 h
                    let end = reaches(&pause_l, 100.0, x).min(opens).min(100.0);
                    let mut t = x + STEP;
                    while t < end {
                        path.push([t, pause_l(t)]);
                        t += STEP;
                    }
                    x = end;
                    y = if pause_l(x) >= 100.0 - ON {
                        100.0
                    } else {
                        pause_l(x)
                    };
                }
            }
            if path.last().is_some_and(|p| p[0] < x) {
                path.push([x, y]);
            }
            held = false;
            if y >= 100.0 {
                break;
            }
            continue;
        }
        let hit = if holds(x) {
            first_x(|t| y + k * (t - x) >= pause_l(t) - ON, x, opens.min(100.0))
                .unwrap_or(f64::INFINITY) // where it meets the pause line
        } else {
            f64::INFINITY
        };
        let full = x + (100.0 - y) / k; // where it reaches 100 %
        let end = full
            .min(if hit >= x { hit } else { f64::INFINITY })
            .min(if holds(x) { opens } else { f64::INFINITY })
            .min(100.0);
        y = if end == full {
            100.0
        } else if end == hit {
            pause_l(end) // on the line where it meets it
        } else {
            y + k * (end - x)
        };
        x = end;
        path.push([x, y]);
        if end == hit {
            held = true;
            zig.meets.get_or_insert(x);
        }
    }
    if y >= 100.0 {
        zig.out = Some(x);
    }
    zig.path = path;
    Some(zig)
}

/// The week from now as the charts draw it: with the builds' own line (budget, rate, auto) the plan's (it never waits nor
/// meets a pause line: the builds do, on their own line), else the zig-zag. A rate's line goes on at today's slope past
/// its day's end: tomorrow's starts again at the builds' real use, so the picture is an upper bound
pub fn week_path(u: &Value, room: &Value, tz: &TimeZone) -> Option<Zig> {
    if !own_mode(u) {
        return zigzag(u);
    }
    let plan = budget_plan(u, room, tz)?;
    Some(Zig {
        path: plan.path,
        out: plan.out,
        meets: None,
        waits: false,
    })
}
