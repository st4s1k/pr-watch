use crate::common;
use common::{card, drawn_from, running, saved, Tools, H, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::jobrows::Job;
use prw_dev::reader::moment::local;
use prw_dev::reader::{Kept, Moment};
use prw_dev::{Board, Recorder};
use prw_ui::theme::{regular, BODY, SPRING_NIGHT};
use serde_json::{json, Value};

fn jobs_of(t: &Tools, now: &str, panes: Vec<(String, String)>) -> Vec<Job> {
    let mut r = json!({});
    let at = Moment {
        zoned: local(now).unwrap(),
        panes: Ok(panes),
        ..Moment::made_up(t.path(), t.path())
    };
    at.overlay(&mut Kept::default(), &mut r);
    serde_json::from_value(r["jobs"].clone()).unwrap()
}

fn board_with_jobs(jobs: &[Job]) -> Value {
    let mut r = saved();
    r["jobs"] = json!(jobs);
    r
}

#[test]
fn there_is_a_row_for_each_job() {
    let t = Tools::new("jobs-names");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let names: Vec<(&str, &str)> = rows
        .iter()
        .map(|j| (j.key.as_str(), j.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("groom", "Groom"),
            ("dig", "Dig"),
            ("docsweep", "Docs sweep, release"),
            ("docsfull", "Docs sweep, full"),
            ("doctor", "Doctors"),
            ("triage", "Errors triage"),
            ("finder", "Refactor finder"),
            ("optimizer", "Optimizer"),
            ("release", "Release cut"),
            ("tests", "Full suite"),
        ]
    );
    let h = drawn_from(Board::new(board_with_jobs(&rows)), WIDE);
    let jobs = card(&h, "JOBS").frame;
    for name in [
        "Groom",
        "Dig",
        "Docs sweep, release",
        "Docs sweep, full",
        "Doctors",
        "Errors triage",
        "Optimizer",
        "Release cut",
        "Full suite",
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
        doc.tip.contains("App features: 0 of 3 in 12 h")
            && doc.tip.contains("Refactor: 1 of 3 in 12 h"),
        "{}",
        doc.tip
    );
    assert_eq!(tri.last, "12:15");
    assert_eq!(tri.next, "on new errors · one batch per 10 min");
    let mut h = drawn_from(Board::new(board_with_jobs(&rows)), WIDE);
    assert_eq!(h.query_all_by_label_contains("on trouble").count(), 1);
    assert_eq!(h.query_all_by_label_contains("on new errors").count(), 1);
    let next = h
        .query_all_by_label_contains("on trouble")
        .next()
        .unwrap()
        .rect();
    h.hover_at(next.center());
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label_contains("App features: 0 of 3 in 12 h");
}

#[test]
fn the_doctors_tip_says_none_in_12_h_when_no_lane_used_one() {
    let t = Tools::new("jobs-none");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let doc = rows.iter().find(|j| j.key == "doctor").unwrap();
    assert_eq!(doc.state, "Idle");
    assert!(doc.tip.starts_with("None in 12 h\n"), "{}", doc.tip);
}

fn button_in_row<'a>(h: &'a H, job: &str, name: &'a str) -> egui_kittest::Node<'a> {
    let row = common::row(h, "JOBS", job);
    h.query_all(By::new().label(name).role(Role::Button))
        .find(|n| row.contains(n.rect().center()))
        .unwrap_or_else(|| panic!("no {name} in the {job} row"))
}

fn run_now_of<'a>(h: &'a H, job: &str) -> egui_kittest::Node<'a> {
    button_in_row(h, job, "Run now")
}

#[test]
fn run_now_is_on_every_row_and_a_greyed_one_says_why() {
    let t = Tools::new("jobs-run-now");
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let rec = Recorder::new();
    let mut h = running(board_with_jobs(&rows), &rec, WIDE);
    for job in &rows {
        let button = run_now_of(&h, &job.name);
        assert!(
            (button.rect().width() - 22.0).abs() < 0.5,
            "{}: Run now is an icon, 22 pt wide: {:?}",
            job.name,
            button.rect()
        );
        assert_eq!(
            button.accesskit_node().is_disabled(),
            !["groom", "dig", "docsweep", "docsfull", "finder", "optimizer"]
                .contains(&job.key.as_str()),
            "{}: Groom, Dig, Docs sweep, Refactor finder, and Optimizer start by hand, the others do not",
            job.name
        );
    }
    let doctors = run_now_of(&h, "Doctors").rect();
    h.hover_at(doctors.center());
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label("Doctors start on trouble, never by hand.");
    run_now_of(&h, "Docs sweep, release").click();
    common::settle(&mut h);
    common::wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["docsweep start"]);
    run_now_of(&h, "Refactor finder").click();
    common::settle(&mut h);
    common::wait_for(&mut h, &rec, 2);
    assert_eq!(rec.calls(), ["docsweep start", "refactor-find start"]);
}

#[test]
fn finder_run_now_matches_idle_and_running_states() {
    assert_eq!(
        prw_dev::jobs::Jobs::run_now("finder", false),
        Ok(vec![vec!["refactor-find".into(), "start".into()]])
    );
    assert_eq!(
        prw_dev::jobs::Jobs::run_now("finder", true),
        Err(prw_dev::tips::Tips::tip("Running", "finder"))
    );

    let t = Tools::new("jobs-finder-running");
    let panes = vec![(prw_dev::watchdog::daily::FINDER.to_string(), String::new())];
    let rows = jobs_of(&t, "2026-11-06T14:00:00", panes);
    let rec = Recorder::new();
    let mut h = running(board_with_jobs(&rows), &rec, WIDE);
    let button = run_now_of(&h, "Refactor finder");
    assert!(button.accesskit_node().is_disabled());
    let rect = button.rect();
    h.hover_at(rect.center());
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label(prw_dev::tips::Tips::tip("Running", "finder"));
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
    let mut h = running(board_with_jobs(&rows), &rec, WIDE);
    let (texts, _) = common::texts_and_dots(&h);
    let state = texts
        .iter()
        .find(|x| x.words == "Paused by you · 13:20")
        .expect("no paused State");
    assert_eq!(
        state.colour, SPRING_NIGHT.amber,
        "a paused job's State is amber"
    );
    for job in &rows {
        let name = if job.paused {
            "Resume job"
        } else {
            "Pause job"
        };
        let pause = button_in_row(&h, &job.name, name).rect();
        let session = button_in_row(&h, &job.name, "Session").rect();
        assert!(
            pause.max.x <= session.min.x,
            "{}: {name} is before Session: {pause:?} vs {session:?}",
            job.name
        );
    }
    button_in_row(&h, "Groom", "Pause job").click();
    common::settle(&mut h);
    h.get_by_label("usage").click();
    common::settle(&mut h);
    common::wait_for(&mut h, &rec, 1);
    button_in_row(&h, "Errors triage", "Resume job").click();
    common::settle(&mut h);
    common::wait_for(&mut h, &rec, 2);
    assert_eq!(rec.calls(), ["pause groom usage", "resume errors"]);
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
    let h = drawn_from(Board::new(board_with_jobs(&rows)), WIDE);
    let (texts, _) = common::texts_and_dots(&h);
    for prefix in [
        "state/groom-check.json does not parse",
        "state/docsweep.json: at \"not-a-time\" is not a time",
    ] {
        let shown = texts
            .iter()
            .find(|x| x.words.starts_with(prefix))
            .unwrap_or_else(|| panic!("missing {prefix}"));
        assert_eq!(shown.colour, SPRING_NIGHT.red, "{prefix} is not red");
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
    let h = running(board_with_jobs(&rows), &rec, 700.0);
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
    let head = *heads.last().expect("no Share of use head");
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
fn each_jobs_row_says_its_words() {
    let t = Tools::new("jobs-words");
    let now = local("2026-11-06T14:00:00")
        .unwrap()
        .timestamp()
        .as_second();
    t.file("state/.watchdog-cut", &format!("{}\n", now - 7200));
    t.file(
        "state/tests-job.json",
        &json!({"state": "idle", "since": "2026-11-06T02:10:00"}).to_string(),
    );
    let rows = jobs_of(
        &t,
        "2026-11-06T14:00:00",
        vec![("pr-watch-release-again".into(), "1".into())],
    );
    assert_eq!(
        row(&rows, "docsweep").next,
        "after each release · blocks nothing",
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
}

#[test]
fn a_paused_job_with_a_session_still_running_says_so() {
    let t = Tools::new("jobs-paused-runs");
    t.file(
        "state/holds.json",
        r#"{"paused": {"groom": "2026-11-06T13:20:00"}}"#,
    );
    let panes = vec![(prw_dev::cmds::groomcheck::SWEEP.to_string(), String::new())];
    let rows = jobs_of(&t, "2026-11-06T14:00:00", panes);
    let groom = row(&rows, "groom");
    assert_eq!(
        (groom.running, groom.paused, groom.state.as_str()),
        (true, true, "Running · paused by you · 13:20")
    );
    let idle = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    assert_eq!(row(&idle, "groom").state, "Paused by you · 13:20");
}

#[test]
fn a_long_pause_reason_is_cut_in_the_jobs_state_and_hover_says_it_whole() {
    let t = Tools::new("jobs-long-why");
    let free = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let held = |why: &str| json!({"at": "2026-11-06T13:20:00", "why": why});
    t.file(
        "state/holds.json",
        &json!({"paused": {
            "groom": held(common::LONG_WHY),
            "doctor": held(common::LONG_WHY),
            "docsweep": held("usage"),
        }})
        .to_string(),
    );
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let shown = format!("Paused by you · 13:20 · {}", common::LONG_WHY_CUT);
    let whole = format!("Paused by you · 13:20 · {}", common::LONG_WHY);
    for key in ["groom", "doctor"] {
        let job = row(&rows, key);
        let own = &row(&free, key).tip;
        assert_eq!(job.state, shown);
        assert_eq!(job.tip, format!("{whole}\n{own}"));
    }
    let docs = row(&rows, "docsweep");
    assert_eq!(docs.state, "Paused by you · 13:20 · usage");
    assert_eq!(
        docs.tip,
        row(&free, "docsweep").tip,
        "a short reason adds no hover"
    );
    let mut h = drawn_from(Board::new(board_with_jobs(&rows)), WIDE);
    let state = h.query_all_by_label(&shown).next().unwrap().rect();
    h.hover_at(state.center());
    common::settle(&mut h);
    common::settle(&mut h);
    h.get_by_label_contains(&whole);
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
}

#[test]
fn a_pause_of_the_old_systems_check_still_loads_and_pauses_nothing() {
    let t = Tools::new("jobs-old-systems-pause");
    t.file(
        "state/holds.json",
        r#"{"paused": {"systems": "2026-11-06T13:20:00", "release": "2026-11-06T13:20:00"}}"#,
    );
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    let paused: Vec<&str> = rows
        .iter()
        .filter(|j| j.paused)
        .map(|j| j.key.as_str())
        .collect();
    assert_eq!(paused, ["release"]);
}

#[test]
fn no_next_run_has_a_clock_time() {
    let t = Tools::new("jobs-no-clock");
    let now = local("2026-11-06T14:00:00")
        .unwrap()
        .timestamp()
        .as_second();
    t.file("state/.watchdog-cut", &format!("{}\n", now - 7200));
    t.file(
        "state/groom-check.json",
        &json!({"daily": now - 3600, "full": now - 86400}).to_string(),
    );
    let clock = regex::Regex::new(r"\b\d\d:\d\d\b").unwrap();
    for job in jobs_of(&t, "2026-11-06T14:00:00", vec![]) {
        if job.key == "finder" || job.key == "optimizer" {
            continue;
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
    let h = running(board_with_jobs(&rows), &rec, 960.0);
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

#[test]
fn an_unreadable_groom_or_docs_file_is_a_reason_in_red_never_not_yet() {
    let t = Tools::new("jobs-unread-bytes");
    let state = t.path().join("state");
    std::fs::create_dir_all(&state).unwrap();

    let empty = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    assert_eq!(row(&empty, "groom").why, None);
    assert_eq!(row(&empty, "docsweep").why, None);

    std::fs::write(state.join("groom-check.json"), [0xff, 0xfe]).unwrap();
    std::fs::write(state.join("docsweep.json"), [0xff, 0xfe]).unwrap();
    let rows = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    assert_eq!(
        row(&rows, "groom").why.as_deref(),
        Some("state/groom-check.json cannot be read")
    );
    assert_eq!(
        row(&rows, "docsweep").why.as_deref(),
        Some("state/docsweep.json cannot be read")
    );

    std::fs::write(state.join("groom-check.json"), "[]").unwrap();
    let arr = jobs_of(&t, "2026-11-06T14:00:00", vec![]);
    assert_eq!(
        row(&arr, "groom").why.as_deref(),
        Some("state/groom-check.json does not parse: not an object")
    );
}
