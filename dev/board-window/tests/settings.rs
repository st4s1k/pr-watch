use crate::common;
use common::saved;
use common::{drawn_from, fold, keychain, texts_and_dots, Tools, WIDE};
use egui_kittest::kittest::{NodeT, Queryable};
use prw_dev::reader::agy::Keys;
use prw_dev::reader::settings::{self, Rest, RunsWhere, Settings, Source};
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::json;

const CLAUDE_SUB: Step = Step::Agy(Pool::Claude, Way::Subscription);
const GEMINI_SUB: Step = Step::Agy(Pool::Gemini, Way::Subscription);
const CLAUDE_API: Step = Step::Agy(Pool::Claude, Way::Api);
const GEMINI_API: Step = Step::Agy(Pool::Gemini, Way::Api);

fn read_in(t: &Tools) -> Settings {
    let home = t.path().join("home");
    settings::read(
        &mut Kept::default(),
        &t.path().join("state"),
        &t.path().join("sessions"),
        &home,
    )
}

fn sub(s: &Settings) -> settings::BySize {
    s.by_size.table("subscription")
}

fn put(t: &Tools, sessions: &serde_json::Value) {
    t.file("state/sessions.json", &sessions.to_string());
}

#[test]
fn antigravity_source_shows_antigravity() {
    let t = Tools::new("set-agy");
    put(&t, &json!({"tools": {"source": "antigravity"}}));
    assert_eq!(read_in(&t).lanes["tools"].source, Ok(Source::Antigravity));
    t.file("state/antigravity.on", "");
    let mut r = saved();
    r["settings"] = json!(read_in(&t));
    r["waiting"] = json!(null);
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Settings");
    assert_eq!(
        h.get_by_label("source tools").value().as_deref(),
        Some("Antigravity")
    );
}

#[test]
fn an_unknown_source_is_red_not_api_credit() {
    let t = Tools::new("set-banana");
    put(&t, &json!({"tools": {"source": "banana"}}));
    let why = read_in(&t).lanes["tools"].source.clone().unwrap_err();
    assert!(why.starts_with("state/sessions.json"), "{why}");
    assert!(why.contains("\"banana\""), "{why}");
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let unread = made["unread"].as_array().unwrap();
    assert!(
        unread
            .iter()
            .any(|x| x.as_str().unwrap().starts_with("Settings: ")
                && x.as_str().unwrap().contains("banana")),
        "{unread:?}"
    );
    let mut r = saved();
    r["settings"] = made["settings"].clone();
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Settings");
    let (texts, _) = texts_and_dots(&h);
    let face = texts
        .iter()
        .find(|t| t.words == "banana")
        .expect("the face says banana");
    assert_eq!(face.colour, prw_ui::theme::SPRING_NIGHT.red);
    assert!(h
        .get_by_label("source tools")
        .accesskit_node()
        .description()
        .is_some_and(|d| d.contains("banana")));
}

#[test]
fn a_bad_model_and_effort_are_red() {
    let t = Tools::new("set-bad");
    put(
        &t,
        &json!({"tools": {"build": {"model": "bad model", "effort": "x"}, "plan": {"model": "opus", "effort": "max"}},
        "bySize": {"plan": {"M": "x"}}}),
    );
    let s = read_in(&t);
    let tools = &s.lanes["tools"];
    assert_eq!(tools.plan.model, Ok("opus".to_string()));
    assert_eq!(tools.plan.effort, Ok("max".to_string()));
    let model = tools.build.model.clone().unwrap_err();
    assert!(model.contains("tools build model \"bad model\""), "{model}");
    let effort = tools.build.effort.clone().unwrap_err();
    assert!(effort.contains("tools build effort \"x\""), "{effort}");
    let size = sub(&s).plan["M"].effort.clone().unwrap_err();
    assert!(size.contains("\"x\""), "{size}");
    assert_eq!(sub(&s).plan["S"].effort, Ok("medium".to_string()));
    assert_eq!(sub(&s).build["M"].effort, Ok("medium".to_string()));
}

#[test]
fn a_missing_value_is_the_runners_default() {
    let t = Tools::new("set-missing");
    let s = read_in(&t);
    assert_eq!(s.lanes.len(), 5);
    for key in ["", "bugs", "refactor"] {
        let lane = &s.lanes[key];
        for stage in [&lane.plan, &lane.build] {
            assert_eq!(
                (stage.model.as_deref(), stage.effort.as_deref()),
                (Ok("by-size"), Ok("by-size"))
            );
        }
    }
    for lane in s.lanes.values() {
        assert_eq!(
            (lane.workflows, lane.source.clone()),
            (false, Ok(Source::Order))
        );
    }
    assert_eq!((sub(&s).plan.len(), sub(&s).build.len()), (4, 4));
    assert_eq!(sub(&s).plan["XL"].model, Ok("fable".to_string()));
    assert_eq!(sub(&s).build["XL"].effort, Ok("high".to_string()));
    assert_eq!(
        (s.on.is_on(Step::Api), s.on.any_agy(), s.used_up.clone()),
        (false, false, Ok(None))
    );
    for step in Step::AGY {
        assert_eq!(s.rest_of(step), Rest::default(), "{}", step.word());
    }
}

#[test]
fn with_nothing_saved_only_the_finder_runs_on_fable() {
    let t = Tools::new("set-jobs-none");
    put(&t, &json!({}));
    let s = read_in(&t);
    for (key, model) in [
        ("groom", "opus"),
        ("optimizer", "opus"),
        ("finder", "fable"),
    ] {
        let job = &s.jobs[key];
        assert_eq!(
            (job.model.as_deref(), job.effort.as_deref()),
            (Ok(model), Ok("high")),
            "{key}"
        );
    }
}

#[test]
fn a_job_reads_its_own_key_and_a_missing_one_is_what_it_used_before() {
    let t = Tools::new("set-jobs");
    put(
        &t,
        &json!({"groom": {"model": "sonnet", "effort": "low", "source": "subscription"}}),
    );
    let s = read_in(&t);
    assert_eq!(s.jobs.len(), 10);
    let dig = &s.jobs["dig"];
    assert_eq!(
        (dig.model.as_deref(), dig.effort.as_deref()),
        (Ok("opus"), Ok("high")),
        "the dig defaults to Opus at high, never Fable"
    );
    let finder = &s.jobs["finder"];
    assert_eq!(
        (finder.model.as_deref(), finder.effort.as_deref()),
        (Ok("fable"), Ok("high")),
        "the finder defaults to Fable at high"
    );
    let optimizer = &s.jobs["optimizer"];
    assert_eq!(
        (optimizer.model.as_deref(), optimizer.effort.as_deref()),
        (Ok("opus"), Ok("high")),
        "the optimizer defaults to Opus at high, never Fable"
    );
    let groom = &s.jobs["groom"];
    assert_eq!(
        (
            groom.model.as_deref(),
            groom.effort.as_deref(),
            &groom.source
        ),
        (Ok("sonnet"), Ok("low"), &Ok(Source::Subscription))
    );
    let doctor = &s.jobs["doctor"];
    assert_eq!(
        (
            doctor.model.as_deref(),
            doctor.effort.as_deref(),
            &doctor.source
        ),
        (Ok("opus"), Ok("medium"), &Ok(Source::Order))
    );
    let docsweep = &s.jobs["docsweep"];
    assert_eq!(
        (
            docsweep.model.as_deref(),
            docsweep.effort.as_deref(),
            &docsweep.source
        ),
        (Ok("sonnet"), Ok("medium"), &Ok(Source::Order))
    );
    put(
        &t,
        &json!({
            "app": {"plan": {"model": "fable", "effort": "by-size"}, "source": "antigravity"},
            "bySize": {"plan": {"M": "max"}},
            "triage": {"effort": "by-size"}
        }),
    );
    let s = read_in(&t);
    let triage = &s.jobs["triage"];
    assert_eq!(
        (triage.model.as_deref(), &triage.source),
        (Ok("fable"), &Ok(Source::Order))
    );
    assert!(triage
        .effort
        .as_ref()
        .unwrap_err()
        .contains("triage effort \"by-size\""));
    let rec = prw_dev::Recorder::new();
    let mut h = common::running(saved(), &rec, WIDE);
    fold(&mut h, "Jobs settings");
    for job in [
        "groom",
        "dig",
        "docsweep",
        "doctor",
        "triage",
        "finder",
        "optimizer",
    ] {
        h.get_by_label(&format!("{job} model"));
        h.get_by_label(&format!("{job} effort"));
        h.get_by_label(&format!("source {job}"));
    }
    common::choose(&mut h, "groom model", "Sonnet 5.5");
    common::choose(&mut h, "groom effort", "low");
    common::choose(&mut h, "source groom", "Claude subscription");
    common::wait_for(&mut h, &rec, 3);
    assert_eq!(
        rec.calls(),
        [
            "set-setting groom subscription model sonnet",
            "set-setting groom subscription effort low",
            "set-setting groom source subscription"
        ]
    );
}

#[test]
fn a_source_set_to_antigravity_marks_the_list_stale() {
    use prw_dev::cmds::setsetting::SetSetting;
    use prw_dev::reader::agy::{self, AgyCatalog};
    let t = Tools::new("set-agy-stale");
    let state = t.path().join("state");
    let now = 1_800_000_000;
    t.file("state/sessions.json", "{}");
    agy::keep_read(t.path(), Ok(AgyCatalog::fallback("")), now);
    let set = |part: &str, value: &str| {
        SetSetting::run(t.path(), &["docsweep", part, value].map(String::from), true).unwrap()
    };
    set("source", "subscription");
    set("model", "sonnet");
    assert!(
        !agy::stale(&state, now + 60),
        "no other change reads agy again"
    );
    set("source", "antigravity");
    assert!(
        agy::stale(&state, now + 60),
        "its pickers now list agy's models: read again"
    );
    assert_eq!(read_in(&t).jobs["docsweep"].source, Ok(Source::Antigravity));
    assert_eq!(
        read_in(&t).agy.names().len(),
        4,
        "the kept list stays until the new read"
    );
    set("model", "gemini-3.8-flash");
    assert_eq!(
        read_in(&t).jobs["docsweep"].model,
        Ok("gemini-3.8-flash".into()),
        "agy's value is stored whole"
    );
}

#[test]
fn an_old_flat_by_size_is_the_plan_row() {
    let t = Tools::new("set-flat");
    put(&t, &json!({"bySize": {"XL": "low"}}));
    let s = read_in(&t);
    assert_eq!(sub(&s).plan["XL"].effort, Ok("low".to_string()));
    assert_eq!(sub(&s).build["XL"].effort, Ok("high".to_string()));
}

fn cells(s: &Settings, word: &str, stage: &str) -> Vec<(String, String, String)> {
    s.by_size
        .table(word)
        .row(stage)
        .iter()
        .map(|(size, cell)| {
            (
                size.clone(),
                cell.model.clone().unwrap(),
                cell.effort.clone().unwrap(),
            )
        })
        .collect()
}

fn rows(list: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    let mut rows: Vec<_> = list
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
    rows.sort();
    rows
}

fn sorted(mut cells: Vec<(String, String, String)>) -> Vec<(String, String, String)> {
    cells.sort();
    cells
}

#[test]
fn the_gemini_subscription_table_starts_from_neon_and_the_orchestrator_for_l_builds_only() {
    let t = Tools::new("set-gemini-seed");
    let s = read_in(&t);
    let word = GEMINI_SUB.word();
    assert_eq!(
        sorted(cells(&s, word, "plan")),
        rows(&[
            ("S", "gemini-4-neon", "low"),
            ("M", "gemini-4-neon", "medium"),
            ("L", "gemini-4-neon", "high"),
            ("XL", "gemini-4-neon", "xhigh"),
        ])
    );
    assert_eq!(
        sorted(cells(&s, word, "build")),
        rows(&[
            ("S", "gemini-4-neon", "low"),
            ("M", "gemini-4-neon", "medium"),
            ("L", "gemini-pro-orchestrator-neon", "high"),
            ("XL", "gemini-4-neon", "high"),
        ])
    );
    assert_eq!(
        sorted(cells(&s, word, "review")),
        rows(&[
            ("M", "gemini-4-neon", "medium"),
            ("L", "gemini-4-neon", "high"),
            ("XL", "gemini-4-neon", "xhigh"),
        ])
    );
    let orchestrators: Vec<String> = ["plan", "build", "review"]
        .iter()
        .flat_map(|stage| cells(&s, word, stage))
        .filter(|(.., model, _)| model.contains("orchestrator"))
        .map(|(size, ..)| size)
        .collect();
    assert_eq!(orchestrators, ["L"]);
}

#[test]
fn the_gemini_api_table_is_the_claude_table_through_the_equal_levels() {
    let t = Tools::new("set-gemini-api-seed");
    let s = read_in(&t);
    let word = GEMINI_API.word();
    assert_eq!(
        sorted(cells(&s, word, "plan")),
        rows(&[
            ("S", "gemini-4-neon", "low"),
            ("M", "gemini-4-neon", "medium"),
            ("L", "gemini-4-neon", "medium"),
            ("XL", "gemini-4-neon", "xhigh"),
        ])
    );
    assert_eq!(
        sorted(cells(&s, word, "build")),
        rows(&[
            ("S", "gemini-4-neon", "low"),
            ("M", "gemini-4-neon", "low"),
            ("L", "gemini-4-neon", "low"),
            ("XL", "gemini-4-neon", "medium"),
        ])
    );
    for step in [Step::Subscription, Step::Api] {
        assert_eq!(
            sorted(cells(&s, step.word(), "build")),
            rows(&[
                ("S", "sonnet", "low"),
                ("M", "sonnet", "medium"),
                ("L", "sonnet", "high"),
                ("XL", "opus", "high"),
            ]),
            "{}",
            step.word()
        );
    }
    for step in [CLAUDE_SUB, CLAUDE_API] {
        assert_eq!(
            sorted(cells(&s, step.word(), "build")),
            rows(&[
                ("S", "claude-sonnet-5-5", "low"),
                ("M", "claude-sonnet-5-5", "medium"),
                ("L", "claude-sonnet-5-5", "high"),
                ("XL", "claude-opus-5-5", "high"),
            ]),
            "{}",
            step.word()
        );
    }
}

#[test]
fn a_saved_cell_changes_only_the_table_of_its_source() {
    let t = Tools::new("set-per-source");
    put(
        &t,
        &json!({"bySize": {
            "antigravity-gemini-subscription": {"build": {"L": {"model": "gemini-4-neon", "effort": "xhigh"}}},
            "antigravity-claude-subscription": {"plan": {"S": {"model": "opus", "effort": "low"}}},
            "api": {"review": {"M": {"model": "sonnet", "effort": "high"}}}
        }}),
    );
    let s = read_in(&t);
    let build = cells(&s, GEMINI_SUB.word(), "build");
    assert!(build.contains(&("L".into(), "gemini-4-neon".into(), "xhigh".into())));
    assert!(build.contains(&("S".into(), "gemini-4-neon".into(), "low".into())));
    assert!(cells(&s, CLAUDE_SUB.word(), "plan").contains(&(
        "S".into(),
        "opus".into(),
        "low".into()
    )));
    assert!(cells(&s, "subscription", "plan").contains(&(
        "S".into(),
        "sonnet".into(),
        "medium".into()
    )));
    assert!(cells(&s, GEMINI_API.word(), "plan").contains(&(
        "S".into(),
        "gemini-4-neon".into(),
        "low".into()
    )));
    let bad = s.by_size.table("api").review["M"].model.clone();
    assert!(bad
        .unwrap_err()
        .contains("by size api review M model \"sonnet\""));
    assert_eq!(s.unread().len(), 1);
}

#[test]
fn a_sessions_json_that_is_no_json_is_red() {
    let t = Tools::new("set-nojson");
    t.file("state/sessions.json", "{ not json");
    let s = read_in(&t);
    for lane in s.lanes.values() {
        for bad in [
            &lane.plan.model,
            &lane.plan.effort,
            &lane.build.model,
            &lane.build.effort,
        ] {
            assert!(bad
                .as_ref()
                .unwrap_err()
                .starts_with("state/sessions.json does not parse"));
        }
        assert!(lane
            .source
            .as_ref()
            .unwrap_err()
            .starts_with("state/sessions.json does not parse"));
    }
    for job in s.jobs.values() {
        for bad in [&job.model, &job.effort] {
            assert!(bad
                .as_ref()
                .unwrap_err()
                .starts_with("state/sessions.json does not parse"));
        }
        assert!(job
            .source
            .as_ref()
            .unwrap_err()
            .starts_with("state/sessions.json does not parse"));
    }
}

#[test]
fn the_switches_until_and_used_up_read() {
    let t = Tools::new("set-switches");
    t.file("state/antigravity.on", "");
    t.file("state/api-key.on", "");
    for old in [
        "antigravity-until",
        "antigravity-key-until",
        "antigravity-gemini-until",
    ] {
        t.file(&format!("state/{old}"), "1793386606\n");
    }
    for step in Step::AGY {
        assert_eq!(read_in(&t).rest_of(step), Rest::default(), "an old file");
    }
    t.file("state/antigravity-gemini-api-until", "1793386606\n");
    t.file("state/antigravity-gemini-api-why", "billing\n");
    let s = read_in(&t);
    assert_eq!(
        s.rest_of(GEMINI_API),
        Rest {
            until: Ok(Some(1793386606)),
            why: "billing".into()
        },
        "the Gemini API source reads its own files"
    );
    for step in [CLAUDE_SUB, GEMINI_SUB, CLAUDE_API] {
        assert_eq!(s.rest_of(step), Rest::default(), "{}", step.word());
    }
    assert_eq!(
        read_in(&t).agy.keys,
        Keys::default(),
        "no list was read yet"
    );
    let keys = json!({"at": 1, "err": "", "models": [], "keys": {"gemini": true, "claude": false}});
    t.file("state/agy-models.json", &keys.to_string());
    assert_eq!(
        read_in(&t).agy.keys,
        Keys {
            gemini: true,
            claude: false
        },
        "the keys the list was read with"
    );
    t.file(
        "state/api-credit.json",
        r#"{"spent": 1, "used_up_at": "2026-10-25T09:23:28.286Z"}"#,
    );
    let s = read_in(&t);
    assert_eq!(
        (
            s.on.is_on(Step::Api),
            s.on.any_agy(),
            s.rest_of(GEMINI_API).until
        ),
        (true, true, Ok(Some(1793386606)))
    );
    assert_eq!(s.used_up, Ok(Some(1792920208)));
    t.file("state/antigravity-gemini-api-until", "0\n");
    assert_eq!(read_in(&t).rest_of(GEMINI_API).until, Ok(None));
    t.file("state/antigravity-gemini-api-until", "x\n");
    let s = read_in(&t);
    assert!(s.rest_of(GEMINI_API).until.unwrap_err().contains("\"x\""));
    for step in [CLAUDE_SUB, GEMINI_SUB, CLAUDE_API] {
        assert_eq!(
            s.rest_of(step).until,
            Ok(None),
            "an unreadable file is the error of its own source only"
        );
    }
    t.file("state/api-credit.json", r#"{"used_up_at": "tuesday"}"#);
    assert!(read_in(&t).used_up.unwrap_err().contains("\"tuesday\""));
}

fn session(t: &Tools, name: &str, how: &str, model: &str) {
    t.file(&format!("sessions/{name}.how"), &format!("{how}\nbugs\n"));
    t.file(&format!("sessions/{name}.model"), model);
}

#[test]
fn the_newest_sessions_model_decides_the_version() {
    let t = Tools::new("set-models");
    session(&t, "2026-10-29-a", "build · opus · high", "claude-opus-5-4");
    session(
        &t,
        "2026-10-30-b",
        "plan · opus · high",
        "claude-opus-5-5[1m]",
    );
    session(
        &t,
        "2026-10-30-c",
        "build · sonnet · high",
        "claude-sonnet-4-5-20250929",
    );
    t.file(
        "home/.claude.json",
        &json!({"additionalModelOptionsCache": [
            {"label": "Opus", "description": "Opus 5.5 · Most capable"},
            {"label": "Fable", "description": "Fable 5.1 · Hardest tasks · and longest"},
            {"label": "Haiku", "description": "Haiku 4.5 · Fastest"},
        ]})
        .to_string(),
    );
    let rows: Vec<_> = read_in(&t)
        .models
        .iter()
        .map(|m| (m.alias.clone(), m.version.clone(), m.line.clone()))
        .collect();
    assert_eq!(
        rows,
        [
            (
                "opus".to_string(),
                "Opus 5.5".to_string(),
                "Most capable".to_string()
            ),
            (
                "fable".to_string(),
                "Fable 5.1".to_string(),
                "Hardest tasks · and longest".to_string()
            ),
            (
                "sonnet".to_string(),
                "Sonnet 4.5".to_string(),
                String::new()
            ),
            (
                "haiku".to_string(),
                "Haiku 4.5".to_string(),
                "Fastest".to_string()
            ),
        ]
    );
}

fn versions(t: &Tools) -> Vec<(String, String)> {
    read_in(t)
        .models
        .into_iter()
        .map(|m| (m.alias, m.version))
        .collect()
}

fn four(versions: [&str; 4]) -> Vec<(String, String)> {
    ["opus", "fable", "sonnet", "haiku"]
        .iter()
        .zip(versions)
        .map(|(alias, version)| ((*alias).to_string(), version.to_string()))
        .collect()
}

#[test]
fn a_model_not_seen_is_listed_too_since_it_can_still_be_picked() {
    let t = Tools::new("set-cache");
    t.file(
        "home/.claude.json",
        &json!({"additionalModelOptionsCache": [{"label": "Sonnet", "description": "Sonnet 5.5"}]})
            .to_string(),
    );
    assert_eq!(
        versions(&t),
        four(["Opus", "Fable", "Sonnet 5.5", "Haiku"]),
        "the CLI's list names Sonnet's version only"
    );
    let none = Tools::new("set-nocache");
    assert_eq!(versions(&none), four(["Opus", "Fable", "Sonnet", "Haiku"]));
}

#[test]
fn models_older_than_the_newest_400_sessions_stay_listed() {
    let t = Tools::new("set-gemini-sessions");
    session(&t, "2026-10-29-a", "build · opus · high", "claude-opus-5-5");
    for n in 0..400 {
        session(
            &t,
            &format!("2026-10-30-{n:03}"),
            "build · gemini-3.8-flash · high",
            "gemini-3.8-flash",
        );
    }
    assert_eq!(versions(&t), four(["Opus", "Fable", "Sonnet", "Haiku"]));
}

#[test]
fn a_pinned_model_wins_over_the_last_seen_version() {
    let pins = |opus: &str| {
        json!({"env": {
            "ANTHROPIC_DEFAULT_OPUS_MODEL": opus,
            "ANTHROPIC_DEFAULT_FABLE_MODEL": "claude-fable-5-2",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL": "",
        }})
        .to_string()
    };
    let t = Tools::new("set-pinned");
    session(&t, "2026-10-30-a", "build · opus · high", "claude-opus-5-5");
    session(
        &t,
        "2026-10-30-b",
        "build · sonnet · high",
        "claude-sonnet-5-5",
    );
    t.file("home/.claude/settings.json", &pins("claude-opus-5-6[1m]"));
    assert_eq!(
        versions(&t),
        four(["Opus 5.6", "Fable 5.2", "Sonnet 5.5", "Haiku"])
    );
    let own = Tools::new("set-pinned-own-folder");
    own.file("home/settings.json", &pins("claude-opus-5-6"));
    assert_eq!(
        versions(&own),
        four(["Opus 5.6", "Fable 5.2", "Sonnet", "Haiku"]),
        "a config folder of its own holds settings.json itself"
    );
}

#[test]
fn a_claude_settings_file_that_does_not_parse_leaves_the_last_seen_version() {
    let t = Tools::new("set-pins-broken");
    session(&t, "2026-10-30-a", "build · opus · high", "claude-opus-5-5");
    for text in ["{\"env\": {", "[]", "{\"env\": 3}"] {
        t.file("home/.claude/settings.json", text);
        assert_eq!(
            versions(&t),
            four(["Opus 5.5", "Fable", "Sonnet", "Haiku"]),
            "{text}"
        );
    }
}

#[test]
fn a_model_id_in_words() {
    use prw_dev::reader::models::name;
    assert_eq!(name("claude-opus-5-5"), "Opus 5.5");
    assert_eq!(name("claude-haiku-4-5-20251001"), "Haiku 4.5");
    assert_eq!(name("claude-sonnet-4-20250514"), "Sonnet 4");
    assert_eq!(
        name("us.anthropic.claude-opus-4-1-20250805-v1:0"),
        "Opus 4.1"
    );
    assert_eq!(name("claude-opus-5-5[1m]"), "Opus 5.5 1M");
    assert_eq!(name("opus"), "Opus");
    assert_eq!(name("some model"), "some model");
    assert_eq!(name(""), "");
}

#[test]
fn the_foot_line_shows_at_600_not_at_700() {
    let why = prw_dev::settings::two_rows_why(Some(617.0), 600.0).unwrap();
    assert!(why.contains("623 pt") && why.contains("has 600"), "{why}");
    assert_eq!(prw_dev::settings::two_rows_why(Some(623.0), 700.0), None);
    assert_eq!(prw_dev::settings::two_rows_why(None, 600.0), None);
}

#[test]
fn a_saved_sonnet_review_reads_as_unknown() {
    let t = Tools::new("set-review");
    let s = read_in(&t);
    assert_eq!(sub(&s).review["M"].model, Ok("opus".to_string()));
    assert_eq!(
        (
            sub(&s).review["L"].model.clone(),
            sub(&s).review["XL"].effort.clone()
        ),
        (Ok("opus".to_string()), Ok("high".to_string()))
    );
    assert!(!sub(&s).review.contains_key("S"));
    put(
        &t,
        &json!({"bySize": {"review": {"M": {"model": "claude-sonnet-5-5", "effort": "high"}, "L": {"model": "Haiku"}, "XL": {"effort": "huge"}}}}),
    );
    let s = read_in(&t);
    assert!(sub(&s).review["M"]
        .model
        .clone()
        .unwrap_err()
        .contains("by size subscription review M model \"claude-sonnet-5-5\""));
    assert!(sub(&s).review["L"].model.is_err() && sub(&s).review["XL"].effort.is_err());
    assert_eq!(sub(&s).review["M"].effort, Ok("high".to_string()));
    assert_eq!(s.unread().len(), 3);
}

#[test]
fn no_source_key_reads_order() {
    let t = Tools::new("set-order");
    put(
        &t,
        &json!({"tools": {"source": "antigravity"}, "groom": {"model": "sonnet"}, "app": {"source": "api"}}),
    );
    let s = read_in(&t);
    assert_eq!(s.lanes["bugs"].source, Ok(Source::Order));
    assert_eq!(
        (s.lanes["tools"].source.clone(), s.lanes[""].source.clone()),
        (Ok(Source::Antigravity), Ok(Source::Api))
    );
    assert_eq!(s.jobs["groom"].source, Ok(Source::Order));
    assert_eq!(s.jobs["doctor"].source, Ok(Source::Order));
}

#[test]
fn set_setting_order_removes_the_key() {
    use prw_dev::cmds::setsetting::SetSetting;
    let t = Tools::new("set-order-set");
    put(
        &t,
        &json!({"tools": {"source": "antigravity", "workflows": true}, "docsweep": {"model": "sonnet", "source": "api"}}),
    );
    let args = |list: &[&str]| {
        list.iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
    };
    SetSetting::run(t.path(), &args(&["tools", "source", "order"]), false).unwrap();
    SetSetting::run(t.path(), &args(&["docsweep", "source", "order"]), false).unwrap();
    let all: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(t.path().join("state/sessions.json")).unwrap(),
    )
    .unwrap();
    assert!(
        all["tools"].get("source").is_none() && all["docsweep"].get("source").is_none(),
        "{all}"
    );
    assert_eq!(
        (
            all["tools"]["workflows"].clone(),
            all["docsweep"]["model"].clone()
        ),
        (json!(true), json!("sonnet"))
    );
    assert_eq!(read_in(&t).lanes["tools"].source, Ok(Source::Order));
    SetSetting::run(t.path(), &args(&["tools", "build.model", "opus"]), false).unwrap();
    SetSetting::run(t.path(), &args(&["docsweep", "effort", "low"]), false).unwrap();
    let all: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(t.path().join("state/sessions.json")).unwrap(),
    )
    .unwrap();
    assert!(
        all["tools"].get("source").is_none() && all["docsweep"].get("source").is_none(),
        "{all}"
    );
    SetSetting::run(t.path(), &args(&["tools", "source", "api"]), false).unwrap();
    assert_eq!(read_in(&t).lanes["tools"].source, Ok(Source::Api));
}

#[test]
fn settings_source_of_an_order_row_is_its_first_ready_step() {
    use prw_dev::session::settingsline::SettingsLine;
    let t = Tools::new("set-order-first");
    keychain(t.path(), true);
    let asked = |lane: &str| vec![lane.to_string(), "--source".to_string()];
    let first = || SettingsLine::at(t.path(), &asked("tools"));
    assert_eq!(first(), "subscription");
    t.file("state/antigravity.on", "x");
    assert_eq!(first(), "antigravity");
    t.file("state/api-key.on", "x");
    assert_eq!(first(), "antigravity");
    std::fs::remove_file(t.path().join("state/antigravity.on")).unwrap();
    assert_eq!(
        first(),
        "subscription",
        "the default order puts the subscription before the credit"
    );
    t.file(
        "state/sources.json",
        r#"{"plan":["api","subscription"],"build":["api","subscription"],"order_version":2}"#,
    );
    assert_eq!(first(), "api");
    t.file(
        "state/api-credit.json",
        &json!({"used_up_at": jiff::Timestamp::now().to_string()}).to_string(),
    );
    assert_eq!(first(), "subscription");
}

#[test]
fn an_old_quota_read_holds_no_step_back() {
    use prw_dev::session::settingsline::SettingsLine;
    let t = Tools::new("set-order-low");
    keychain(t.path(), true);
    t.file("state/antigravity.on", "x");
    let asked = ["tools", "--stage", "build", "--source"].map(String::from);
    let out = "Gemini Models\tWeekly Limit Remaining\t0%\t2026-11-30T16:41:42Z\n";
    t.file(
        "state/.progress-quota.json",
        &json!({"at": jiff::Timestamp::now().as_second(), "ok": true, "out": out}).to_string(),
    );
    assert_eq!(SettingsLine::at(t.path(), &asked), "antigravity");
}

#[test]
fn an_old_by_size_without_models_takes_the_default_models() {
    let t = Tools::new("set-old-by-size");
    put(
        &t,
        &json!({"bySize": {"plan": {"S": "low"}, "build": {"XL": "max"}}}),
    );
    let s = read_in(&t);
    let cell = |stage: &str, size: &str| {
        let table = s.by_size.table("subscription");
        let got = &table.row(stage)[size];
        (got.model.clone().unwrap(), got.effort.clone().unwrap())
    };
    assert_eq!(cell("plan", "S"), ("sonnet".into(), "low".into()));
    assert_eq!(cell("build", "XL"), ("opus".into(), "max".into()));
    assert!(s.unread().is_empty(), "{:?}", s.unread());
}

#[test]
fn runners_without_a_file_take_their_defaults() {
    let t = Tools::new("set-lane-defaults");
    let s = read_in(&t);
    for key in ["", "bugs", "testfix", "tools", "refactor"] {
        let lane = &s.lanes[key];
        for stage in [&lane.plan, &lane.build] {
            assert_eq!(
                (stage.model.as_deref(), stage.effort.as_deref()),
                (Ok("by-size"), Ok("by-size")),
                "{key}"
            );
        }
    }
}

#[test]
fn runs_on_reads_mac_cloud_and_red() {
    let t = Tools::new("set-runs-on");
    assert_eq!(read_in(&t).lanes["tools"].runs_on, Ok(RunsWhere::Mac));
    put(
        &t,
        &json!({"tools": {"runs_on": "cloud"}, "bugs": {"runs_on": "mac"}, "tests": {"runs_on": "moon"}}),
    );
    let read = read_in(&t);
    assert_eq!(read.lanes["tools"].runs_on, Ok(RunsWhere::Cloud));
    assert_eq!(read.lanes["bugs"].runs_on, Ok(RunsWhere::Mac));
    assert_eq!(read.lanes["refactor"].runs_on, Ok(RunsWhere::Mac));
    let why = read.lanes["testfix"].runs_on.clone().unwrap_err();
    assert!(
        why.contains("tests runs_on \"moon\" is not a place"),
        "{why}"
    );
    assert!(read
        .unread()
        .iter()
        .any(|line| line.starts_with("Settings: ") && line.contains("is not a place")));
}

#[test]
fn the_runs_on_column_says_this_machine_not_mac() {
    let rec = prw_dev::Recorder::new();
    let mut h = common::running(saved(), &rec, WIDE);
    fold(&mut h, "Settings");
    assert_eq!(
        h.get_by_label("runs on tools").value().as_deref(),
        Some("This machine")
    );
    common::choose(&mut h, "runs on tools", "Cloud");
    common::choose(&mut h, "runs on tools", "This machine");
    common::wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        [
            "set-setting tools runs_on cloud",
            "set-setting tools runs_on mac"
        ]
    );
    let (texts, _) = texts_and_dots(&h);
    assert!(!texts.iter().any(|t| t.words == "Mac"), "no Mac face");
}

#[test]
fn held_pools_are_read_while_they_last() {
    let t = Tools::new("held-pools");
    let at = |hours: i64| {
        (jiff::Zoned::now() + jiff::SignedDuration::from_hours(hours))
            .strftime("%Y-%m-%dT%H:%M:%S")
            .to_string()
    };
    let held = |look: i64| json!({"since": at(-2), "week_reset": at(48), "goes_on": at(5), "next_look": at(look)});
    assert!(read_in(&t).held.pools.is_empty(), "no file");
    t.file(
        "state/gate-pools.json",
        &json!({
            "antigravity-claude-subscription": held(-1),
            "antigravity-gemini-subscription": json!({"since": at(-6), "week_reset": at(48), "goes_on": at(-1), "next_look": at(-1)}),
        })
        .to_string(),
    );
    let pools = read_in(&t).held.pools;
    assert_eq!(pools.len(), 1);
    assert_eq!(pools[0].step, CLAUDE_SUB);
    assert!(pools[0].goes_on.is_some());
}

#[test]
fn tests_and_tools_default_to_by_size() {
    let s = Settings::default();
    for key in ["testfix", "tools"] {
        let lane = &s.lanes[key];
        assert_eq!(lane.plan.model.as_deref(), Ok("by-size"));
        assert_eq!(lane.plan.effort.as_deref(), Ok("by-size"));
        assert_eq!(lane.build.model.as_deref(), Ok("by-size"));
        assert_eq!(lane.build.effort.as_deref(), Ok("by-size"));
    }
}

#[test]
fn agy_claude_by_size_and_job_defaults_use_catalog_ids() {
    let s = Settings::default();
    assert_eq!(
        s.by_size.cell(CLAUDE_SUB.word(), "plan", "XL"),
        ("claude-opus-5-5".into(), "high".into())
    );
    assert_eq!(
        s.by_size.cell(CLAUDE_SUB.word(), "review", "M"),
        ("claude-opus-5-5".into(), "medium".into())
    );
    assert_eq!(
        s.jobs["groom"].cell(CLAUDE_SUB.word()),
        ("claude-opus-5-5".into(), "high".into())
    );
    assert_eq!(
        s.jobs["queue-add"].cell(CLAUDE_SUB.word()),
        ("claude-sonnet-5-5".into(), "low".into())
    );
}

#[test]
fn set_setting_refuses_claude_only_on_antigravity_and_unlisted_agy_effort() {
    use prw_dev::cmds::setsetting::SetSetting;
    let t = Tools::new("set-refuse-agy");
    put(
        &t,
        &json!({
            "tools": {"source": "antigravity"},
            "bugs": {"source": "api"}
        }),
    );
    let args = |list: &[&str]| {
        list.iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert!(SetSetting::run(t.path(), &args(&["tools", "workflows", "true"]), false).is_err());
    assert!(SetSetting::run(t.path(), &args(&["tools", "runs_on", "cloud"]), false).is_err());
    assert!(SetSetting::run(t.path(), &args(&["bugs", "runs_on", "cloud"]), false).is_err());
    assert!(SetSetting::run(
        t.path(),
        &args(&["by-size", GEMINI_SUB.word(), "build", "XL", "effort", "max"]),
        false
    )
    .is_err());
    assert!(SetSetting::run(
        t.path(),
        &args(&["groom", CLAUDE_SUB.word(), "effort", "max"]),
        false
    )
    .is_err());
}

#[test]
fn by_size_names_model_and_effort_rows() {
    use prw_dev::settings::{BY_SIZE_EFFORT_LABEL, BY_SIZE_MODEL_LABEL};
    let mut r = saved();
    r["waiting"] = json!(null);
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Settings");
    let first_pick = h.get_by_label("by size plan s model").rect();
    let models: Vec<_> = h
        .query_all_by_label(BY_SIZE_MODEL_LABEL)
        .filter(|n| n.rect().max.x <= first_pick.min.x)
        .collect();
    let efforts: Vec<_> = h
        .query_all_by_label(BY_SIZE_EFFORT_LABEL)
        .filter(|n| n.rect().max.x <= first_pick.min.x)
        .collect();
    assert_eq!(models.len(), 3, "Plan, Build and Review each show Model");
    assert_eq!(efforts.len(), 3, "Plan, Build and Review each show Effort");
}

#[test]
fn set_setting_over_unparseable_sessions_json_refuses_and_writes_nothing() {
    use prw_dev::cmds::setsetting::SetSetting;
    let t = Tools::new("set-broken-json");
    t.file("state/sessions.json", "{");
    let err = SetSetting::run(
        t.path(),
        &["docsweep", "model", "sonnet"].map(String::from),
        true,
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("sessions.json"),
        "unexpected error: {err}"
    );
    assert_eq!(
        std::fs::read_to_string(t.path().join("state/sessions.json")).unwrap(),
        "{"
    );
    let log = std::fs::read_to_string(t.path().join("state/runner.log")).unwrap_or_default();
    assert!(!log.contains("setting: "), "unexpected log: {log}");
}

#[test]
fn set_setting_over_non_object_sessions_json_refuses_and_writes_nothing() {
    use prw_dev::cmds::setsetting::SetSetting;
    let t = Tools::new("set-non-object-json");
    t.file("state/sessions.json", "[1]");
    let err = SetSetting::run(
        t.path(),
        &["docsweep", "model", "sonnet"].map(String::from),
        true,
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("sessions.json"),
        "unexpected error: {err}"
    );
    assert_eq!(
        std::fs::read_to_string(t.path().join("state/sessions.json")).unwrap(),
        "[1]"
    );
    let log = std::fs::read_to_string(t.path().join("state/runner.log")).unwrap_or_default();
    assert!(!log.contains("setting: "), "unexpected log: {log}");
}

#[test]
fn set_setting_with_missing_sessions_json_writes_the_file() {
    use prw_dev::cmds::setsetting::SetSetting;
    let t = Tools::new("set-missing-json");
    SetSetting::run(
        t.path(),
        &["docsweep", "model", "sonnet"].map(String::from),
        true,
    )
    .unwrap();
    let written = std::fs::read_to_string(t.path().join("state/sessions.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&written).unwrap();
    assert!(parsed.is_object(), "expected object: {written}");
}
