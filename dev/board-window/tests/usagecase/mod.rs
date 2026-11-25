// What the usage tests of the Rust commands share (usageseries.rs, usagefigures.rs): a temp tools folder and home under the
// target's tmp folder, a fixed clock (Wednesday 2026-07-15 14:00 in Berlin, two weeks from any change of the clocks) and a
// stand-in for Anthropic: never the live state/, no network, no Keychain.
#![allow(dead_code)] // each test file uses some of these

use jiff::tz::TimeZone;
use jiff::Timestamp;
use prw_dev::cmds::usage::World;
use prw_dev::Error;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const MIN: i64 = 60_000;
pub const HOUR: i64 = 60 * MIN;
pub const DAY: i64 = 24 * HOUR;

pub fn tz() -> TimeZone {
    TimeZone::get("Europe/Berlin").unwrap()
}

pub fn now() -> i64 {
    "2026-07-15T14:00:00+02:00"
        .parse::<Timestamp>()
        .unwrap()
        .as_millisecond()
}

/// ISO words in UTC, whole seconds, as the node run writes them
pub fn iso(ms: i64) -> String {
    Timestamp::from_millisecond(ms)
        .unwrap()
        .strftime("%Y-%m-%dT%H:%M:%S+00:00")
        .to_string()
}

/// A world in a fresh tools folder: usage/, state/, sessions/ and the home's .claude/projects
pub struct Case {
    pub dir: PathBuf,
}

impl Case {
    pub fn new(name: &str) -> Case {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("usagecase-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["usage", "state", "sessions", "home/.claude/projects"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        Case { dir }
    }

    pub fn world(&self, fetch: impl Fn() -> Result<Value, Error> + 'static) -> World {
        World {
            tools: self.dir.clone(),
            claude: self.dir.join("home/.claude"),
            tz: tz(),
            fetch: Box::new(fetch),
            kind: Box::new(|| None),
        }
    }

    pub fn at(&self, part: &str, name: &str) -> PathBuf {
        self.dir.join(part).join(name)
    }

    pub fn write(&self, part: &str, name: &str, value: Value) {
        fs::write(self.at(part, name), value.to_string()).unwrap();
    }

    pub fn read(&self, part: &str, name: &str) -> Value {
        serde_json::from_str(&fs::read_to_string(self.at(part, name)).unwrap()).unwrap()
    }

    /// The series text of a world with no Anthropic, parsed
    pub fn series(&self) -> Value {
        self.series_with(|| Ok(Value::Null))
    }

    pub fn series_with(&self, fetch: impl Fn() -> Result<Value, Error> + 'static) -> Value {
        serde_json::from_str(&self.world(fetch).series_text(now())).unwrap()
    }

    /// The figures text of a world with no Anthropic at `at`, parsed: {"Ok": {...}} or {"Err": "..."}
    pub fn figures(&self, at: i64) -> Value {
        self.figures_with(at, || Ok(Value::Null))
    }

    /// The same with Anthropic made up to answer `fetch`
    pub fn figures_with(
        &self,
        at: i64,
        fetch: impl Fn() -> Result<Value, Error> + 'static,
    ) -> Value {
        serde_json::from_str(&self.world(fetch).figures_text(at)).unwrap()
    }

    /// The same, with the login naming the plan `kind`
    pub fn figures_as(
        &self,
        at: i64,
        kind: Option<&'static str>,
        fetch: impl Fn() -> Result<Value, Error> + 'static,
    ) -> Value {
        let mut world = self.world(fetch);
        world.kind = Box::new(move || kind.map(str::to_string));
        serde_json::from_str(&world.figures_text(at)).unwrap()
    }

    /// The plain run's lines with the login naming the plan `kind`
    pub fn report_as(
        &self,
        kind: Option<&'static str>,
        fetch: impl Fn() -> Result<Value, Error> + 'static,
    ) -> Vec<String> {
        let mut world = self.world(fetch);
        world.kind = Box::new(move || kind.map(str::to_string));
        world
            .report_text(now())
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// The plain run's lines of a world whose Anthropic answers `fetch`
    pub fn report(&self, fetch: impl Fn() -> Result<Value, Error> + 'static) -> Vec<String> {
        self.world(fetch)
            .report_text(now())
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// `usage --gate <args>` at `now()`: its exit status (0 room, 2 a build waits, 1 failed) and the words it said
    pub fn gate(&self, args: &[&str]) -> (i32, String) {
        self.said(&[&["--gate"], args].concat())
    }

    /// `usage <args>` at `now()`: its exit status and the words it printed or said
    pub fn said(&self, args: &[&str]) -> (i32, String) {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        match self.world(|| Ok(Value::Null)).text(&args, now()) {
            Ok(said) => (0, said),
            Err(why) => (why.exit_code(), why.to_string()),
        }
    }

    /// What /usage says now, kept fresh: stamped an hour ahead, so the world takes it without asking Anthropic
    pub fn reading(&self, week: f64, reset: i64, rose: Value) {
        let mut reading = json!({"at": iso(now() + HOUR), "window": 10.0, "window_reset": iso(now() + 2 * HOUR), "week": week, "week_reset": iso(reset)});
        if !rose.is_null() {
            reading["rose"] = rose;
        }
        self.write("usage", "usage-live.json", reading);
    }

    /// The calibration: `per_pct` units in 1 % of the week
    pub fn calibrate(&self, per_pct: f64) {
        self.write("usage", "usage-calibration.json", json!({"at": iso(now()), "week_reset": iso(now() + DAY), "window_reset": iso(now() + HOUR),
            "week_per_pct": per_pct, "window_per_pct": per_pct}));
    }

    /// The log `name` (a session's id, or its subagent's path under it) in the project folder `project`: [when, units]
    /// each, as output tokens (5 units each); the cache dropped
    pub fn log(&self, project: &str, name: &str, spent: &[(i64, f64)]) {
        let lines: Vec<String> = spent.iter().enumerate().map(|(i, (at, units))| {
            json!({"timestamp": iso(*at), "requestId": format!("r{i}"), "message": {"id": format!("m{i}"), "model": "claude-opus", "usage": {"output_tokens": units / 5.0}}}).to_string()
        }).collect();
        let path = self
            .dir
            .join("home/.claude/projects")
            .join(project)
            .join(format!("{name}.jsonl"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, lines.join("\n") + "\n").unwrap();
        let _ = fs::remove_file(self.at("usage", "usage-cache.json"));
    }

    /// A runner session's answer file, its id beside it (sessions/<time>-<label>.txt.sid), named at `at`
    pub fn runner(&self, sid: &str, at: i64, label: &str) {
        let stamp = Timestamp::from_millisecond(at)
            .unwrap()
            .to_zoned(tz())
            .strftime("%Y%m%d-%H%M%S")
            .to_string();
        fs::write(
            self.dir
                .join("sessions")
                .join(format!("{stamp}-{label}.txt.sid")),
            format!("{sid}\n"),
        )
        .unwrap();
    }
}

/// A week of 100000 units, 40 % used: the runners' sessions 40000, PR Watch's 20000, the maintainer's own 40000
pub fn week_with_builds(c: &Case, reset: i64, used: f64) {
    let (clone, tools, checkout) = (
        "-Users-x-pr-watch",
        "-Users-x-pr-watch-tools-wt-runner",
        "-Users-x-tickets--pr-watch-checkouts--a-1",
    );
    c.runner("b1", now() - 2 * DAY, "build");
    c.runner("d1", now() - 2 * DAY, "doctor");
    c.runner("t1", now() - DAY, "build");
    c.runner("old", reset - 7 * DAY - 13 * HOUR, "build"); // named before the week (12 h before it counts)
    c.log(clone, "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log(clone, "b1/subagents/agent-a", &[(now() - DAY, 10000.0)]);
    c.log(clone, "d1", &[(now() - DAY, 5000.0)]);
    c.log(tools, "t1", &[(now() - DAY, 5000.0)]);
    c.log(clone, "me", &[(now() - 3 * DAY / 2, 30000.0)]);
    c.log(clone, "old", &[(now() - 3 * DAY / 2, 10000.0)]);
    c.log(checkout, "p1", &[(now() - DAY, 20000.0)]);
    c.reading(used, reset, Value::Null);
}
