// The Jobs table under Runners: one row each for Groom, Docs sweep, Doctors and Errors triage, with Session, State, Last
// run, Next run ("on trouble" for the doctors and the triage), Share of the week, and Run now on Groom and Docs sweep; an
// unreadable clock is a reason in red in place of Last and Next, never a time.
mod common;
use common::{card, click, drawn_from, hover, running, saved, Tools, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use prw_dev::reader::jobrows::Job;
use prw_dev::reader::moment::local;
use prw_dev::reader::{overlay_at, Kept, Moment};
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};

fn jobs_of(t: &Tools, now: &str, panes: Vec<(String, String)>) -> Vec<Job> {
    let mut r = json!({});
    let at = Moment {
        zoned: local(now).unwrap(),
        panes,
        ..Moment::made_up(t.path(), t.path())
    };
    overlay_at(&mut Kept::default(), t.path(), &at, &mut r);
    serde_json::from_value(r["jobs"].clone()).unwrap()
}

fn board_with_jobs(jobs: Vec<Job>) -> Value {
    let mut r = saved();
    r["jobs"] = json!(jobs);
    r
}

#[test]
fn there_is_a_row_for_each_of_the_four_jobs() {
    let t = Tools::new("jobs-four");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let names: Vec<(&str, &str)> = rows.iter().map(|j| (j.key.as_str(), j.name.as_str())).collect();
    assert_eq!(
        names,
        [
            ("groom", "Groom"),
            ("docsweep", "Docs sweep"),
            ("doctor", "Doctors"),
            ("triage", "Errors triage"),
        ]
    );
    let h = drawn_from(Board::new(board_with_jobs(rows)), WIDE);
    let runners = card(&h, "RUNNERS").frame;
    for name in ["Groom", "Docs sweep", "Doctors", "Errors triage"] {
        let in_runners = h
            .query_all_by_label(name)
            .any(|n| runners.contains(n.rect().center()));
        assert!(in_runners, "no {name} row in Runners");
    }
}

#[test]
fn the_doctors_and_the_triage_run_next_on_trouble() {
    let t = Tools::new("jobs-trouble");
    let now = local("2026-11-06T14:00:00").unwrap().timestamp().as_second();
    t.file("state/lane-refactor.json", &json!({"tries": format!("{}", now - 600)}).to_string());
    t.file("sessions/20261106-130500-doctor.txt", "READY\n");
    t.file("sessions/20261106-121500-triage.txt", "READY\n");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let doc = rows.iter().find(|j| j.key == "doctor").unwrap();
    let tri = rows.iter().find(|j| j.key == "triage").unwrap();
    assert_eq!(doc.state, "Idle", "the doctors' State reads Idle or Running, as every other job's");
    assert_eq!(doc.last, "13:05");
    assert_eq!(doc.next, "on trouble");
    assert!(doc.tip.starts_with("Refactor 1 of 3 in 12 h\n"), "the count line is not first: {}", doc.tip);
    assert!(doc.tip.contains("Features: 0 of 3 in 12 h") && doc.tip.contains("Refactor: 1 of 3 in 12 h"), "{}", doc.tip);
    assert_eq!(tri.last, "12:15");
    assert_eq!(tri.next, "on trouble");
    let mut h = drawn_from(Board::new(board_with_jobs(rows)), WIDE);
    assert_eq!(h.query_all_by_label("on trouble").count(), 2);
    let next = h.query_all_by_label("on trouble").next().unwrap().rect(); // the Doctors row's, above the triage's
    h.hover_at(next.center());
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label_contains("Features: 0 of 3 in 12 h");
}

#[test]
fn the_doctors_tip_says_none_in_12_h_when_no_lane_used_one() {
    let t = Tools::new("jobs-none");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let doc = rows.iter().find(|j| j.key == "doctor").unwrap();
    assert_eq!(doc.state, "Idle");
    assert!(doc.tip.starts_with("None in 12 h\n"), "{}", doc.tip);
}

#[test]
fn only_the_groom_and_the_docs_sweep_have_run_now() {
    let t = Tools::new("jobs-run-now");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let rec = Recorder::new();
    let mut h = running(board_with_jobs(rows), &rec, WIDE);
    let buttons: Vec<_> = h.query_all(By::new().label("Run now").role(Role::Button)).collect();
    assert_eq!(buttons.len(), 2, "only Groom and Docs sweep have Run now");
    click(&mut h, "Run now", 1);
    common::wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["docsweep start"]);
}

#[test]
fn an_unreadable_clock_is_a_reason_in_red_never_a_time() {
    let t = Tools::new("jobs-bad-clock");
    t.file("state/groom-check.json", "{ not json");
    t.file("state/docsweep.json", r#"{"at": "not-a-time", "queued": ["a"]}"#);
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let groom = rows.iter().find(|j| j.key == "groom").unwrap();
    let docs = rows.iter().find(|j| j.key == "docsweep").unwrap();
    assert!(groom.why.as_deref().unwrap_or("").starts_with("state/groom-check.json does not parse"), "{:?}", groom.why);
    assert_eq!(docs.why.as_deref(), Some("state/docsweep.json: at \"not-a-time\" is not a time"));
    let h = drawn_from(Board::new(board_with_jobs(rows)), WIDE);
    let (texts, _) = common::texts_and_dots(&h);
    for prefix in ["state/groom-check.json does not parse", "state/docsweep.json: at \"not-a-time\" is not a time"] {
        let shown = texts.iter().find(|x| x.words.starts_with(prefix)).unwrap_or_else(|| panic!("missing {prefix}"));
        assert_eq!(shown.colour, prw_dev::theme::RED, "{prefix} is not red");
    }
    assert!(h.query_by_label("at the next look").is_none(), "no Next run time shown for an unreadable clock");
}

#[test]
fn on_a_narrow_window_run_now_and_the_share_stay_inside_the_table_and_a_long_last_run_is_cut() {
    let t = Tools::new("jobs-narrow");
    let mut rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let long = "10:05 sweep · moved 0 · asked 10 new · 0.35 M units";
    rows.iter_mut().find(|j| j.key == "groom").unwrap().last = long.into();
    let rec = Recorder::new();
    let h = running(board_with_jobs(rows), &rec, 700.0);
    let runners = card(&h, "RUNNERS").frame;
    let run = h.query_all(By::new().label("Run now").role(Role::Button)).next().unwrap().rect();
    assert!(runners.contains(run.max), "Run now runs past the Runners card: {run:?} vs {runners:?}");
    let heads: Vec<_> = h.query_all_by_label("Share of the week").map(|n| n.rect()).collect();
    let head = *heads.last().expect("no Share of the week head"); // the Jobs table's, below the Runners table's
    assert!(runners.contains(head.max), "Share of the week starts past the card: {head:?} vs {runners:?}");
    let last = h.query_all_by_label_contains("10:05 sweep").next().expect("no Last run text");
    assert!(runners.contains(last.rect().max), "the Last run text runs past the card: {:?}", last.rect());
}
