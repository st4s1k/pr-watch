// The Jobs card's Model and Effort pickers (src/jobset.rs): a job whose Source is Antigravity lists the models agy gives, by
// agy's names, and the efforts of its model; a model with no efforts has no Effort picker ("none", greyed); a stored effort
// the model lacks is red as stored; any other source lists Claude Code's names as before; the list in code says it is the
// fallback on hover. agy's list is the recorded one (fixtures/agy-acp-*.json), kept in a made-up state/: no test starts agy.
mod common;
use common::{card, choose, fold, running, saved, settle, Tools, WIDE};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::jobset::{effort_face, fallback_hover, model_face, model_value, Face, NO_EFFORT};
use prw_dev::reader::agy::{self, AgyCatalog, RecordedConfig};
use prw_dev::reader::settings::{self, Settings, JOB_EFFORTS};
use prw_dev::reader::Kept;
use prw_dev::{Board, Recorder};
use serde_json::{json, Value};

const NAMES: [&str; 2] = ["Gemini 4 Argon", "Gemini 3.8 Flash"];

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|w| w.to_string()).collect()
}

/// agy's list as recorded: the Gemini models of five (the Claude and GPT-OSS ones are not offered on a key)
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

/// The same list where Gemini 3.8 Flash takes no effort
fn recorded_bare() -> AgyCatalog {
    let reply = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    let new = reply(include_str!("../fixtures/agy-acp-new.json"));
    let set = reply(include_str!("../fixtures/agy-acp-set-gpt-oss.json"));
    AgyCatalog::read(&mut RecordedConfig::new(new, &[("gemini-3.8-flash", set)])).unwrap()
}

/// The settings read from a folder where the docs sweep has that model, effort and source; `listed`: agy's list is kept
fn read_with(name: &str, model: &str, effort: &str, source: &str, listed: bool) -> Settings {
    read_catalog(name, model, effort, source, listed.then(recorded))
}

fn read_catalog(
    name: &str,
    model: &str,
    effort: &str,
    source: &str,
    kept: Option<AgyCatalog>,
) -> Settings {
    let t = Tools::new(name);
    t.file(
        "state/sessions.json",
        &json!({"docsweep": {"model": model, "effort": effort, "source": source}}).to_string(),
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

/// The board with those settings, its Jobs card's Settings part open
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
    let s = read_with("jobset-agy", "gemini-3.8-flash", "low", "antigravity", true);
    assert_eq!(
        model_face(&s, "docsweep"),
        Face::Pick {
            shown: "Gemini 3.8 Flash".into(),
            options: words(&NAMES)
        }
    );
    assert_eq!(
        effort_face(&s, "docsweep"),
        Face::Pick {
            shown: "low".into(),
            options: words(&["low", "medium", "high"])
        }
    );
    assert_eq!(
        model_value(&s, "docsweep", "Gemini 4 Argon"),
        "gemini-4-argon",
        "a pick stores agy's value, whole"
    );
    assert_eq!(fallback_hover(&s, "docsweep"), None, "agy's own list");
    let rec = Recorder::new();
    let mut h = drawn(&s, &rec);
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
            "set-setting docsweep model gemini-4-argon",
            "set-setting docsweep effort medium"
        ]
    );
}

#[test]
fn a_model_with_no_efforts_has_no_effort_picker() {
    let s = read_catalog(
        "jobset-none",
        "gemini-3.8-flash",
        "low",
        "antigravity",
        Some(recorded_bare()),
    );
    assert_eq!(effort_face(&s, "docsweep"), Face::None);
    assert_eq!(
        model_face(&s, "docsweep"),
        Face::Pick {
            shown: "Gemini 3.8 Flash".into(),
            options: words(&NAMES)
        }
    );
    let rec = Recorder::new();
    let mut h = drawn(&s, &rec);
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
    assert!(rec.calls().is_empty());
}

#[test]
fn a_stored_effort_the_model_lacks_is_red_and_kept() {
    let s = read_with("jobset-red", "gemini-3.8-flash", "max", "antigravity", true);
    let why = "Gemini 3.8 Flash has no effort \"max\"";
    assert_eq!(
        effort_face(&s, "docsweep"),
        Face::Red {
            why: why.into(),
            options: words(&["low", "medium", "high"])
        }
    );
    assert_eq!(
        s.jobs["docsweep"].effort,
        Ok("max".into()),
        "the stored effort is kept, never swapped"
    );
    let h = drawn(&s, &Recorder::new());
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
    assert_eq!(shown.colour, prw_dev::theme::RED);
}

#[test]
fn a_job_on_the_subscription_lists_claudes_names_as_today() {
    let s = read_with("jobset-claude", "sonnet", "xhigh", "subscription", true);
    let claude: Vec<String> = s.models.iter().map(|m| m.version.clone()).collect();
    assert_eq!(
        model_face(&s, "docsweep"),
        Face::Pick {
            shown: "sonnet".into(),
            options: claude.clone()
        }
    );
    assert_eq!(
        effort_face(&s, "docsweep"),
        Face::Pick {
            shown: "xhigh".into(),
            options: words(&JOB_EFFORTS)
        }
    );
    assert_eq!(
        model_value(&s, "docsweep", "Gemini 4 Argon"),
        "Gemini 4 Argon",
        "no agy value off Antigravity"
    );
    assert_eq!(fallback_hover(&s, "docsweep"), None);
    // on Antigravity with a model agy does not list: shown as stored, with Claude's efforts
    let odd = read_with("jobset-odd", "sonnet", "xhigh", "antigravity", true);
    assert_eq!(
        model_face(&odd, "docsweep"),
        Face::Pick {
            shown: "sonnet".into(),
            options: words(&NAMES)
        }
    );
    assert_eq!(
        effort_face(&odd, "docsweep"),
        Face::Pick {
            shown: "xhigh".into(),
            options: words(&JOB_EFFORTS)
        }
    );
}

#[test]
fn the_fallback_list_says_so_in_the_hover() {
    let s = read_with(
        "jobset-fallback",
        "gemini-3.8-flash",
        "low",
        "antigravity",
        false,
    );
    assert_eq!(
        model_face(&s, "docsweep"),
        Face::Pick {
            shown: "Gemini 3.8 Flash".into(),
            options: words(&NAMES)
        },
        "the list in code"
    );
    let hover = fallback_hover(&s, "docsweep").expect("no hover for the fallback list");
    assert_eq!(hover, "Antigravity's list could not be read (state/agy-models.json is not there yet). This is the fallback list.");
    assert_eq!(
        fallback_hover(&s, "groom"),
        None,
        "a job on another source does not use the list"
    );
    let rec = Recorder::new();
    let h = drawn(&s, &rec);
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

/// The card's picture for the ux-check (only with BOARD_PICTURES set): a paused job, and jobs on Antigravity with a
/// Gemini model, a model with no efforts and an effort its model lacks
#[test]
fn the_jobs_card_draws_a_paused_job_and_the_antigravity_pickers() {
    let t = Tools::new("jobset-picture");
    let job = |model: &str, effort: &str| json!({"model": model, "effort": effort, "source": "antigravity"});
    let all = json!({"docsweep": job("gemini-4-argon", "low"), "triage": job("gemini-3.8-flash", "low"), "groom": job("claude-opus-5-5", "max")});
    t.file("state/sessions.json", &all.to_string());
    t.file("state/antigravity.on", ""); // Antigravity runs, so each Source reads its pick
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
    for (face, shown) in [
        ("docsweep model", "Gemini 4 Argon"),
        ("triage effort", "none"),
        ("groom effort", "max"),
        ("doctor effort", "high"),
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

/// The Jobs card with its Settings part open, over made-up job rows, and its picture when BOARD_PICTURES names a folder
fn jobs_card(sessions: Value) -> Harness<'static, Board> {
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
    let mut h = jobs_card(json!({}));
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
    ); // their When cell
    assert_eq!(
        h.query_all_by_label("on news").count(),
        1,
        "the Groom has no time: its When cell"
    );
    assert_eq!(
        h.query_all_by_label("once a day").count(),
        1,
        "the Refactor finder has no time: its When cell"
    );
    assert_eq!(
        h.query_all_by_label("in each release").count(),
        1,
        "the Docs sweep has no time: its When cell"
    );
    common::picture(&mut h, "jobs-card", Some(frame));
}

#[test]
fn excluded_models_stay_out_of_job_dropdowns() {
    let mut s = read_with(
        "jobset-excluded",
        "gemini-3.8-flash",
        "low",
        "antigravity",
        true,
    );
    s.orders
        .excluded
        .entry("antigravity".into())
        .or_default()
        .push("gemini-4-argon".into());
    assert_eq!(
        model_face(&s, "docsweep"),
        Face::Pick {
            shown: "Gemini 3.8 Flash".into(),
            options: words(&["Gemini 3.8 Flash"])
        }
    );
    // API credit and subscription jobs omit models excluded on their source
    let mut api = read_with("jobset-api-excluded", "opus", "high", "api", true);
    api.models = vec![
        prw_dev::reader::models::ModelRow {
            alias: "opus".into(),
            version: "Opus 5.5".into(),
            line: String::new(),
        },
        prw_dev::reader::models::ModelRow {
            alias: "sonnet".into(),
            version: "Sonnet 5.5".into(),
            line: String::new(),
        },
    ];
    api.orders
        .excluded
        .insert("api".into(), vec!["sonnet".into()]);
    assert_eq!(
        model_face(&api, "docsweep"),
        Face::Pick {
            shown: "Opus 5.5".into(),
            options: words(&["Opus 5.5"])
        }
    );
}
