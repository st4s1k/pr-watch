use jiff::{SignedDuration, Zoned};
use prw_dev::control::holds::Holds;
use prw_dev::reader::doctors::LANES;
use prw_dev::watchdog::sonarnet::{RealSonar, SonarIdle, SonarNet};
use prw_dev::Error;
use std::fs;
use std::path::PathBuf;

struct Idle {
    since: Option<i64>,
    used: Option<i64>,
    scan: bool,
    tests: bool,
    holds: Result<Holds, String>,
    stopped: bool,
    marks: Vec<String>,
    stop_error: Option<&'static str>,
    stops: u32,
    cards: Vec<String>,
    said: Vec<String>,
}

fn all_wait() -> Holds {
    let mut holds = Holds::default();
    for l in LANES.iter().take(5) {
        holds.waiting.insert(l.0.to_string(), "x".into());
    }
    holds
}

fn idle() -> Idle {
    Idle {
        since: Some(0),
        used: Some(7200 - 61 * 60),
        scan: false,
        tests: false,
        holds: Ok(all_wait()),
        stopped: false,
        marks: vec![],
        stop_error: None,
        stops: 0,
        cards: vec![],
        said: vec![],
    }
}

impl SonarIdle for Idle {
    fn now(&mut self) -> i64 {
        7200
    }
    fn since(&mut self) -> Option<i64> {
        self.since
    }
    fn used_at(&mut self) -> Option<i64> {
        self.used
    }
    fn scanning(&mut self) -> bool {
        self.scan
    }
    fn holds(&mut self) -> Result<Holds, Error> {
        self.holds.clone().map_err(Error::Unread)
    }
    fn stopped(&mut self) -> bool {
        self.stopped
    }
    fn idle(&mut self, mark: &str) -> bool {
        self.marks.iter().any(|m| m == mark)
    }
    fn tests_running(&mut self) -> bool {
        self.tests
    }
    fn stop(&mut self) -> Result<(), Error> {
        self.stops += 1;
        self.stop_error
            .map_or(Ok(()), |why| Err(Error::Failed(why.into())))
    }
    fn card(&mut self, text: &str) {
        self.cards.push(text.into());
    }
    fn clock(&mut self) -> String {
        "19:13".into()
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.into());
    }
}

#[test]
fn a_stale_stamp_with_every_lane_waiting_or_idle_stops_it() {
    let mut w = idle();
    for (i, l) in LANES.iter().take(5).enumerate() {
        if i % 2 == 0 {
            w.holds.as_mut().unwrap().waiting.remove(l.0);
            w.marks.push(l.1.to_string());
        }
    }
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 1);
    assert_eq!(w.cards, ["stopped idle at 19:13"]);
    assert_eq!(w.said, ["sonar: stopped idle"]);
}

#[test]
fn a_fresh_stamp_stops_nothing() {
    let mut w = Idle {
        used: Some(7200 - 59 * 60),
        ..idle()
    };
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 0);
}

#[test]
fn a_running_scan_stops_nothing() {
    let mut w = Idle {
        scan: true,
        used: Some(0),
        ..idle()
    };
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 0);
}

#[test]
fn a_building_lane_or_a_running_tests_job_stops_nothing() {
    let mut w = idle();
    w.holds.as_mut().unwrap().waiting.remove(LANES[0].0);
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 0);
    let mut w = Idle {
        tests: true,
        ..idle()
    };
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 0);
}

#[test]
fn no_stamp_counts_from_the_start_and_docker_down_does_nothing() {
    let mut w = Idle {
        used: None,
        since: Some(7200 - 61 * 60),
        ..idle()
    };
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 1);
    let mut w = Idle {
        since: None,
        ..idle()
    };
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 0);
    assert_eq!(w.said, Vec::<String>::new());
}

#[test]
fn a_failed_stop_says_why_and_sets_no_card() {
    let mut w = Idle {
        stop_error: Some("no word"),
        ..idle()
    };
    SonarNet::run(&mut w);
    assert_eq!(w.said, ["sonar: the idle stop failed: no word"]);
    assert_eq!(w.cards, Vec::<String>::new());
}

#[test]
fn a_global_pause_or_the_stopped_file_holds_every_lane() {
    let mut w = idle();
    w.holds = Ok(Holds::default());
    w.holds.as_mut().unwrap().paused.insert(
        "all".into(),
        prw_dev::control::holds::Pause {
            at: "x".into(),
            why: String::new(),
            by_scan: false,
        },
    );
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 1);
    let mut w = idle();
    w.holds = Ok(Holds::default());
    w.stopped = true;
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 1);
}

#[test]
fn an_unread_holds_file_does_not_stop_sonar() {
    let mut w = idle();
    w.holds = Err("state/holds.json does not parse: EOF; fix or delete it".into());
    SonarNet::run(&mut w);
    assert_eq!(w.stops, 0);
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sonar_with_job(name: &str, body: Option<&str>) -> (TempDir, RealSonar) {
    let dir = std::env::temp_dir().join(format!("prw-sonarnet-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = dir.join("state");
    fs::create_dir_all(&state).unwrap();
    if let Some(text) = body {
        fs::write(state.join("tests-job.json"), text).unwrap();
    }
    let sonar = RealSonar::at(&dir);
    (TempDir(dir), sonar)
}

#[test]
fn stale_running_tests_job_is_not_running() {
    let since = (Zoned::now() - SignedDuration::from_hours(4))
        .strftime("%Y-%m-%dT%H:%M:%S")
        .to_string();
    let body = format!(r#"{{"state":"running","since":"{since}"}}"#);
    let (_temp, mut sonar) = sonar_with_job("stale", Some(&body));
    assert!(!sonar.tests_running());
}

#[test]
fn fresh_running_tests_job_is_running() {
    let since = (Zoned::now() - SignedDuration::from_mins(1))
        .strftime("%Y-%m-%dT%H:%M:%S")
        .to_string();
    let body = format!(r#"{{"state":"running","since":"{since}"}}"#);
    let (_temp, mut sonar) = sonar_with_job("fresh", Some(&body));
    assert!(sonar.tests_running());
}

#[test]
fn running_tests_job_without_since_is_not_running() {
    let (_temp, mut sonar) = sonar_with_job("no-since", Some(r#"{"state":"running"}"#));
    assert!(!sonar.tests_running());
}

#[test]
fn missing_broken_or_idle_tests_job_is_not_running() {
    let (_temp, mut sonar) = sonar_with_job("missing", None);
    assert!(!sonar.tests_running());
    let (_temp, mut sonar) = sonar_with_job("broken", Some("{not json"));
    assert!(!sonar.tests_running());
    let (_temp, mut sonar) = sonar_with_job("idle", Some(r#"{"state":"idle"}"#));
    assert!(!sonar.tests_running());
}
