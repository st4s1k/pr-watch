// `prw-dev run usage` with no arguments (src/cmds/usage/report.rs and sessions.rs): the lines of the plain run. The second
// line's words are unit-tested in src/cmds/usage/tests/figures.rs; here the whole run on made-up logs, readings and runner sessions.
mod usagecase;

use prw_dev::Error;
use serde_json::{json, Value};
use std::fs;
use usagecase::{iso, now, week_with_builds, Case, DAY, HOUR};

fn none() -> Result<Value, Error> {
    Ok(Value::Null)
}

#[test]
fn the_biggest_list_has_one_row_per_session() {
    let c = Case::new("report-biggest");
    let at = now() - HOUR;
    c.log("clone-a", "aaa", &[(at, 1e6)]);
    c.log("clone-a", "aaa/workflows/wf_1/agent-1", &[(at, 2e6)]);
    c.log("clone-a", "aaa/workflows/wf_2/agent-1", &[(at, 3e6)]);
    c.log("clone-a", "aaa/subagents/agent-9", &[(at, 4e6)]);
    c.log("clone-b", "bbb", &[(at, 5e5)]);
    fs::write(
        c.dir
            .join("home/.claude/projects/clone-a/aaa/custom-title.json"),
        json!({"customTitle": "my-sync"}).to_string(),
    )
    .unwrap();
    let lines = c.report(none);
    let at = lines
        .iter()
        .position(|l| l == "biggest this week:")
        .expect("the heading");
    assert_eq!(
        lines[at + 1],
        "    10.0 M  my-sync · 5.0 M in 2 workflows · 4.0 M in 1 agent"
    );
    assert_eq!(lines[at + 2], "     0.5 M  clone/b session");
    assert_eq!(lines.len(), at + 3);
}

#[test]
fn the_last_line_says_the_builds_own_use() {
    let c = Case::new("report-builds");
    week_with_builds(&c, now() + 7 * DAY / 2, 40.0); // the runners' sessions 40 % of the units, PR Watch's 20 %
    let lines = c.report(none);
    let last = lines.last().unwrap();
    assert!(
        last.starts_with("builds 16.0 % of the week since "),
        "{last}"
    );
    assert!(
        last.ends_with(" (the runners' own sessions) · PR Watch 8.0 %"),
        "{last}"
    );
    assert!(
        lines[0].starts_with("last 5 h ") && lines[0].ends_with(" M units"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains("40 % of the week") && lines[1].ends_with("(live, from Anthropic)"),
        "{}",
        lines[1]
    );
    assert!(lines.iter().any(|l| l.starts_with("per day: ")));
}

#[test]
fn a_plan_with_no_5_hour_window_says_the_week_only() {
    for five in [json!({}), json!({"five_hour": null})] {
        let c = Case::new("report-plan");
        let mut answer = five.clone();
        answer["seven_day"] = json!({"utilization": 99.0, "resets_at": iso(now() + 2 * DAY)});
        let line = c.report(move || Ok(answer.clone()))[1].clone();
        assert!(line.contains("99 % of the week"), "{line}");
        assert!(!line.contains("5 h window"), "{line}");
    }
}

#[test]
fn no_calibration_says_how_to_calibrate() {
    let c = Case::new("report-none");
    c.log("x", "s", &[(now() - HOUR, 1e6)]);
    let lines = c.report(none);
    assert!(
        lines[1].starts_with("  (no calibration: prw-dev run usage --calibrate "),
        "{}",
        lines[1]
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("builds ")),
        "no builds line without a week"
    );
}

#[test]
fn the_last_reading_says_when_it_was_read() {
    let c = Case::new("report-anchor");
    c.calibrate(1000.0);
    let anchor = json!({"at": iso(now() - 10 * 60_000), "window": 5.0, "window_reset": iso(now() - HOUR), "week": 37.0, "week_reset": iso(now() + 3 * DAY)});
    c.write("usage", "usage-anchor.json", anchor);
    let line = c.report(none)[1].clone();
    assert!(
        line.starts_with("  the 5 h window of the last reading has ended · ≈ 37 % of the week"),
        "{line}"
    );
    assert!(
        line.ends_with(" (from the reading of Wed 13:50 on)"),
        "{line}"
    );
}

#[test]
fn two_falls_add_up_in_the_calibration_and_the_calendar_stays() {
    let c = Case::new("report-falls");
    let reset = now() + 7 * DAY / 2;
    c.log(
        "x",
        "s",
        &[(now() - DAY, 100000.0), (now() - HOUR, 10000.0)],
    );
    let fall = |ago: i64, before: f64, after: f64| json!({"at": iso(now() - ago), "before": before, "after": after});
    c.write("state", "usage-refill.json", json!({"week_reset": iso(reset), "falls": [fall(2 * DAY, 30.0, 10.0), fall(12 * HOUR, 25.0, 5.0)]}));
    c.reading(10.0, reset, Value::Null);
    let line = c.report(none)[1].clone();
    assert!(!line.contains("since the refill of"), "{line}");
    assert!(
        line.contains("calendar 50.0 %"),
        "the share of the week since its start: {line}"
    );
    assert_eq!(
        c.read("usage", "usage-calibration.json")["week_per_pct"].as_f64(),
        Some(2200.0)
    ); // 110000 units over 10 % and the 40 given back
}

#[test]
fn an_old_form_refill_file_never_starts_the_week_again() {
    let c = Case::new("report-old-refill");
    let reset = now() + 7 * DAY / 2;
    c.log(
        "x",
        "s",
        &[(now() - DAY, 100000.0), (now() - HOUR, 10000.0)],
    );
    c.write(
        "state",
        "usage-refill.json",
        json!({"at": iso(now() - 12 * HOUR), "week_reset": iso(reset)}),
    );
    c.reading(10.0, reset, Value::Null);
    let line = c.report(none)[1].clone();
    assert!(!line.contains("since the refill of"), "{line}");
    assert!(line.contains("calendar 50.0 %"), "{line}");
    assert_eq!(
        c.read("usage", "usage-calibration.json")["week_per_pct"].as_f64(),
        Some(11000.0)
    ); // the week's 110000 units over its 10 %
}

#[test]
fn auto_says_how_far_under_the_calendar() {
    let c = Case::new("report-auto");
    c.reading(50.0, now() + 7 * DAY / 2, Value::Null);
    c.write("state", "gate.json", json!({"mode": "auto"}));
    c.runner("b1", now() - 3 * DAY, "build");
    c.log("-Users-x-pr-watch", "b1", &[(now() - 2 * DAY, 20000.0)]);
    c.log("-Users-x-pr-watch", "me", &[(now() - 3 * DAY / 2, 30000.0)]);
    let line = c.report(none)[1].clone();
    assert!(
        line.contains(", builds 20.0 % of their 4")
            && line.contains(" % (5.0 % under the calendar)"),
        "{line}"
    );
    assert!(
        !line.contains("no pause") && !line.contains("no limit"),
        "{line}"
    );
}

#[test]
fn an_estimate_on_a_plan_with_no_5_hour_window_says_the_week_only() {
    let c = Case::new("report-estimate-ultra");
    c.calibrate(1000.0);
    let anchor = json!({"at": iso(now() - 10 * 60_000), "window": null, "window_reset": null, "week": 37.0, "week_reset": iso(now() + 3 * DAY), "plan": "ultra", "five_hour": false});
    c.write("usage", "usage-anchor.json", anchor);
    let line = c.report_as(None, none)[1].clone();
    assert!(line.starts_with("  Ultra · ≈ 37 % of the week"), "{line}");
    assert!(!line.contains("5 h"), "{line}");
}
