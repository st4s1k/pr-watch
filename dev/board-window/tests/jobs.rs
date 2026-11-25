// The Jobs card under Runners: one row each for Groom, Docs sweep, Doctors, Errors triage, the release cut, the tests' night run
// and the Windows and Linux check, with Session, State, Last run, Next run (its time and rule; "on trouble" for the doctors and the
// triage), Run now (an icon on every row, greyed with its reason where
// it cannot act) and Share of use as a percent; an unreadable clock is a reason in red in place of Last and Next,
// never a time. Its Settings part holds the jobs' model, effort and source; the runners' Settings has no job row.
mod common;
use common::{card, click, drawn_from, running, saved, Tools, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::jobrows::Job;
use prw_dev::reader::moment::local;
use prw_dev::reader::{Kept, Moment};
use prw_dev::theme::{regular, BODY};
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};

fn jobs_of(t: &Tools, now: &str, panes: Vec<(String, String)>) -> Vec<Job> {
    let mut r = json!({});
    let at = Moment {
        zoned: local(now).unwrap(),
        panes,
        ..Moment::made_up(t.path(), t.path())
    };
    at.overlay(&mut Kept::default(), &mut r);
    serde_json::from_value(r["jobs"].clone()).unwrap()
}

fn board_with_jobs(jobs: Vec<Job>) -> Value {
    let mut r = saved();
    r["jobs"] = json!(jobs);
    r
}

#[test]
fn there_is_a_row_for_each_of_the_eight_jobs() {
    let t = Tools::new("jobs-four");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let names: Vec<(&str, &str)> = rows
        .iter()
        .map(|j| (j.key.as_str(), j.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("groom", "Groom"),
            ("docsweep", "Docs sweep"),
            ("doctor", "Doctors"),
            ("triage", "Errors triage"),
            ("finder", "Refactor finder"),
            ("release", "Release cut"),
            ("tests", "Full suite"),
            ("systems", "Windows and Linux check"),
        ]
    );
    let h = drawn_from(Board::new(board_with_jobs(rows)), WIDE);
    let jobs = card(&h, "JOBS").frame;
    for name in [
        "Groom",
        "Docs sweep",
        "Doctors",
        "Errors triage",
        "Release cut",
        "Full suite",
        "Windows and Linux check",
    ] {
        let in_jobs = h
            .query_all_by_label(name)
            .any(|n| jobs.contains(n.rect().center()));
        assert!(in_jobs, "no {name} row in Jobs");
    }
}

#[test]
fn the_doctors_and_the_triage_run_next_on_trouble() {
    let t = Tools::new("jobs-trouble");
    let now = local("2026-11-06T14:00:00")
        .unwrap()
        .timestamp()
        .as_second();
    t.file(
        "state/lane-refactor.json",
        &json!({"tries": format!("{}", now - 600)}).to_string(),
    );
    t.file("sessions/20261106-130500-doctor.txt", "READY\n");
    t.file("sessions/20261106-121500-triage.txt", "READY\n");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let doc = rows.iter().find(|j| j.key == "doctor").unwrap();
    let tri = rows.iter().find(|j| j.key == "triage").unwrap();
    assert_eq!(
        doc.state, "Idle",
        "the doctors' State reads Idle or Running, as every other job's"
    );
    assert_eq!(doc.last, "13:05");
    assert_eq!(doc.next, "on trouble · at most 3 per lane in 12 h");
    assert!(
        doc.tip.starts_with("Refactor 1 of 3 in 12 h\n"),
        "the count line is not first: {}",
        doc.tip
    );
    assert!(
        doc.tip.contains("Features: 0 of 3 in 12 h")
            && doc.tip.contains("Refactor: 1 of 3 in 12 h"),
        "{}",
        doc.tip
    );
    assert_eq!(tri.last, "12:15");
    assert_eq!(tri.next, "on new errors · one batch per 10 min");
    let mut h = drawn_from(Board::new(board_with_jobs(rows)), WIDE);
    assert_eq!(h.query_all_by_label_contains("on trouble").count(), 1);
    assert_eq!(h.query_all_by_label_contains("on new errors").count(), 1);
    let next = h
        .query_all_by_label_contains("on trouble")
        .next()
        .unwrap()
        .rect(); // the Doctors row's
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
fn run_now_is_on_every_row_and_a_greyed_one_says_why() {
    let t = Tools::new("jobs-run-now");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let rec = Recorder::new();
    let mut h = running(board_with_jobs(rows), &rec, WIDE);
    let buttons: Vec<_> = h
        .query_all(By::new().label("Run now").role(Role::Button))
        .collect();
    assert_eq!(buttons.len(), 8, "Run now is on every job's row");
    for b in &buttons {
        assert!(
            (b.rect().width() - 22.0).abs() < 0.5,
            "Run now is an icon, 22 pt wide: {:?}",
            b.rect()
        );
    }
    let off: Vec<bool> = buttons
        .iter()
        .map(|b| b.accesskit_node().is_disabled())
        .collect();
    assert_eq!(
        off,
        [false, false, true, true, true, true, true, true],
        "Groom and Docs sweep start by hand, the others do not"
    );
    let doctors = buttons[2].rect();
    h.hover_at(doctors.center());
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label("Doctors start on trouble, never by hand.");
    click(&mut h, "Run now", 1);
    common::wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["docsweep start"]);
}

#[test]
fn a_paused_job_says_so_and_waits_for_resume() {
    let t = Tools::new("jobs-paused");
    let free = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    t.file(
        "state/holds.json",
        r#"{"paused": {"docsweep": "2026-11-06T13:20:00", "errors": "soon"}}"#,
    );
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let docs = rows.iter().find(|j| j.key == "docsweep").unwrap();
    assert_eq!(
        (docs.paused, docs.state.as_str(), docs.next.as_str()),
        (true, "Paused by you · 13:20", "on Resume")
    );
    let triage = rows.iter().find(|j| j.key == "triage").unwrap();
    assert_eq!(
        (triage.paused, triage.state.as_str(), triage.next.as_str()),
        (true, "Paused by you", "on Resume"),
        "a time it cannot read is left out"
    );
    for key in ["groom", "doctor"] {
        let row = |rows: &[Job]| rows.iter().find(|j| j.key == key).cloned().unwrap();
        assert_eq!(row(&rows), row(&free), "{key} is not paused");
    }
    let rec = Recorder::new();
    let mut h = running(board_with_jobs(rows), &rec, WIDE);
    let jobs = card(&h, "JOBS").frame;
    let (texts, _) = common::texts_and_dots(&h);
    let state = texts
        .iter()
        .find(|x| x.words == "Paused by you · 13:20")
        .expect("no paused State");
    assert_eq!(
        state.colour,
        prw_dev::theme::AMBER,
        "a paused job's State is amber"
    );
    // the Tests card has a "Pause job" of its own: only the Jobs card's count
    let in_jobs =
        |h: &egui_kittest::Harness<'static, Board>, name: &str| -> Vec<eframe::egui::Rect> {
            h.query_all(By::new().label(name).role(Role::Button))
                .map(|n| n.rect())
                .filter(|r| jobs.contains(r.center()))
                .collect()
        };
    let (pauses, resumes) = (in_jobs(&h, "Pause job"), in_jobs(&h, "Resume job"));
    assert_eq!(
        (pauses.len(), resumes.len()),
        (6, 2),
        "each row starts with Pause or Resume"
    );
    let session = h
        .query_all(By::new().label("Session").role(Role::Button))
        .find(|n| jobs.contains(n.rect().center()))
        .unwrap()
        .rect();
    assert!(
        pauses[0].max.x <= session.min.x,
        "the Pause is before Session: {:?} vs {session:?}",
        pauses[0]
    );
    for (name, at, n) in [("Pause job", pauses[0], 1), ("Resume job", resumes[1], 2)] {
        h.query_all(By::new().label(name).role(Role::Button))
            .find(|b| b.rect() == at)
            .unwrap()
            .click();
        common::settle(&mut h);
        common::wait_for(&mut h, &rec, n);
    }
    assert_eq!(rec.calls(), ["pause groom", "resume errors"]);
}

#[test]
fn the_job_rows_left_the_runners_settings_card() {
    let mut h = drawn_from(Board::new(saved()), WIDE);
    common::fold(&mut h, "Settings");
    common::fold(&mut h, "Jobs settings");
    for _ in 0..3 {
        common::settle(&mut h);
    }
    let (jobs, runners) = (card(&h, "JOBSET").frame, card(&h, "SETTINGS").frame);
    for face in ["groom model", "docsweep effort", "source triage"] {
        let at = h.get_by_label(face).rect().center();
        assert!(
            jobs.contains(at),
            "{face} is not in the jobs' Settings part"
        );
        assert!(
            !runners.contains(at),
            "{face} is in the runners' Settings card"
        );
    }
    let card = card(&h, "JOBS").frame;
    common::picture(&mut h, "jobs-card", Some(card));
}

#[test]
fn an_unreadable_clock_is_a_reason_in_red_never_a_time() {
    let t = Tools::new("jobs-bad-clock");
    t.file("state/groom-check.json", "{ not json");
    t.file(
        "state/docsweep.json",
        r#"{"at": "not-a-time", "queued": ["a"]}"#,
    );
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let groom = rows.iter().find(|j| j.key == "groom").unwrap();
    let docs = rows.iter().find(|j| j.key == "docsweep").unwrap();
    assert!(
        groom
            .why
            .as_deref()
            .unwrap_or("")
            .starts_with("state/groom-check.json does not parse"),
        "{:?}",
        groom.why
    );
    assert_eq!(
        docs.why.as_deref(),
        Some("state/docsweep.json: at \"not-a-time\" is not a time")
    );
    let h = drawn_from(Board::new(board_with_jobs(rows)), WIDE);
    let (texts, _) = common::texts_and_dots(&h);
    for prefix in [
        "state/groom-check.json does not parse",
        "state/docsweep.json: at \"not-a-time\" is not a time",
    ] {
        let shown = texts
            .iter()
            .find(|x| x.words.starts_with(prefix))
            .unwrap_or_else(|| panic!("missing {prefix}"));
        assert_eq!(shown.colour, prw_dev::theme::RED, "{prefix} is not red");
    }
    assert!(
        h.query_by_label("at the next look").is_none(),
        "no Next run time shown for an unreadable clock"
    );
}

#[test]
fn on_a_narrow_window_run_now_and_the_share_stay_inside_the_table_and_a_long_last_run_is_cut() {
    let t = Tools::new("jobs-narrow");
    let mut rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let long = "10:05 sweep · moved 0 · asked 10 new · 0.35 M units";
    rows.iter_mut().find(|j| j.key == "groom").unwrap().last = long.into();
    let rec = Recorder::new();
    let h = running(board_with_jobs(rows), &rec, 700.0);
    let runners = card(&h, "JOBS").frame;
    let run = h
        .query_all(By::new().label("Run now").role(Role::Button))
        .next()
        .unwrap()
        .rect();
    assert!(
        runners.contains(run.max),
        "Run now runs past the Jobs card: {run:?} vs {runners:?}"
    );
    let heads: Vec<_> = h
        .query_all_by_label("Share of use")
        .map(|n| n.rect())
        .collect();
    let head = *heads.last().expect("no Share of use head"); // the Jobs table's, below the Runners table's
    assert!(
        runners.contains(head.max),
        "Share of use starts past the card: {head:?} vs {runners:?}"
    );
    let last = h
        .query_all_by_label_contains("10:05 sweep")
        .next()
        .expect("no Last run text");
    assert!(
        runners.contains(last.rect().max),
        "the Last run text runs past the card: {:?}",
        last.rect()
    );
}

fn row<'a>(rows: &'a [Job], key: &str) -> &'a Job {
    rows.iter().find(|j| j.key == key).unwrap()
}

#[test]
fn eight_rows_with_their_words() {
    let t = Tools::new("jobs-seven");
    let now = local("2026-11-06T14:00:00")
        .unwrap()
        .timestamp()
        .as_second();
    t.file("state/.watchdog-cut", &format!("{}\n", now - 7200));
    t.file(
        "state/tests-job.json",
        &json!({"state": "idle", "since": "2026-11-06T02:10:00"}).to_string(),
    );
    t.file("state/.watchdog-systems", &format!("{}\n", now - 3600));
    let rows = jobs_of(
        &t,
        "2026-11-06T14:00:00",
        vec![("pr-watch-release-again".into(), "1".into())],
    );
    assert_eq!(rows.len(), 8);
    assert_eq!(
        row(&rows, "docsweep").next,
        "in each release, before the tag",
        "no clock time"
    );
    assert_eq!(
        row(&rows, "groom").next,
        "after an add · DECISIONS news · weekly"
    );
    assert_eq!(
        row(&rows, "doctor").next,
        "on trouble · at most 3 per lane in 12 h"
    );
    assert_eq!(
        row(&rows, "triage").next,
        "on new errors · one batch per 10 min"
    );
    let cut = row(&rows, "release");
    assert_eq!(
        (cut.last.as_str(), cut.state.as_str()),
        ("12:00", "Running"),
        "its last start, running while its session runs"
    );
    assert_eq!(
        cut.next, "on a feature, or a fix 24 h old",
        "no cron line: its rule alone"
    );
    let suite = row(&rows, "tests");
    assert_eq!(
        (suite.last.as_str(), suite.next.as_str()),
        ("02:10", "in each release cut, before the tag")
    );
    let systems = row(&rows, "systems");
    assert_eq!(
        (systems.last.as_str(), systems.state.as_str()),
        ("13:00", "Idle")
    );
    assert_eq!(
        systems.next,
        "after each release that changed crates/ · blocks nothing"
    );
}

#[test]
fn a_paused_timer_and_the_tests_job_show_paused() {
    let t = Tools::new("jobs-timers-paused");
    t.file(
        "state/holds.json",
        r#"{"paused": {"release": "2026-11-06T13:20:00", "suite": "2026-11-06T13:25:00"}}"#,
    );
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    assert_eq!(
        (
            row(&rows, "release").state.as_str(),
            row(&rows, "release").next.as_str()
        ),
        ("Paused by you · 13:20", "on Resume")
    );
    assert_eq!(
        row(&rows, "tests").state,
        "Paused by you · 13:25",
        "the tests job's own Pause, not a hold of a job key"
    );
    assert!(!row(&rows, "systems").paused);
}

#[test]
fn no_next_run_has_a_clock_time() {
    let t = Tools::new("jobs-no-clock");
    let now = local("2026-11-06T14:00:00")
        .unwrap()
        .timestamp()
        .as_second();
    t.file("state/.watchdog-systems", &format!("{}\n", now - 3600));
    t.file("state/.watchdog-cut", &format!("{}\n", now - 7200));
    t.file(
        "state/groom-check.json",
        &json!({"daily": now - 3600, "full": now - 86400}).to_string(),
    );
    let clock = regex::Regex::new(r"\b\d\d:\d\d\b").unwrap();
    for job in jobs_of(&t, "2026-11-06T14:00:00", vec![]) {
        if job.key == "finder" {
            continue; // the one row that shows a time: a day after its last start
        }
        assert!(!clock.is_match(&job.next), "{}: {}", job.key, job.next);
    }
}

#[test]
fn groom_next_run_fits_its_column_at_960_points() {
    let t = Tools::new("jobs-groom-fits");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let words = row(&rows, "groom").next.clone();
    let rec = Recorder::new();
    let h = running(board_with_jobs(rows), &rec, 960.0);
    let shown = h
        .query_all_by_label(&words)
        .last()
        .unwrap_or_else(|| panic!("no Groom Next run text: {words}"))
        .rect();
    let letters = h.ctx.fonts_mut(|f| {
        f.layout_no_wrap(words.clone(), regular(BODY), eframe::egui::Color32::WHITE)
            .size()
            .x
    });
    assert!(
        shown.width() >= letters - 1.0,
        "Groom's Next run is cut: {} wide, its letters {letters}",
        shown.width()
    );
    assert!(
        card(&h, "JOBS").frame.contains(shown.max),
        "Groom's Next run runs past the card: {shown:?}"
    );
}
