use serde_json::Value;

pub const SHORTEST_WAIT: i64 = 300;
pub const LONGEST_WAIT: i64 = 7200;

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub week: f64,
    pub week_reset: String,
    pub window: Option<f64>,
    pub window_reset: Option<String>,
    pub kind: Option<String>,
}

pub fn parse(body: &Value, kind: Option<String>) -> Option<Plan> {
    let week = body.get("seven_day")?;
    let window = body.get("five_hour").filter(|window| !window.is_null());
    let reset = |period: &Value| {
        period["resets_at"]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(String::from)
    };
    let used = |period: &Value| match &period["utilization"] {
        Value::Null => Some(0.0),
        number => number.as_f64(),
    };
    Some(Plan {
        week: used(week)?,
        week_reset: reset(week)?,
        window: match window {
            Some(window) => Some(used(window)?),
            None => None,
        },
        window_reset: window.and_then(reset),
        kind,
    })
}

#[cfg(test)]
#[path = "tests/plan.rs"]
mod tests;
