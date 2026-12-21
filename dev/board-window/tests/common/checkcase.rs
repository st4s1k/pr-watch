use super::{flight, runner, saved};
use prw_dev::reader::flight::{Flight, InFlight};
use prw_dev::reader::items::{Kind, Priority, Size};
use prw_dev::reader::runner::State;
use prw_dev::reader::shipping::{Ship, StageState};
use prw_dev::reader::stages::{Stage, StageName};
use serde_json::{json, Value};

pub fn in_check(item: &str) -> Flight {
    Flight {
        item: item.into(),
        commit: "3fa91c2".into(),
        pushed: None,
        size: Some(Size::M),
        kind: Some(Kind::Behaviour),
        units: Some(1.1),
        usual: Some(1.0),
        stages: vec![
            Stage::new(
                StageName::Build,
                StageState::Done,
                "38",
                "min",
                "09:52 – 10:30 · ready",
                38.0,
            ),
            Stage::new(
                StageName::Check,
                StageState::Running,
                "46",
                "min",
                "cargo runs · since 10:31",
                1.0,
            )
            .fraction(0.5)
            .step("cargo"),
            Stage::waits(StageName::Push, "after the check", 1.0),
            Stage::waits(StageName::Release, "next patch", 1.0),
        ],
        since: String::new(),
        by: None,
        release_eta: String::new(),
        check_logs: vec![("cargo tests".into(), "sessions/cargo-3fa91c2.log".into())],
        parts: None,
        step: None,
        priority: Priority::Medium,
        earlier: String::new(),
        source: None,
        estimate: None,
    }
}

pub fn ship(item: &str) -> Ship {
    Ship {
        commit: "3fa91c2".into(),
        title: item.into(),
        check: StageState::Running,
        push: StageState::Waits,
        release: StageState::Waits,
        version: String::new(),
        pushed: None,
        nothing: false,
        shipped_in: None,
        later: false,
        parked: false,
        checked: String::new(),
        step: "cargo".into(),
        secs: Some(46 * 60),
        cut: None,
        wait: String::new(),
    }
}

pub fn read_in_check(f: Flight) -> Value {
    let mut r = saved();
    let title = f.item.clone();
    runner(&mut r, "refactor", |x| {
        x.running = true;
        x.state = State::Shipping;
        x.paused = None;
        x.building = None;
        x.ship = Some(ship(&title));
    });
    flight(&mut r, "refactor", |x| *x = InFlight::Item(Box::new(f)));
    r["sessions"]["runner"] = json!([]);
    r
}

pub fn just_building(item: &str, priority: Priority) -> Flight {
    Flight {
        item: item.into(),
        commit: String::new(),
        pushed: None,
        size: None,
        kind: None,
        units: None,
        usual: None,
        stages: vec![Stage::new(
            StageName::Build,
            StageState::Running,
            "–",
            "",
            "",
            1.0,
        )],
        since: "01:41".into(),
        by: None,
        release_eta: String::new(),
        check_logs: vec![],
        parts: None,
        step: None,
        priority,
        earlier: String::new(),
        source: None,
        estimate: None,
    }
}
