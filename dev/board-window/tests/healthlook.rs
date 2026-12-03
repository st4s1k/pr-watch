use crate::watchkit;
use prw_dev::control::health::Problem;
use prw_dev::watchdog::healthlook::HealthLook;
use serde_json::json;
use watchkit::*;

fn problem(rule: &str, what: &str, owner: &str) -> Problem {
    Problem {
        rule: rule.into(),
        what: what.into(),
        since: "19:59".into(),
        owner: owner.into(),
        line: format!("{what} since 19:59 · {owner}"),
    }
}

fn problems(w: &Made) -> Vec<serde_json::Value> {
    w.healthlook()["problems"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_new_problem_is_saved_with_its_first_time_and_keeps_it() {
    let mut w = Made {
        dev: vec![problem("left", "x: parked", "maintainer")],
        ..world()
    };
    HealthLook::run(&mut w);
    let first = problems(&w);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["source"], "Dev");
    assert_eq!(first[0]["what"], "x: parked");
    assert_eq!(first[0]["fault"], true);
    w.now += 600;
    HealthLook::run(&mut w);
    assert_eq!(problems(&w), first);
    assert!(w.started.is_empty(), "a look starts no session");
}

#[test]
fn a_dev_session_problem_is_a_fault_because_it_waits_for_someone() {
    let mut w = Made {
        dev: vec![problem("disk", "disk is 91 % full", "dev session")],
        ..world()
    };
    HealthLook::run(&mut w);
    assert_eq!(problems(&w)[0]["fault"], true);
}

#[test]
fn watchdog_and_tools_problems_are_not_saved() {
    let mut w = Made {
        dev: vec![problem("a", "x", "watchdog"), problem("b", "y", "tools")],
        ..world()
    };
    HealthLook::run(&mut w);
    assert_eq!(problems(&w), Vec::<serde_json::Value>::new());
}

#[test]
fn a_cleared_problem_leaves_the_file_and_comes_back_with_a_new_time() {
    let mut w = Made {
        dev: vec![problem("left", "x", "maintainer")],
        ..world()
    };
    HealthLook::run(&mut w);
    let first = problems(&w)[0]["since"].clone();
    w.now += 600;
    w.dev = vec![];
    HealthLook::run(&mut w);
    assert_eq!(problems(&w), Vec::<serde_json::Value>::new());
    w.now += 600;
    w.dev = vec![problem("left", "x", "maintainer")];
    HealthLook::run(&mut w);
    assert_ne!(problems(&w)[0]["since"], first);
}

#[test]
fn a_look_within_10_min_does_nothing() {
    let mut w = world();
    HealthLook::run(&mut w);
    let first = w.healthlook()["at"].clone();
    w.dev = vec![problem("left", "x", "maintainer")];
    w.now += 300;
    HealthLook::run(&mut w);
    assert_eq!(problems(&w), Vec::<serde_json::Value>::new());
    assert_eq!(w.healthlook()["at"], first);
}

#[test]
fn app_checks_amber_and_red_are_saved_and_green_is_not() {
    let check = |id: &str, level: &str| json!({"id": id, "name": id, "level": level, "text": format!("{id} is {level} since 19:59")});
    let app = json!({"version": 1, "green": false, "checks": [check("a:g", "green"), check("b:a", "amber"), check("c:r", "red")]});
    let mut w = Made {
        app: Ok(app),
        ..world()
    };
    HealthLook::run(&mut w);
    let saved = problems(&w);
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0]["source"], "App");
    assert_eq!(saved[0]["what"], "b:a: b:a is amber since 19:59");
    assert_eq!(
        (&saved[0]["fault"], &saved[1]["fault"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(
        HealthLook::problems_of(&w.file("healthlook.json"))
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_failed_read_says_one_line_and_changes_nothing() {
    let mut w = Made {
        app: Err("prw is not found".into()),
        ..world()
    };
    HealthLook::run(&mut w);
    w.now += 600;
    HealthLook::run(&mut w);
    assert_eq!(
        w.said
            .iter()
            .filter(|l| l.as_str() == "watchdog: health: prw is not found")
            .count(),
        1
    );
    assert_eq!(problems(&w), Vec::<serde_json::Value>::new());
}

#[test]
fn a_failed_read_keeps_the_app_problems_already_saved() {
    let app = json!({"version": 1, "green": false, "checks": [{"id": "b:a", "name": "b", "level": "amber", "text": "b is amber since 19:59"}]});
    let mut w = Made {
        app: Ok(app),
        ..world()
    };
    HealthLook::run(&mut w);
    let first = problems(&w);
    w.app = Err("prw is not found".into());
    w.now += 600;
    HealthLook::run(&mut w);
    assert_eq!(problems(&w), first);
    w.app = Ok(
        json!({"version": 1, "green": false, "checks": [{"id": "b:a", "name": "b", "level": "amber", "text": "b is amber since 20:09"}]}),
    );
    w.now += 600;
    HealthLook::run(&mut w);
    assert_eq!(problems(&w)[0]["since"], first[0]["since"]);
}
