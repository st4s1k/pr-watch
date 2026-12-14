use crate::common;
use common::{card, choose, fold, running, saved, settle, Tools, WIDE};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::jobset::{effort_face, fallback_hover, model_face, model_value, Face, NO_EFFORT};
use prw_dev::reader::agy::{self, AgyCatalog, RecordedConfig};
use prw_dev::reader::settings::{self, Settings, JOB_EFFORTS};
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::reader::Kept;
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};

const NAMES: [&str; 2] = ["Gemini 4 Argon", "Gemini 3.8 Flash"];
const GEMINI_SUB: Step = Step::Agy(Pool::Gemini, Way::Subscription);

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(std::string::ToString::to_string).collect()
}

fn recorded() -> AgyCatalog {
    let reply = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let new = reply(include_str!("../fixtures/agy-acp-new.json"));
    let set = reply(include_str!("../fixtures/agy-acp-set-gpt-oss.json"));
    AgyCatalog::read(&mut RecordedConfig::new(
        new,
        &[("gpt-oss-120b-medium", set)],
    ))
    .unwrap()
}

fn recorded_bare() -> AgyCatalog {
    let reply = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let new = reply(include_str!("../fixtures/agy-acp-new.json"));
    let set = reply(include_str!("../fixtures/agy-acp-set-gpt-oss.json"));
    AgyCatalog::read(&mut RecordedConfig::new(new, &[("gemini-3.8-flash", set)])).unwrap()
}

fn read_with(name: &str, model: &str, effort: &str, step: Step, listed: bool) -> Settings {
    read_catalog(name, model, effort, step, listed.then(recorded))
}

fn read_catalog(
    name: &str,
    model: &str,
    effort: &str,
    step: Step,
    kept: Option<AgyCatalog>,
) -> Settings {
    let t = Tools::new(name);
    t.file(
        "state/sessions.json",
        &json!({
            "docsweep": {
                "sources": {
                    step.word(): {"model": model, "effort": effort}
                }
            }
        })
        .to_string(),
    );
    if let Some(list) = kept {
        agy::keep_read(t.path(), Ok(list), 1_800_000_000);
    }
    settings::read(
        &mut Kept::default(),
        &t.path().join("state"),
        &t.path().join("sessions"),
        &t.path().join("home"),
    )
}

fn drawn(s: &Settings, rec: &Recorder) -> Harness<'static, Board> {
    let mut r = saved();
    r["settings"] = json!(s);
    let mut h = running(r, rec, WIDE);
    fold(&mut h, "Jobs settings");
    for _ in 0..3 {
        settle(&mut h);
    }
    h
}

#[test]
fn a_job_on_antigravity_lists_agys_models_and_that_models_efforts() {
    let s = read_with("jobset-agy", "gemini-3.8-flash", "low", GEMINI_SUB, true);
    assert_eq!(
        model_face(&s, "docsweep", GEMINI_SUB),
        Face::Pick {
            shown: "Gemini 3.8 Flash".into(),
            options: words(&NAMES)
        }
    );
    assert_eq!(
        effort_face(&s, "docsweep", GEMINI_SUB),
        Face::Pick {
            shown: "low".into(),
            options: words(&["low", "medium", "high"])
        }
    );
    assert_eq!(
        model_value(&s, GEMINI_SUB, "Gemini 4 Argon"),
        "gemini-4-argon",
        "a pick stores agy's value, whole"
    );
    assert_eq!(fallback_hover(&s, GEMINI_SUB), None, "agy's own list");
    let rec = Recorder::new();
    let mut h = drawn(&s, &rec);
    choose(&mut h, "jobs source", "Antigravity Gemini subscription");
    assert_eq!(
        h.get_by_label("docsweep model").value().as_deref(),
        Some("Gemini 3.8 Flash")
    );
    assert_eq!(
        h.get_by_label("docsweep effort").value().as_deref(),
        Some("low")
    );
    choose(&mut h, "docsweep model", "Gemini 4 Argon");
    common::wait_for(&mut h, &rec, 1);
    choose(&mut h, "docsweep effort", "medium");
    common::wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        [
            "set-setting docsweep antigravity-gemini-subscription model gemini-4-argon",
            "set-setting docsweep antigravity-gemini-subscription effort medium"
        ]
    );
}

#[test]
fn a_model_with_no_efforts_has_no_effort_picker() {
    let s = read_catalog(
        "jobset-none",
        "gemini-3.8-flash",
        "low",
        GEMINI_SUB,
        Some(recorded_bare()),
    );
    assert_eq!(effort_face(&s, "docsweep", GEMINI_SUB), Face::None);
    assert_eq!(
        model_face(&s, "docsweep", GEMINI_SUB),
        Face::Pick {
            shown: "Gemini 3.8 Flash".into(),
            options: words(&NAMES)
        }
    );
    let rec = Recorder::new();
    let mut h = drawn(&s, &rec);
    choose(&mut h, "jobs source", "Antigravity Gemini subscription");
    let face = h.get_by_label("docsweep effort");
    assert_eq!(face.value().as_deref(), Some("none"));
    assert!(
        face.accesskit_node().is_disabled(),
        "nothing to pick: greyed"
    );
    let (at, wide) = (face.rect().center(), face.rect().width());
    let other = h.get_by_label("groom effort").rect().width();
    assert!(
        (wide - other).abs() < 0.5,
        "the greyed face keeps the column's one width: {wide} vs {other}"
    );
    h.hover_at(at);
    settle(&mut h);
    settle(&mut h);
    h.get_by_label(NO_EFFORT);
    assert_eq!(rec.calls(), Vec::<String>::new());
}

#[test]
fn a_stored_effort_the_model_lacks_is_red_and_kept() {
    let s = read_with("jobset-red", "gemini-3.8-flash", "max", GEMINI_SUB, true);
    let why = "Gemini 3.8 Flash has no effort \"max\"";
    assert_eq!(
        effort_face(&s, "docsweep", GEMINI_SUB),
        Face::Red {
            why: why.into(),
            options: words(&["low", "medium", "high"])
        }
    );
    assert_eq!(
        s.jobs["docsweep"].cells[GEMINI_SUB.word()].effort,
        Ok("max".into()),
        "the stored effort is kept, never swapped"
    );
    let mut h = drawn(&s, &Recorder::new());
    choose(&mut h, "jobs source", "Antigravity Gemini subscription");
    assert_eq!(
        h.get_by_label("docsweep effort").value().as_deref(),
        Some("max"),
        "red as stored"
    );
    let (texts, _) = common::texts_and_dots(&h);
    let jobs = card(&h, "JOBSET").frame;
    let shown = texts
        .iter()
        .find(|x| x.words == "max" && jobs.contains(x.rect.center()))
        .expect("no max on the face");
    assert_eq!(shown.colour, prw_ui::theme::SPRING_NIGHT.red);
}

#[test]
fn a_job_on_the_subscription_lists_claudes_names_as_today() {
    let s = read_with("jobset-claude", "sonnet", "xhigh", Step::Subscription, true);
    let claude: Vec<String> = s.models.iter().map(|m| m.version.clone()).collect();
    assert_eq!(
        model_face(&s, "docsweep", Step::Subscription),
        Face::Pick {
            shown: "sonnet".into(),
            options: claude.clone()
        }
    );
    assert_eq!(
        effort_face(&s, "docsweep", Step::Subscription),
        Face::Pick {
            shown: "xhigh".into(),
            options: words(&JOB_EFFORTS)
        }
    );
    assert_eq!(
        model_value(&s, Step::Subscription, "Gemini 4 Argon"),
        "Gemini 4 Argon",
        "no agy value off Antigravity"
    );
    assert_eq!(fallback_hover(&s, Step::Subscription), None);
    let odd = read_with("jobset-odd", "sonnet", "xhigh", GEMINI_SUB, true);
    assert_eq!(
        model_face(&odd, "docsweep", GEMINI_SUB),
        Face::Pick {
            shown: "sonnet".into(),
            options: words(&NAMES)
        }
    );
    assert_eq!(
        effort_face(&odd, "docsweep", GEMINI_SUB),
        Face::Pick {
            shown: "xhigh".into(),
            options: words(&["low", "medium", "high"])
        }
    );
}

#[test]
fn the_fallback_list_says_so_in_the_hover() {
    let s = read_with(
        "jobset-fallback",
        "gemini-3.8-flash",
        "low",
        GEMINI_SUB,
        false,
    );
    assert_eq!(
        model_face(&s, "docsweep", GEMINI_SUB),
        Face::Pick {
            shown: "Gemini 3.8 Flash".into(),
            options: words(&NAMES)
        },
        "the list in code"
    );
    let hover = fallback_hover(&s, GEMINI_SUB).expect("no hover for the fallback list");
    assert_eq!(hover, "Antigravity's list could not be read (state/agy-models.json is not there yet). This is the fallback list.");
    assert_eq!(
        fallback_hover(&s, Step::Subscription),
        None,
        "a job on another source does not use the list"
    );
    let rec = Recorder::new();
    let mut h = drawn(&s, &rec);
    choose(&mut h, "jobs source", "Antigravity Gemini subscription");
    for face in ["docsweep model", "docsweep effort"] {
        assert_eq!(
            h.get_by_label(face)
                .accesskit_node()
                .description()
                .as_deref(),
            Some(hover.as_str()),
            "{face}"
        );
    }
}

#[test]
fn the_jobs_card_draws_a_paused_job_and_the_antigravity_pickers() {
    let t = Tools::new("jobset-picture");
    let cell = |model: &str, effort: &str| json!({"sources": {GEMINI_SUB.word(): {"model": model, "effort": effort}}});
    let all = json!({
        "docsweep": cell("gemini-4-argon", "low"),
        "triage": cell("gemini-3.8-flash", "low"),
        "groom": cell("gemini-4-argon", "high"),
    });
    t.file("state/sessions.json", &all.to_string());
    t.file("state/antigravity.on", "");
    agy::keep_read(t.path(), Ok(recorded_bare()), 1_800_000_000);
    let s = settings::read(
        &mut Kept::default(),
        &t.path().join("state"),
        &t.path().join("sessions"),
        &t.path().join("home"),
    );
    let mut jobs = prw_dev::reader::jobrows::defaults();
    let docs = jobs.iter_mut().find(|j| j.key == "docsweep").unwrap();
    (docs.paused, docs.state, docs.next) =
        (true, "Paused by you · 13:20".into(), "on Resume".into());
    let mut r = saved();
    r["settings"] = json!(s);
    r["jobs"] = json!(jobs);
    let mut h = running(r, &Recorder::new(), WIDE);
    fold(&mut h, "Jobs settings");
    for _ in 0..3 {
        settle(&mut h);
    }
    choose(&mut h, "jobs source", "Antigravity Gemini subscription");
    for (face, shown) in [
        ("docsweep model", "Gemini 4 Argon"),
        ("triage effort", "none"),
        ("groom effort", "high"),
        ("doctor effort", "medium"),
    ] {
        assert_eq!(
            h.get_by_label(face).value().as_deref(),
            Some(shown),
            "{face}"
        );
    }
    let frame = card(&h, "JOBS").frame;
    common::picture(&mut h, "jobs-card-antigravity", Some(frame));
}

fn jobs_card(sessions: &Value) -> Harness<'static, Board> {
    let rec = Recorder::new();
    let t = Tools::new("jobset-when");
    t.file("state/sessions.json", &sessions.to_string());
    let set = settings::read(
        &mut Kept::default(),
        &t.path().join("state"),
        &t.path().join("sessions"),
        &t.path().join("home"),
    );
    drawn(&set, &rec)
}

#[test]
fn the_jobs_settings_have_no_when_field() {
    let mut h = jobs_card(&json!({}));
    let frame = common::card(&h, "JOBS").frame;
    let inputs: Vec<_> = h
        .query_all(egui_kittest::kittest::By::new().role(eframe::egui::accesskit::Role::TextInput))
        .filter(|n| frame.contains(n.rect().center()))
        .collect();
    assert_eq!(inputs.len(), 0, "no field to type a time in");
    assert_eq!(
        h.query_all_by_label("Timer")
            .filter(|n| frame.contains(n.rect().center()))
            .count(),
        0,
        "no Timer head"
    );
    for name in ["Release cut", "Full suite"] {
        assert!(
            h.query_all_by_label(name).count() >= 1,
            "{name}: a row in the Jobs table"
        );
    }
    assert_eq!(
        h.query_all_by_label("Windows and Linux check").count(),
        1,
        "Windows and Linux check: a row in the Jobs table only"
    );
    assert_eq!(
        h.query_all_by_label("on trouble").count(),
        2,
        "the doctors and the triage have no time"
    );
    assert_eq!(
        h.query_all_by_label("on news").count(),
        1,
        "the Groom has no time: its When cell"
    );
    assert_eq!(
        h.query_all_by_label("once a day").count(),
        4,
        "the Refactor finder, the Optimizer, and the full docs sweep have no time: their When cells, and the full sweep's Next run"
    );
    assert_eq!(
        h.query_all_by_label("after each release").count(),
        1,
        "the Docs sweep has no time: its When cell"
    );
    common::picture(&mut h, "jobs-card", Some(frame));
}
