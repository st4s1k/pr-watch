// The runners' Settings, read by the window from real files in a made-up tools folder: a value it does not know is an
// error (drawn red, counted in the header), never a default; a missing one is the runner's own default; the model rows
// come from the newest session that ran on an alias, else Claude Code's own cache.
mod common;
use common::saved;
use common::{drawn_from, fold, texts_and_dots, Tools, WIDE};
use egui_kittest::kittest::{NodeT, Queryable};
use prw_dev::reader::settings::{self, Settings, Source};
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::json;

fn read_in(t: &Tools) -> Settings {
    let home = t.path().join("home");
    settings::read(
        &mut Kept::default(),
        &t.path().join("state"),
        &t.path().join("sessions"),
        &home,
    )
}

fn put(t: &Tools, sessions: serde_json::Value) {
    t.file("state/sessions.json", &sessions.to_string());
}

#[test]
fn antigravity_source_shows_antigravity() {
    let t = Tools::new("set-agy");
    put(&t, json!({"tools": {"source": "antigravity"}}));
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
    put(&t, json!({"tools": {"source": "banana"}}));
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
    // the face shows the value it does not know, in red, with the why on hover
    let mut r = saved();
    r["settings"] = made["settings"].clone();
    let mut h = drawn_from(Board::new(r), WIDE);
    fold(&mut h, "Settings");
    let (texts, _) = texts_and_dots(&h);
    let face = texts
        .iter()
        .find(|t| t.words == "banana")
        .expect("the face says banana");
    assert_eq!(face.colour, prw_dev::theme::RED);
    assert_eq!(
        h.get_by_label("source tools")
            .accesskit_node()
            .description()
            .is_some_and(|d| d.contains("banana")),
        true
    );
}

#[test]
fn a_bad_model_and_effort_are_red() {
    let t = Tools::new("set-bad");
    put(
        &t,
        json!({"tools": {"build": {"model": "bad model", "effort": "x"}, "plan": {"model": "opus", "effort": "max"}},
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
    let size = s.by_size.plan["M"].clone().unwrap_err();
    assert!(size.contains("\"x\""), "{size}");
    assert_eq!(s.by_size.plan["S"], Ok("medium".to_string()));
    assert_eq!(s.by_size.build["M"], Ok("medium".to_string()));
}

#[test]
fn a_missing_value_is_the_runners_default() {
    let t = Tools::new("set-missing");
    let s = read_in(&t);
    assert_eq!(s.lanes.len(), 5);
    for lane in s.lanes.values() {
        assert_eq!(
            (lane.plan.model.as_deref(), lane.plan.effort.as_deref()),
            (Ok("opus"), Ok("by-size"))
        );
        assert_eq!(
            (lane.build.model.as_deref(), lane.build.effort.as_deref()),
            (Ok("sonnet"), Ok("by-size"))
        );
        assert_eq!(
            (lane.workflows, lane.source.clone()),
            (false, Ok(Source::Order))
        );
    }
    assert_eq!((s.by_size.plan.len(), s.by_size.build.len()), (4, 4));
    assert_eq!(s.by_size.plan["XL"], Ok("high".to_string()));
    assert_eq!(s.by_size.build["XL"], Ok("xhigh".to_string()));
    assert_eq!(
        (
            s.api_credit,
            s.antigravity_on,
            s.antigravity_until,
            s.used_up
        ),
        (false, false, Ok(None), Ok(None))
    );
}

#[test]
fn a_job_reads_its_own_key_and_a_missing_one_is_what_it_used_before() {
    let t = Tools::new("set-jobs");
    put(
        &t,
        json!({"groom": {"model": "sonnet", "effort": "low", "source": "subscription"}}),
    );
    let s = read_in(&t);
    assert_eq!(s.jobs.len(), 5);
    let finder = &s.jobs["finder"];
    assert_eq!(
        (finder.model.as_deref(), finder.effort.as_deref()),
        (Ok("fable"), Ok("high")),
        "the finder defaults to Fable at high"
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
        (Ok("opus"), Ok("high"), &Ok(Source::Order))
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
        json!({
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
    ); // no key reads Order, not the runner's pick
    assert!(triage
        .effort
        .as_ref()
        .unwrap_err()
        .contains("triage effort \"by-size\""));
    let rec = prw_dev::Recorder::new();
    let mut h = common::running(saved(), &rec, WIDE);
    fold(&mut h, "Jobs settings"); // the jobs' pickers are in the Jobs card's own Settings part
    for job in ["groom", "docsweep", "doctor", "triage", "finder"] {
        h.get_by_label(&format!("{job} model"));
        h.get_by_label(&format!("{job} effort"));
        h.get_by_label(&format!("source {job}"));
    }
    common::choose(&mut h, "groom model", "Sonnet 5.5");
    common::choose(&mut h, "groom effort", "low");
    common::choose(&mut h, "source groom", "Subscription");
    common::wait_for(&mut h, &rec, 3);
    assert_eq!(
        rec.calls(),
        [
            "set-setting groom model sonnet",
            "set-setting groom effort low",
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
        2,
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
    put(&t, json!({"bySize": {"XL": "low"}}));
    let s = read_in(&t);
    assert_eq!(s.by_size.plan["XL"], Ok("low".to_string()));
    assert_eq!(s.by_size.build["XL"], Ok("xhigh".to_string()));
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
    t.file("state/antigravity-until", "1793386606\n");
    t.file(
        "state/api-credit.json",
        r#"{"spent": 1, "used_up_at": "2026-10-25T09:23:28.286Z"}"#,
    );
    let s = read_in(&t);
    assert_eq!(
        (s.api_credit, s.antigravity_on, s.antigravity_until),
        (true, true, Ok(Some(1793386606)))
    );
    assert_eq!(s.used_up, Ok(Some(1792920208)));
    t.file("state/antigravity-until", "0\n");
    assert_eq!(read_in(&t).antigravity_until, Ok(None));
    t.file("state/antigravity-until", "x\n");
    let s = read_in(&t);
    assert!(s.antigravity_until.unwrap_err().contains("\"x\""));
    t.file("state/api-credit.json", r#"{"used_up_at": "tuesday"}"#);
    assert!(read_in(&t).used_up.unwrap_err().contains("\"tuesday\""));
}

#[test]
fn a_pool_is_open_by_the_sessions_own_rule() {
    use prw_dev::session::pool::Pool;
    let t = Tools::new("set-low");
    let now = jiff::Timestamp::now().as_second();
    let quota = |at: i64, claude: u8, neon: u8| {
        let out = format!("Claude and GPT models\tWeekly Limit Remaining\t{claude}%\t2026-11-13T16:41:42Z\nGemini Models\tFive Hour Limit Remaining\t{neon}%\t2026-11-13T16:41:42Z\nGemini 4 Argon\tGemini 4 Argon Weekly Limit\t0%\t2026-11-14T00:54:15Z\n"); // Argon spent: this test is about the other two
        t.file(
            "state/.progress-quota.json",
            &serde_json::json!({"at": at, "ok": true, "out": out}).to_string(),
        );
        read_in(&t).pools_open
    };
    assert_eq!(quota(now, 0, 90), []); // the switch is off: no pool
    t.file("state/antigravity.on", "x");
    assert_eq!(quota(now, 0, 90), [Pool::Gemini]); // Claude at 0 %: skipped, Neon's pool is not
    assert_eq!(quota(now, 90, 0), [Pool::Claude]); // Neon at 0 %: skipped
    assert_eq!(quota(now, 90, 1), [Pool::Claude, Pool::Gemini]); // Neon at 1 %: used until empty
    assert_eq!(quota(now - 20 * 60, 0, 0), Pool::ALL); // a read 20 minutes old
    assert_eq!(quota(now, 50, 50), [Pool::Claude, Pool::Gemini]); // Argon is spent
    t.file("state/antigravity-until", &format!("{}\n", now + 3600)); // a refusal rests the Claude pool, Neon's pool is not asked
    assert_eq!(read_in(&t).pools_open, [Pool::Gemini]);
}

#[test]
fn argons_pool_is_open_by_its_own_week() {
    use prw_dev::session::pool::Pool;
    let t = Tools::new("set-argon");
    let now = jiff::Timestamp::now().as_second();
    t.file("state/antigravity.on", "x");
    let out = "Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-11-13T16:41:42Z\nGemini Models\tWeekly Limit Remaining\t0%\t2026-11-13T16:41:42Z\nGemini 4 Argon\tGemini 4 Argon Weekly Limit\t100%\t2026-11-14T00:54:15Z\n";
    t.file(
        "state/.progress-quota.json",
        &serde_json::json!({"at": now, "ok": true, "out": out}).to_string(),
    );
    assert_eq!(read_in(&t).pools_open, [Pool::Argon]); // Claude and Gemini empty, Argon at 100 %
    t.file(
        "state/antigravity-argon-until",
        &format!("{}\n", now + 3600),
    ); // an Argon refusal rests Argon alone
    assert_eq!(read_in(&t).pools_open, []);
}

/// A session's three files: its answer's .how (the stage first), and the .model the init event kept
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

#[test]
fn with_no_session_the_claude_json_cache_does() {
    let t = Tools::new("set-cache");
    t.file(
        "home/.claude.json",
        &json!({"additionalModelOptionsCache": [{"label": "Sonnet", "description": "Sonnet 5.5"}]})
            .to_string(),
    );
    let rows = read_in(&t).models;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            rows[0].alias.as_str(),
            rows[0].version.as_str(),
            rows[0].line.as_str()
        ),
        ("sonnet", "Sonnet 5.5", "")
    );
    let none = Tools::new("set-nocache");
    assert!(read_in(&none).models.is_empty());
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
    assert_eq!(s.by_size.review["M"].model, Ok("opus".to_string())); // the defaults
    assert_eq!(
        (
            s.by_size.review["L"].model.clone(),
            s.by_size.review["XL"].effort.clone()
        ),
        (Ok("opus".to_string()), Ok("high".to_string()))
    );
    assert!(!s.by_size.review.contains_key("S"));
    put(
        &t,
        json!({"bySize": {"review": {"M": {"model": "claude-sonnet-5-5", "effort": "high"}, "L": {"model": "Haiku"}, "XL": {"effort": "huge"}}}}),
    );
    let s = read_in(&t);
    assert!(s.by_size.review["M"]
        .model
        .clone()
        .unwrap_err()
        .contains("by size review M model \"claude-sonnet-5-5\""));
    assert!(s.by_size.review["L"].model.is_err() && s.by_size.review["XL"].effort.is_err());
    assert_eq!(s.by_size.review["M"].effort, Ok("high".to_string()));
    assert_eq!(s.unread().len(), 3); // each counted in the header
}

#[test]
fn no_source_key_reads_order() {
    let t = Tools::new("set-order");
    put(
        &t,
        json!({"tools": {"source": "antigravity"}, "groom": {"model": "sonnet"}, "app": {"source": "api"}}),
    );
    let s = read_in(&t);
    assert_eq!(s.lanes["bugs"].source, Ok(Source::Order)); // a lane with no key
    assert_eq!(
        (s.lanes["tools"].source.clone(), s.lanes[""].source.clone()),
        (Ok(Source::Antigravity), Ok(Source::Api))
    );
    assert_eq!(s.jobs["groom"].source, Ok(Source::Order)); // a job with no key, though the app runner picks Api
    assert_eq!(s.jobs["doctor"].source, Ok(Source::Order));
}

#[test]
fn set_setting_order_removes_the_key() {
    use prw_dev::cmds::setsetting::SetSetting;
    let t = Tools::new("set-order-set");
    put(
        &t,
        json!({"tools": {"source": "antigravity", "workflows": true}, "docsweep": {"model": "sonnet", "source": "api"}}),
    );
    let args = |list: &[&str]| list.iter().map(|w| w.to_string()).collect::<Vec<_>>();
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
    // another part set later leaves Order as no key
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
    let asked = |lane: &str| vec![lane.to_string(), "--source".to_string()];
    let first = || SettingsLine::at(t.path(), &asked("tools"));
    assert_eq!(first(), "subscription"); // both switches off
    t.file("state/api-key.on", "x");
    t.file("state/antigravity.on", "x");
    assert_eq!(first(), "api");
    // the credit rests an hour: Antigravity's Claude is next
    t.file(
        "state/api-credit.json",
        &json!({"used_up_at": jiff::Timestamp::now().to_string()}).to_string(),
    );
    assert_eq!(first(), "antigravity");
    // both switches off: the subscription
    std::fs::remove_file(t.path().join("state/api-key.on")).unwrap();
    std::fs::remove_file(t.path().join("state/antigravity.on")).unwrap();
    assert_eq!(first(), "subscription");
}

#[test]
fn settings_source_skips_a_pool_at_zero_percent_like_the_session() {
    use prw_dev::session::settingsline::SettingsLine;
    let t = Tools::new("set-order-low");
    t.file("state/antigravity.on", "x");
    let asked = vec![
        "tools".to_string(),
        "--stage".to_string(),
        "build".to_string(),
        "--source".to_string(),
    ];
    assert_eq!(SettingsLine::at(t.path(), &asked), "antigravity");
    // Neon's pool at 0 % in a fresh read: the session skips it, so the line says subscription (the build order has no other pool)
    let out = "Gemini Models\tWeekly Limit Remaining\t0%\t2026-11-30T16:41:42Z\n";
    t.file(
        "state/.progress-quota.json",
        &json!({"at": jiff::Timestamp::now().as_second(), "ok": true, "out": out}).to_string(),
    );
    assert_eq!(SettingsLine::at(t.path(), &asked), "subscription");
    // at 1 % it is still used
    let out = "Gemini Models\tWeekly Limit Remaining\t1%\t2026-11-30T16:41:42Z\n";
    t.file(
        "state/.progress-quota.json",
        &json!({"at": jiff::Timestamp::now().as_second(), "ok": true, "out": out}).to_string(),
    );
    assert_eq!(SettingsLine::at(t.path(), &asked), "antigravity");
}

#[test]
fn a_loops_lane_is_on_antigravity_when_its_chain_starts_on_a_ready_pool() {
    use prw_dev::session::settingsline::SettingsLine;
    let t = Tools::new("set-lane-neon");
    t.file("state/antigravity.on", "x");
    let order = json!([
        "antigravity gemini-4-argon",
        "antigravity gemini-4-neon",
        "subscription"
    ]);
    t.file(
        "state/sources.json",
        &json!({"plan": order, "build": order}).to_string(),
    );
    let now = jiff::Timestamp::now().as_second();
    t.file(
        "state/antigravity-argon-until",
        &format!("{}\n", now + 3600),
    ); // Argon's pool rests
    assert!(
        SettingsLine::lane_off_subscription(t.path(), "tools"),
        "Neon's pool runs the lane: the gate does not hold it"
    );
    let out = "Gemini Models\tFive Hour Limit Remaining\t0%\t2026-11-30T16:41:42Z\n";
    t.file(
        "state/.progress-quota.json",
        &json!({"at": now, "ok": true, "out": out}).to_string(),
    );
    assert!(
        !SettingsLine::lane_off_subscription(t.path(), "tools"),
        "Neon at 0 %: the chain starts on the subscription"
    );
}
