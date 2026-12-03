use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use prw_dev::errors::runner::RunnerErrors;
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn now() -> Zoned {
    date(2026, 10, 26)
        .at(12, 30, 0, 0)
        .to_zoned(TimeZone::system())
        .unwrap()
}

fn stop(why: &str, time: &str, item: &str) -> Value {
    json!({"running": false, "stopped": {"item": item, "why": why, "said": "", "time": time}})
}

fn stuck(key: &str, tone: &str, what: &str, since: &str) -> Value {
    json!({"key": key, "tone": tone, "what": what, "since": since, "minutes": null})
}

#[test]
fn each_of_the_four_runner_errors_is_one_record_with_its_source_and_lane_tools() {
    let d = json!({
        "runner": stop("the build session did not finish", "09:15", "An item."),
        "bugs": {"runner": stop("no result line", "10:00", "A bug.")},
        "not_applied": [{"time": "2026-10-26 11:05", "lane": "testfix", "text": "not queued: fatal: unable to read tree"},
            {"time": "2026-10-26 11:06", "lane": "bugs", "text": "not dropped: x.txt"}, {"time": "2026-10-26 11:07", "lane": "", "text": "not queued: y.item"}],
        "stuck": [stuck("bugs-off", "warning", "1 bug waits: the bug runner is not running", "08:00"), stuck("x", "error", "no time", "")],
    });
    let found = RunnerErrors::of(&d, &now());
    let rows: Vec<Value> = found
        .iter()
        .map(|r| json!([r["source"], r["severity"], r["message"], r["failingSince"]]))
        .collect();
    assert_eq!(
        rows,
        [
            json!([
                "Runner",
                "error",
                "stopped: the build session did not finish",
                "2026-10-26T09:15:00"
            ]),
            json!([
                "Bug runner",
                "error",
                "stopped: no result line",
                "2026-10-26T10:00:00"
            ]),
            json!([
                "Tests runner",
                "error",
                "not queued: fatal: unable to read tree",
                "2026-10-26T11:05:00"
            ]),
            json!([
                "Bug runner",
                "error",
                "not dropped: x.txt",
                "2026-10-26T11:06:00"
            ]),
            json!([
                "Runner",
                "error",
                "not queued: y.item",
                "2026-10-26T11:07:00"
            ]),
            json!([
                "Stuck",
                "warning",
                "1 bug waits: the bug runner is not running",
                "2026-10-26T08:00:00"
            ]),
            json!(["Stuck", "error", "no time", null]),
        ]
    );
    for r in &found {
        let id = r["id"].as_str().unwrap();
        assert!(
            id.len() == 19
                && id.starts_with("runner-")
                && id[7..].bytes().all(|b| b.is_ascii_hexdigit()),
            "{id}"
        );
        assert_eq!(
            json!([r["lane"], r["count"], r["detail"], r["link"]]),
            json!(["tools", 1, null, null])
        );
    }
    assert_eq!(
        found
            .iter()
            .map(|r| r["id"].as_str().unwrap())
            .collect::<BTreeSet<_>>()
            .len(),
        found.len()
    );
    assert_eq!(RunnerErrors::of(&d, &now()), found);
}

#[test]
fn an_id_is_the_one_node_gave_the_same_error() {
    let d = json!({
        "runner": stop("the build session did not finish", "09:15", "An item."),
        "not_applied": [{"time": "2026-10-26 11:05", "lane": "testfix", "text": "inbox not applied: fatal: unable to read tree é"}],
        "stuck": [stuck("x", "error", "no time", "")],
    });
    let found = RunnerErrors::of(&d, &now());
    assert_eq!(
        found[0],
        json!({"id": "runner-ff0dd33d332f", "severity": "error", "source": "Runner", "message": "stopped: the build session did not finish", "detail": null,
        "link": null, "failingSince": "2026-10-26T09:15:00", "firstSeen": "stopped:09:15:An item.", "count": 1, "lane": "tools"})
    );
    assert_eq!(
        (&found[1]["id"], &found[1]["firstSeen"]),
        (
            &json!("runner-7bbb3735b2ef"),
            &json!("not-queued:2026-10-26 11:05:inbox not applied: fatal: unable to read tree é")
        )
    );
    assert_eq!(
        (&found[2]["id"], &found[2]["firstSeen"]),
        (&json!("runner-9b8937c1b772"), &json!("stuck:x"))
    );
}

#[test]
fn a_stop_with_no_reason_and_a_time_later_than_now_is_yesterday() {
    let found = RunnerErrors::of(&json!({"runner": stop("", "23:50", "An item.")}), &now());
    assert_eq!(
        (&found[0]["message"], &found[0]["failingSince"]),
        (
            &json!("stopped: no reason given"),
            &json!("2026-10-25T23:50:00")
        )
    );
}

#[test]
fn a_runner_stopped_by_you_or_finished_gives_none() {
    let d = json!({"runner": stop("stopped (STOP file)", "09:15", "An item."), "bugs": {"runner": stop("the queue is empty", "09:15", "An item.")}});
    assert_eq!(
        RunnerErrors::of(&d, &now()),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(
        RunnerErrors::of(
            &json!({"runner": {"running": true, "stopped": {"why": "x", "time": "09:00"}}}),
            &now()
        ),
        Vec::<serde_json::Value>::new()
    );
    assert_eq!(
        RunnerErrors::of(&json!({"runner": null, "bugs": null}), &now()),
        Vec::<serde_json::Value>::new()
    );
}

#[test]
fn amber_doctors_and_stuck_stop_or_failed_rows_give_none() {
    let d = json!({"stuck": [stuck("stopped:09:15:x", "error", "a", ""), stuck("bugs-stopped:x", "error", "b", ""), stuck("failed:t", "error", "c", ""),
        stuck("doctors:tests:17:09", "warning", "d", ""), stuck("doctors:tests:17:10", "error", "doctors down", "")]});
    let rows: Vec<Value> = RunnerErrors::of(&d, &now())
        .iter()
        .map(|r| json!([r["source"], r["message"], r["severity"]]))
        .collect();
    assert_eq!(rows, [json!(["Stuck", "doctors down", "error"])]);
}

#[test]
fn a_cloud_build_blocked_line_gives_one_record_the_newest() {
    use prw_dev::reader::lanes::cloud_blocked;
    let log: Vec<String> = [
        "2026-10-26 10:00 [bugs]   cloud blocked: first",
        "2026-10-26 11:20 [refactor 2]   cloud blocked: second worker",
        "2026-10-26 11:30 [tools]   cloud blocked: the main checkout is not on main",
        "2026-10-26 11:31 [tools] other",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    let blocked = cloud_blocked(&log, now().timestamp());
    assert_eq!(blocked.len(), 3);
    assert_eq!(blocked[1].lane, "refactor 2");
    let d = json!({"cloud_blocked": blocked});
    let found = RunnerErrors::of(&d, &now());
    assert_eq!(found.len(), 1);
    assert_eq!(
        (
            &found[0]["firstSeen"],
            &found[0]["severity"],
            &found[0]["source"]
        ),
        (
            &json!("cloud-blocked:the main checkout is not on main"),
            &json!("error"),
            &json!("Runner")
        )
    );
}
