//! Settings › Usage's chart drawn: prw-usage's `chart` (the week's and the day's lines) as two SVG pictures with the
//! words under them. The budget line is dashed amber with "budget" on it, the go-on line (the resume row on) dashed
//! green, the use so far a green line over its area with a dot and "now 6 %", the zig-zag from now at PR Watch's usual
//! pace dotted, a ring where passes pause and where they go on, the red dashed line where the week runs out and the thin
//! grey dashed one where the budget line catches up with the use. Each time on top of its line, the later one a row up
//! when they would touch.
use prw_core::html::Html;
use serde_json::{json, Value};

/// The picture's size, its plot, a row of times, how near two times may be.
const WIDTH: f64 = 560.0;
const LEFT: f64 = 44.0;
const RIGHT: f64 = 552.0;
const BOTTOM: f64 = 118.0;
const ROW: f64 = 14.0;
const TOUCH: f64 = 52.0;

/// A number as the picture writes it: to a hundredth.
fn num(value: f64) -> String {
    format!("{}", (value * 100.0).round() / 100.0)
}

fn pair(point: &Value) -> Option<(f64, f64)> {
    Some((point[0].as_f64()?, point[1].as_f64()?))
}

fn pairs(points: &Value) -> Vec<(f64, f64)> {
    points
        .as_array()
        .map(|points| points.iter().filter_map(pair).collect())
        .unwrap_or_default()
}

/// A time of the picture: where it hangs, its words and its colour.
struct Time {
    x: f64,
    text: String,
    colour: &'static str,
    row: usize,
}

/// Each time on top of its line, the later one a row up when they would touch.
fn times(view: &Value, x: &dyn Fn(f64) -> f64) -> (Vec<Time>, usize) {
    let mut found: Vec<Time> = [("out", "var(--red)"), ("catch", "var(--muted)")]
        .into_iter()
        .filter_map(|(key, colour)| {
            let mark = &view[key];
            Some(Time {
                x: x(mark["x"].as_f64()?),
                text: mark["time"].as_str()?.to_string(),
                colour,
                row: 0,
            })
        })
        .collect();
    found.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut rows: Vec<Vec<f64>> = Vec::new();
    for time in &mut found {
        let free = rows
            .iter()
            .position(|row| row.iter().all(|other| (other - time.x).abs() >= TOUCH));
        time.row = free.unwrap_or_else(|| {
            rows.push(Vec::new());
            rows.len() - 1
        });
        rows[time.row].push(time.x);
    }
    (found, rows.len())
}

fn polyline(points: &[(f64, f64)], draw: &dyn Fn(f64, f64) -> String, style: &str) -> String {
    let at: Vec<String> = points.iter().map(|(x, y)| draw(*x, *y)).collect();
    format!(
        "<polyline points=\"{}\" fill=\"none\" {style}/>",
        at.join(" ")
    )
}

/// One view's picture.
fn svg(view: &Value) -> String {
    let x = |at: f64| LEFT + at / 100.0 * (RIGHT - LEFT);
    let (found, count) = times(view, &x);
    let top = 12.0 + count as f64 * ROW;
    let (ymin, ymax) = (
        view["ymin"].as_f64().unwrap_or(0.0),
        view["ymax"].as_f64().unwrap_or(1.0),
    );
    let y = |value: f64| BOTTOM - (value - ymin) / (ymax - ymin) * (BOTTOM - top);
    let spot = |px: f64, py: f64| format!("{},{}", num(x(px)), num(y(py)));
    let mut out = String::new();
    // the grid, its labels, the days or hours under it
    for tick in view["xticks"].as_array().into_iter().flatten() {
        let at = x(tick["x"].as_f64().unwrap_or(0.0));
        out += &format!(
            "<line x1=\"{0}\" y1=\"{top}\" x2=\"{0}\" y2=\"{BOTTOM}\" stroke=\"var(--line)\" opacity=\".5\"/><text x=\"{1}\" y=\"{2}\" fill=\"var(--muted)\">{3}</text>",
            num(at), num(at + 6.0), BOTTOM + 16.0, Html::escape(tick["label"].as_str().unwrap_or(""))
        );
    }
    for tick in view["yticks"].as_array().into_iter().flatten() {
        let value = tick.as_f64().unwrap_or(0.0);
        let faint = if value == ymin { "" } else { " opacity=\".5\"" };
        out += &format!(
            "<line x1=\"{LEFT}\" y1=\"{0}\" x2=\"{RIGHT}\" y2=\"{0}\" stroke=\"var(--line)\"{faint}/><text x=\"{1}\" y=\"{2}\" fill=\"var(--muted)\" text-anchor=\"end\">{value} %</text>",
            num(y(value)), LEFT - 6.0, num(y(value) + 4.0)
        );
    }
    let budget = pairs(&view["budget"]);
    if !budget.is_empty() {
        out += &polyline(
            &budget,
            &spot,
            "stroke=\"var(--amber)\" stroke-width=\"2\" stroke-dasharray=\"6 5\"",
        );
        let (bx, by) = budget[(budget.len() - 1) * 4 / 5]; // clear of the times at the line's end
        out += &format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--amber)\" text-anchor=\"middle\">budget</text>",
            num(x(bx)),
            num(y(by) - 8.0)
        );
    }
    let resume = pairs(&view["resume"]);
    if !resume.is_empty() {
        out += &polyline(
            &resume,
            &spot,
            "stroke=\"var(--green)\" stroke-width=\"1.5\" stroke-dasharray=\"6 5\"",
        );
    }
    let used = pairs(&view["used"]);
    if let (Some(first), Some(last)) = (used.first(), used.last()) {
        out += &format!(
            "<polygon points=\"{} {},{BOTTOM} {},{BOTTOM}\" fill=\"var(--green)\" opacity=\".18\"/>",
            used.iter().map(|(px, py)| spot(*px, *py)).collect::<Vec<_>>().join(" "),
            num(x(last.0)), num(x(first.0))
        );
        out += &polyline(&used, &spot, "stroke=\"var(--green)\" stroke-width=\"2.5\"");
    }
    let now = pair(&view["now"]);
    if let Some(catch) = view["catch"]["x"].as_f64() {
        let line = num(y(view["catch"]["y"].as_f64().unwrap_or(0.0)));
        out += &format!(
            "<line x1=\"{}\" y1=\"{line}\" x2=\"{}\" y2=\"{line}\" stroke=\"var(--muted)\" stroke-width=\"1\" stroke-dasharray=\"4 4\"/>",
            num(x(now.map_or(0.0, |(nx, _)| nx))), num(x(catch))
        );
    }
    let zig = pairs(&view["zig"]);
    if !zig.is_empty() {
        out += &polyline(
            &zig,
            &spot,
            "stroke=\"var(--text)\" stroke-width=\"1.5\" stroke-dasharray=\"1.5 3\"",
        );
    }
    for time in &found {
        out += &format!(
            "<line x1=\"{0}\" y1=\"{top}\" x2=\"{0}\" y2=\"{BOTTOM}\" stroke=\"{1}\" stroke-width=\"1\" stroke-dasharray=\"3 3\"/><text x=\"{0}\" y=\"{2}\" fill=\"{1}\" text-anchor=\"{3}\">{4}</text>",
            num(time.x), time.colour, 12.0 + (count - 1 - time.row) as f64 * ROW - 2.0,
            if time.x > RIGHT - 34.0 { "end" } else { "middle" }, Html::escape(&time.text)
        );
    }
    for ring in view["rings"].as_array().into_iter().flatten() {
        out += &format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"3.5\" fill=\"none\" stroke=\"var(--amber)\" stroke-width=\"1.5\"/>",
            num(x(ring["x"].as_f64().unwrap_or(0.0))), num(y(ring["y"].as_f64().unwrap_or(0.0)))
        );
    }
    if let Some((nx, ny)) = now {
        out += &format!(
            "<circle cx=\"{0}\" cy=\"{1}\" r=\"4\" fill=\"var(--green)\"/><text x=\"{2}\" y=\"{3}\" fill=\"var(--text)\">now {4} %</text>",
            num(x(nx)), num(y(ny)), num(x(nx) + 8.0), num(y(ny) - 6.0), num(ny)
        );
    }
    let name = Html::escape(view["name"].as_str().unwrap_or(""));
    format!(
        "<svg class=\"uchart\" width=\"{WIDTH}\" height=\"{0}\" viewBox=\"0 0 {WIDTH} {0}\" role=\"img\" aria-label=\"{name}: PR Watch's use against its budget\">{out}</svg>",
        BOTTOM + 24.0
    )
}

/// What the template draws: a picture and its words per view, `pick` the value the dropdown picks it by.
pub fn views(chart: &Value) -> Value {
    let one = |pick: &str, view: &Value| {
        let texts: Vec<Value> = view["texts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|text| json!({"text": text, "out": text.starts_with("runs out")}))
            .collect();
        json!({"pick": pick, "svg": svg(view), "texts": texts})
    };
    json!([one("week", &chart["week"]), one("day", &chart["day"])])
}
