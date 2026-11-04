// `prw-dev run usage --series` (src/cmds/usage/): the week every 15 minutes, its builds' and PR Watch's courses, the live
// week's tenths and a stale reading fetched and kept. Ports of runner/ts/tests/usagegate.test.mjs and usagetenths.test.mjs.
// A temp tools folder and home under the target's tmp folder, a fixed clock (Wednesday 2026-07-15 14:00 in Berlin, two
// weeks from any change of the clocks) and a stand-in for Anthropic: never the live state/, no network, no Keychain.
use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::cmds::usage::{series_text, World};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;

fn tz() -> TimeZone {
    TimeZone::get("Europe/Berlin").unwrap()
}

fn now() -> i64 {
    "2026-07-15T14:00:00+02:00".parse::<Timestamp>().unwrap().as_millisecond()
}

/// ISO words in UTC, whole seconds, as the node run writes them
fn iso(ms: i64) -> String {
    Timestamp::from_millisecond(ms).unwrap().strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

/// A world in a fresh tools folder: usage/, state/, sessions/ and the home's .claude/projects
struct Case {
    dir: PathBuf,
}

impl Case {
    fn new(name: &str) -> Case {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("usageseries-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["usage", "state", "sessions", "home/.claude/projects"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Case { dir }
    }

    fn world(&self, fetch: impl Fn() -> Result<Value, String> + 'static) -> World {
        World { tools: self.dir.clone(), claude: self.dir.join("home/.claude"), tz: tz(), fetch: Box::new(fetch) }
    }

    fn at(&self, part: &str, name: &str) -> PathBuf {
        self.dir.join(part).join(name)
    }

    fn write(&self, part: &str, name: &str, value: Value) {
        fs::write(self.at(part, name), value.to_string()).unwrap();
    }

    fn read(&self, part: &str, name: &str) -> Value {
        serde_json::from_str(&fs::read_to_string(self.at(part, name)).unwrap()).unwrap()
    }

    /// The series text of a world with no Anthropic, parsed
    fn series(&self) -> Value {
        self.series_with(|| Ok(Value::Null))
    }

    fn series_with(&self, fetch: impl Fn() -> Result<Value, String> + 'static) -> Value {
        serde_json::from_str(&series_text(&self.world(fetch), now())).unwrap()
    }

    /// What /usage says now, kept fresh: stamped an hour ahead, so the world takes it without asking Anthropic
    fn reading(&self, week: f64, reset: i64, rose: Value) {
        let mut reading = json!({"at": iso(now() + HOUR), "window": 10.0, "window_reset": iso(now() + 2 * HOUR), "week": week, "week_reset": iso(reset)});
        if !rose.is_null() {
            reading["rose"] = rose;
        }
        self.write("usage", "usage-live.json", reading);
    }

    /// The calibration: `per_pct` units in 1 % of the week
    fn calibrate(&self, per_pct: f64) {
        self.write("usage", "usage-calibration.json", json!({"at": iso(now()), "week_reset": iso(now() + DAY), "window_reset": iso(now() + HOUR),
            "week_per_pct": per_pct, "window_per_pct": per_pct}));
    }

    /// The log `name` (a session's id, or its subagent's path under it) in the project folder `project`: [when, units]
    /// each, as output tokens (5 units each); the cache dropped
    fn log(&self, project: &str, name: &str, spent: &[(i64, f64)]) {
        let lines: Vec<String> = spent.iter().enumerate().map(|(i, (at, units))| {
            json!({"timestamp": iso(*at), "requestId": format!("r{i}"), "message": {"id": format!("m{i}"), "model": "claude-opus", "usage": {"output_tokens": units / 5.0}}}).to_string()
        }).collect();
        let path = self.dir.join("home/.claude/projects").join(project).join(format!("{name}.jsonl"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, lines.join("\n") + "\n").unwrap();
        let _ = fs::remove_file(self.at("usage", "usage-cache.json"));
    }

    /// A runner session's answer file, its id beside it (sessions/<time>-<label>.txt.sid), named at `at`
    fn runner(&self, sid: &str, at: i64, label: &str) {
        let stamp = Timestamp::from_millisecond(at).unwrap().to_zoned(tz()).strftime("%Y%m%d-%H%M%S").to_string();
        fs::write(self.dir.join("sessions").join(format!("{stamp}-{label}.txt.sid")), format!("{sid}\n")).unwrap();
    }
}

/// x of a moment `hours` into the week, in % of it, to 2 decimals
fn x(hours: f64) -> f64 {
    (hours / 168.0 * 100.0 * 100.0).round() / 100.0
}

/// The y at this x of a course
fn at(course: &Value, x: f64) -> f64 {
    let point = course.as_array().unwrap().iter().find(|p| (p[0].as_f64().unwrap() - x).abs() < 1e-9);
    point.unwrap_or_else(|| panic!("no point at {x}")).get(1).unwrap().as_f64().unwrap()
}

fn last(course: &Value) -> (f64, f64) {
    let p = course.as_array().unwrap().last().unwrap();
    (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

#[test]
fn the_series_every_15_minutes_ends_at_the_week() {
    let c = Case::new("series");
    let reset = now() + 7 * DAY / 2; // the week started 84 h ago
    assert_eq!(c.series(), json!({}), "no numbers: nothing to draw");
    c.reading(40.0, reset, Value::Null);
    c.log("x", "s", &[(now() - 2 * DAY, 100000.0), (now() - 3 * HOUR / 2, 300000.0)]);
    let got = c.series();
    let points = &got["points"];
    near(points[1][0].as_f64().unwrap(), x(0.25));
    for (hours, y) in [(0.0, 0.0), (35.0, 0.0), (36.0, 10.0), (82.0, 10.0), (83.0, 40.0)] {
        near(at(points, x(hours)), y);
    }
    let end = last(points);
    near(end.0, 50.0);
    near(end.1, 40.0); // now: the week's 40 %
    near(got["from"].as_f64().unwrap(), 0.0);
    near(got["opens"].as_f64().unwrap(), x(156.0));
    let start = reset - 7 * DAY;
    let days: Vec<String> = (0..7).map(|d| Timestamp::from_millisecond(start + d * DAY).unwrap().to_zoned(tz()).strftime("%a").to_string()).collect();
    assert_eq!(got["days"], json!(days));
    assert_eq!((days[0].as_str(), days[6].as_str()), ("Sun", "Sat"));
    assert_eq!(got["start"].as_str().unwrap().parse::<Timestamp>().unwrap().as_millisecond(), start, "the Day view's hours count from it");
    c.write("state", "usage-refill.json", json!({"at": iso(now() - DAY), "week_reset": iso(reset)}));
    let got = c.series();
    near(got["from"].as_f64().unwrap(), x(60.0)); // after a refill: from it, the replies since
    let (first, end) = (&got["points"][0], last(&got["points"]));
    near(first[0].as_f64().unwrap(), x(60.0));
    near(first[1].as_f64().unwrap(), 0.0);
    near(end.1, 40.0);
}

#[test]
fn the_builds_own_use_is_the_runners_sessions_by_their_ids() {
    let c = Case::new("builds");
    let reset = now() + 7 * DAY / 2; // the week started 84 h ago: now at 50 %
    let (clone, tools, checkout) = ("-Users-x-pr-watch", "-Users-x-pr-watch-tools-wt-runner", "-Users-x-tickets--pr-watch-checkouts--a-1");
    c.runner("b1", now() - 2 * DAY, "build");
    c.runner("d1", now() - 2 * DAY, "doctor");
    c.runner("t1", now() - DAY, "build");
    c.runner("old", reset - 7 * DAY - 13 * HOUR, "build"); // named before the week (12 h before it counts)
    c.log(clone, "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log(clone, "b1/subagents/agent-a", &[(now() - DAY, 10000.0)]);
    c.log(clone, "d1", &[(now() - DAY, 5000.0)]);
    c.log(tools, "t1", &[(now() - DAY, 5000.0)]);
    c.log(clone, "me", &[(now() - 3 * DAY / 2, 30000.0)]); // the maintainer's own, in the clone too
    c.log(clone, "old", &[(now() - 3 * DAY / 2, 10000.0)]);
    c.log(checkout, "p1", &[(now() - DAY, 20000.0)]);
    c.reading(40.0, reset, Value::Null);
    let got = c.series();
    let (points, builds, prwatch) = (&got["points"], &got["builds"], &got["prwatch"]);
    assert_eq!(builds.as_array().unwrap().len(), points.as_array().unwrap().len(), "at the same x");
    assert_eq!(prwatch.as_array().unwrap().len(), points.as_array().unwrap().len());
    near(builds[0][0].as_f64().unwrap(), points[0][0].as_f64().unwrap());
    near(at(builds, x(35.0)), 0.0);
    near(at(builds, x(36.0)), 8.0); // the build, 2 days ago
    near(at(builds, x(60.0)), 16.0); // its subagent, the doctor, the tools build
    assert_eq!((last(builds), last(prwatch), last(points)), ((50.0, 16.0), (50.0, 8.0), (50.0, 40.0)));
    near(at(prwatch, x(35.0)), 0.0);
    near(at(prwatch, x(60.0)), 8.0); // flat after its one reply
}

#[test]
fn the_live_week_gets_its_tenths() {
    let c = Case::new("tenths");
    let reset = now() + (7.0 * DAY as f64 * (1.0 - 0.372)) as i64; // the calendar at 37.2 %
    let rose = json!({"at": iso(now() - HOUR), "to": 37});
    c.calibrate(1000.0);
    c.log("x", "s", &[(now() - 3 * HOUR, 5000.0), (now() - 30 * MIN, 400.0)]);
    c.reading(37.0, reset, Value::Null); // no rise seen yet: 37.0
    near(last(&c.series()["points"]).1, 37.0);
    c.reading(37.0, reset, rose.clone()); // 400 units since 36 → 37: 0.4 %
    near(last(&c.series()["points"]).1, 37.4);
    c.reading(37.0, reset, json!({"at": iso(now() - HOUR), "to": 36})); // it went up to 36, not to this 37
    near(last(&c.series()["points"]).1, 37.0);
    c.log("x", "s", &[(now() - 30 * MIN, 2000.0)]); // 2 % since it went up to 37: stops at x.9
    c.reading(37.0, now() + 3 * DAY, rose);
    near(last(&c.series()["points"]).1, 37.9);
    // the live numbers cannot be read: the last reading's tenths stay (37.4 then, 0.1 since)
    fs::remove_file(c.at("usage", "usage-live.json")).unwrap();
    c.log("x", "s", &[(now() - 50 * MIN, 400.0), (now() - 5 * MIN, 100.0)]);
    c.write("usage", "usage-anchor.json", json!({"at": iso(now() - 10 * MIN), "window": 5.0, "window_reset": iso(now()), "week": 37.0,
        "week_reset": iso(now() + 3 * DAY), "rose": {"at": iso(now() - HOUR), "to": 37}}));
    near(last(&c.series()["points"]).1, 37.5);
}

#[test]
fn a_stale_reading_is_fetched_kept_and_a_refill_noted() {
    let c = Case::new("fetched");
    let reset = now() + 3 * DAY;
    let says = move |week: f64| move || Ok(json!({"five_hour": {"utilization": 1.0, "resets_at": iso(now())}, "seven_day": {"utilization": week, "resets_at": iso(reset)}}));
    let anchor = |week: f64, ago: i64| json!({"at": iso(now() - ago), "window": 5.0, "window_reset": iso(now()), "week": week, "week_reset": iso(reset)});
    c.write("usage", "usage-anchor.json", anchor(36.0, 4 * MIN));
    near(last(&c.series_with(says(37.0))["points"]).1, 37.0); // no live file: Anthropic is asked
    let rose = json!({"at": iso(now() - 2 * MIN), "to": 37}); // up since the reading 4 min before: halfway
    assert_eq!(c.read("usage", "usage-live.json")["rose"], rose);
    assert_eq!(c.read("usage", "usage-anchor.json")["rose"], rose);
    assert_eq!(c.read("usage", "usage-live.json")["at"], json!(iso(now())));
    assert!(!c.at("state", "usage-refill.json").exists(), "37 after 36 is no refill");
    fs::remove_file(c.at("usage", "usage-live.json")).unwrap();
    c.write("usage", "usage-anchor.json", anchor(80.0, 10 * MIN));
    near(last(&c.series_with(says(30.0))["points"]).1, 30.0); // under half of 80: a refill
    let refill = c.read("state", "usage-refill.json");
    assert_eq!((&refill["at"], &refill["week_reset"]), (&json!(iso(now())), &json!(iso(reset))));
    assert_eq!(c.read("usage", "usage-anchor.json")["week"], json!(30.0));
}
