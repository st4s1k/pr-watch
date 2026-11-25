// The health look (src/watchdog/healthlook.rs) on made-up problems: a new one that waits for the maintainer told once, the
// watchdog's and the tools' own not told, a cleared one told again, an unreached chat left for the next look, a look at most
// every 10 min, the app's amber and red checks, a failed read said once.
#[path = "common/watchkit.rs"]
mod watchkit;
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

fn told_len(w: &Made) -> usize {
    w.healthlook()["told"].as_array().map_or(0, Vec::len)
}

#[test]
fn a_new_problem_is_told_once() {
    let mut w = Made {
        dev: vec![problem("left", "x: parked", "maintainer")],
        ..world()
    };
    HealthLook::run(&mut w);
    assert_eq!(w.told, ["Health: x: parked since 19:59 · maintainer"]);
    w.now += 600;
    HealthLook::run(&mut w);
    assert_eq!(w.told.len(), 1);
    assert_eq!(told_len(&w), 1);
}

#[test]
fn a_refactor_park_that_waits_for_the_maintainer_is_told() {
    let what = "queue folder: refactor: X: queued → parked (waits for the maintainer: a or b?) by the runner";
    let mut w = Made {
        dev: vec![problem("left", what, "maintainer")],
        ..world()
    };
    HealthLook::run(&mut w);
    assert_eq!(w.told.len(), 1);
    assert!(w.told[0].starts_with("Health: queue folder: refactor: X"));
}

#[test]
fn watchdog_and_tools_problems_are_not_told() {
    let mut w = Made {
        dev: vec![problem("a", "x", "watchdog"), problem("b", "y", "tools")],
        ..world()
    };
    HealthLook::run(&mut w);
    assert!(w.told.is_empty());
    assert_eq!(told_len(&w), 0);
}

#[test]
fn a_cleared_problem_leaves_the_file_and_is_told_again() {
    let mut w = Made {
        dev: vec![problem("left", "x", "maintainer")],
        ..world()
    };
    HealthLook::run(&mut w);
    w.now += 600;
    w.dev = vec![];
    HealthLook::run(&mut w);
    assert_eq!(told_len(&w), 0);
    w.now += 600;
    w.dev = vec![problem("left", "x", "maintainer")];
    HealthLook::run(&mut w);
    assert_eq!(w.told.len(), 2);
}

#[test]
fn an_unreached_chat_leaves_it_for_the_next_look() {
    let mut w = Made {
        dev: vec![problem("left", "x", "maintainer")],
        ..world()
    };
    w.tells = [Some("not there".to_string())].into();
    HealthLook::run(&mut w);
    assert!(w.said.iter().any(|l| l.contains("not reached")));
    assert_eq!(told_len(&w), 0);
    w.now += 600;
    HealthLook::run(&mut w);
    assert_eq!(w.told.len(), 2);
    assert_eq!(told_len(&w), 1);
}

#[test]
fn a_look_within_10_min_does_nothing() {
    let mut w = world();
    HealthLook::run(&mut w);
    let first = w.healthlook()["at"].clone();
    w.dev = vec![problem("left", "x", "maintainer")];
    w.now += 300;
    HealthLook::run(&mut w);
    assert!(w.told.is_empty());
    assert_eq!(w.healthlook()["at"], first);
}

#[test]
fn app_checks_amber_and_red_are_told_and_green_is_not() {
    let check = |id: &str, level: &str| json!({"id": id, "name": id, "level": level, "text": format!("{id} is {level} since 19:59")});
    let app = json!({"version": 1, "green": false, "checks": [check("a:g", "green"), check("b:a", "amber"), check("c:r", "red")]});
    let mut w = Made {
        app: Ok(app),
        ..world()
    };
    HealthLook::run(&mut w);
    assert_eq!(w.told.len(), 1);
    assert_eq!(
        w.told[0]
            .lines()
            .filter(|l| l.starts_with("Health: app: "))
            .count(),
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
    assert!(w.told.is_empty());
    assert_eq!(told_len(&w), 0);
}

#[test]
fn a_failed_read_keeps_the_app_checks_already_told() {
    let app = json!({"version": 1, "green": false, "checks": [{"id": "b:a", "name": "b", "level": "amber", "text": "b is amber since 19:59"}]});
    let mut w = Made {
        app: Ok(app),
        ..world()
    };
    HealthLook::run(&mut w);
    assert_eq!(w.told.len(), 1);
    w.app = Err("prw is not found".into());
    w.now += 600;
    HealthLook::run(&mut w);
    w.app = Ok(
        json!({"version": 1, "green": false, "checks": [{"id": "b:a", "name": "b", "level": "amber", "text": "b is amber since 20:09"}]}),
    );
    w.now += 600;
    HealthLook::run(&mut w);
    assert_eq!(w.told.len(), 1); // the blip did not make it new
}
