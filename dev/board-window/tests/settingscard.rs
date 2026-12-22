use crate::common;
use common::{drawn_from, fold, saved, settle, WIDE};
use eframe::egui::{accesskit::Role, Rect};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::Harness;
use prw_dev::session::masters::Masters;
use prw_dev::Board;

const RUNNERS: [&str; 5] = ["runner", "bugs", "testfix", "tools", "refactor"];

fn open(width: f32) -> Harness<'static, Board> {
    opened(saved(), width)
}

fn opened(read: serde_json::Value, width: f32) -> Harness<'static, Board> {
    let mut h = drawn_from(Board::new(read), width);
    fold(&mut h, "Settings");
    for _ in 0..3 {
        settle(&mut h);
    }
    h
}

fn face(h: &Harness<'static, Board>, name: &str) -> Rect {
    h.query_all(By::new().role(Role::ComboBox).label(name))
        .next()
        .unwrap_or_else(|| panic!("no face {name}"))
        .rect()
}

fn one_column(h: &Harness<'static, Board>, what: &str, names: &[String]) {
    let rects: Vec<Rect> = names.iter().map(|n| face(h, n)).collect();
    let (lo, hi) = (
        rects.iter().map(|r| r.min.x).fold(f32::MAX, f32::min),
        rects.iter().map(|r| r.min.x).fold(f32::MIN, f32::max),
    );
    assert!(hi - lo <= 0.5, "{what}: the faces start at {lo}..{hi}");
    let (lo, hi) = (
        rects.iter().map(|r| r.max.x).fold(f32::MAX, f32::min),
        rects.iter().map(|r| r.max.x).fold(f32::MIN, f32::max),
    );
    assert!(hi - lo <= 0.5, "{what}: the faces end at {lo}..{hi}");
}

fn of_runners(stage: &str, what: &str) -> Vec<String> {
    RUNNERS
        .iter()
        .map(|r| format!("{r} {stage} {what}"))
        .collect()
}

#[test]
fn every_face_of_a_column_ends_on_one_x() {
    let h = open(WIDE);
    for (stage, what) in [
        ("plan", "model"),
        ("plan", "effort"),
        ("build", "model"),
        ("build", "effort"),
    ] {
        one_column(
            &h,
            &format!("{stage} {what}, one line"),
            &of_runners(stage, what),
        );
    }
    let source: Vec<String> = RUNNERS.iter().map(|r| format!("source {r}")).collect();
    one_column(&h, "source, one line", &source);

    let h = open(624.0);
    let (model, effort) = (
        face(&h, "runner plan model"),
        face(&h, "runner plan effort"),
    );
    assert!(
        effort.min.y > model.max.y - 1.0,
        "624 pt is not two lines a runner: {model:?} {effort:?}"
    );
    for stage in ["plan", "build"] {
        let both: Vec<String> = ["model", "effort"]
            .iter()
            .flat_map(|w| of_runners(stage, w))
            .collect();
        one_column(&h, &format!("{stage}, two lines"), &both);
    }
    one_column(&h, "source, two lines", &source);
}

#[test]
fn by_size_stands_under_the_runners_columns() {
    let h = open(WIDE);
    let under = [
        ("s", "plan model"),
        ("m", "plan effort"),
        ("l", "build model"),
        ("xl", "build effort"),
    ];
    for (size, column) in under {
        let above = face(&h, &format!("runner {column}"));
        for stage in ["plan", "build"] {
            let got = face(&h, &format!("by size {stage} {size} effort"));
            assert!(
                (got.min.x - above.min.x).abs() <= 0.5,
                "{stage} {size} starts at {}, {column} at {}",
                got.min.x,
                above.min.x
            );
            assert!(
                (got.max.x - above.max.x).abs() <= 0.5,
                "{stage} {size} ends at {}, {column} at {}",
                got.max.x,
                above.max.x
            );
        }
    }
}

#[test]
fn by_size_stands_under_the_runners_columns_in_two_lines_too() {
    let h = open(624.0);
    for (size, above) in [
        ("s", "runner plan model"),
        ("m", "runner build model"),
        ("l", "source runner"),
    ] {
        let above = face(&h, above);
        for stage in ["plan", "build"] {
            let got = face(&h, &format!("by size {stage} {size} effort"));
            assert!(
                (got.min.x - above.min.x).abs() <= 0.5,
                "{stage} {size} starts at {}, its column at {}",
                got.min.x,
                above.min.x
            );
            assert!(
                (got.max.x - above.max.x).abs() <= 0.5,
                "{stage} {size} ends at {}, its column at {}",
                got.max.x,
                above.max.x
            );
        }
    }
}

#[test]
fn a_pick_that_makes_the_widest_face_new_lines_its_column_up_again() {
    let mut r = saved();
    for stage in ["plan", "build"] {
        r["settings"]["by_size"]["tables"]["subscription"][stage]["S"]["model"]["Ok"] =
            "opus".into();
    }
    r["settings"]["lanes"]["testfix"]["plan"]["model"]["Ok"] = "opus".into();
    let mut h = opened(r, WIDE);
    let before = face(&h, "runner plan model").width();
    common::choose(&mut h, "bugs plan model", "Sonnet 5.5");
    for _ in 0..3 {
        settle(&mut h);
    }
    let after = face(&h, "runner plan model").width();
    assert!(
        after > before,
        "the column did not grow with its widest face: {before} then {after}"
    );
    one_column(&h, "plan model after a pick", &of_runners("plan", "model"));
}

#[test]
fn the_jobs_faces_of_a_column_end_on_one_x() {
    let mut h = drawn_from(Board::new(saved()), WIDE);
    fold(&mut h, "Jobs settings");
    for _ in 0..3 {
        settle(&mut h);
    }
    let jobs = [
        "groom",
        "dig",
        "docsweep",
        "doctor",
        "triage",
        "finder",
        "optimizer",
    ];
    one_column(&h, "model", &jobs.map(|k| format!("{k} model")));
    one_column(&h, "effort", &jobs.map(|k| format!("{k} effort")));
    one_column(&h, "source", &jobs.map(|k| format!("source {k}")));
}

#[test]
fn the_workflows_switch_starts_under_the_source_text() {
    let h = open(624.0);
    let source = face(&h, "source runner");
    let switch = h.get_by_label("workflows runner").rect();
    let pad = 7.0;
    assert!(
        (switch.min.x - (source.min.x + pad)).abs() <= 1.0,
        "the switch starts at {}, the Source text at {}",
        switch.min.x,
        source.min.x + pad
    );
}

fn with_sources(
    antigravity_on: bool,
    gemini_key: bool,
    rests: &[(prw_dev::reader::sources::Step, i64, &str)],
) -> serde_json::Value {
    use prw_dev::reader::settings::{Rest, Settings};
    let mut r = saved();
    let mut s: Settings = serde_json::from_value(r["settings"].clone()).unwrap();
    s.on = Masters::two(
        s.on.is_on(prw_dev::reader::sources::Step::Api),
        antigravity_on,
    );
    s.agy.keys.gemini = gemini_key;
    s.agy.keys.claude = true;
    s.rests.clear();
    for (step, until, why) in rests {
        s.rests.insert(
            step.word().into(),
            Rest {
                until: Ok(Some(*until)),
                why: (*why).into(),
            },
        );
    }
    r["settings"] = serde_json::to_value(&s).unwrap();
    r
}

fn combo_value(h: &Harness<'static, Board>, name: &str) -> String {
    h.query_all(By::new().role(Role::ComboBox).label(name))
        .next()
        .unwrap_or_else(|| panic!("no combo {name}"))
        .accesskit_node()
        .value()
        .unwrap_or_default()
}

fn has_painted_text(h: &Harness<'static, Board>, needle: &str) -> bool {
    common::texts_and_dots(h)
        .0
        .iter()
        .any(|t| t.words.contains(needle))
}

#[test]
fn a_model_that_never_ran_shows_its_name_in_words_and_the_menu_lists_all_four() {
    use prw_dev::reader::settings::{read, Settings};
    use prw_dev::reader::Kept;

    let t = common::Tools::new("card-no-model-ran");
    let mut r = saved();
    let mut s: Settings = serde_json::from_value(r["settings"].clone()).unwrap();
    s.models = read(
        &mut Kept::default(),
        &t.path().join("state"),
        &t.path().join("sessions"),
        &t.path().join("home"),
    )
    .models;
    s.lanes.get_mut("testfix").unwrap().plan.model = Ok("opus".into());
    r["settings"] = serde_json::to_value(&s).unwrap();
    let mut h = opened(r, WIDE);

    assert_eq!(combo_value(&h, "testfix plan model"), "Opus");
    h.get_by_label("testfix plan model").click();
    settle(&mut h);
    for name in ["Opus", "Fable", "Sonnet", "Haiku"] {
        assert!(
            h.query_all(By::new().role(Role::Button).label(name))
                .next()
                .is_some(),
            "no {name} in the menu"
        );
    }
}

#[test]
fn source_pickers_default_to_in_use_show_notes_and_keep_a_user_pick() {
    use prw_dev::jobset::JOBS_SOURCE;
    use prw_dev::reader::sources::{Pool, Step, Way};
    use prw_dev::settings::BY_SIZE_SOURCE;

    let ahead = jiff::Timestamp::now().as_second() + 3600;
    let csub = Step::Agy(Pool::Claude, Way::Subscription);
    let r = with_sources(true, false, &[(csub, ahead, "billing")]);

    let mut h = opened(r.clone(), WIDE);
    assert_eq!(
        combo_value(&h, BY_SIZE_SOURCE),
        "Antigravity Gemini subscription"
    );
    assert!(
        has_painted_text(&h, "Antigravity Gemini subscription \u{b7} in use"),
        "closed By size picker does not show its note"
    );

    h.get_by_label(BY_SIZE_SOURCE).click();
    settle(&mut h);
    let in_use_rows: Vec<_> = h
        .query_all(By::new().role(Role::Button))
        .filter(|n| n.accesskit_node().description().as_deref() == Some("in use"))
        .collect();
    assert_eq!(in_use_rows.len(), 1, "expected exactly one 'in use' row");
    assert_eq!(
        in_use_rows[0].accesskit_node().label().as_deref(),
        Some("Antigravity Gemini subscription")
    );
    let rest_desc = h
        .query_all(
            By::new()
                .role(Role::Button)
                .label("Antigravity Claude subscription"),
        )
        .next()
        .expect("Claude sub row")
        .accesskit_node()
        .description()
        .unwrap_or_default();
    assert!(
        rest_desc.starts_with("refused, billing, back "),
        "unexpected rest note: {rest_desc}"
    );
    let no_key_desc = h
        .query_all(By::new().role(Role::Button).label("Antigravity Gemini API"))
        .next()
        .expect("Gemini API row")
        .accesskit_node()
        .description();
    assert_eq!(no_key_desc.as_deref(), Some("no key in the keychain"));

    h.query_all(By::new().role(Role::Button).label("Claude subscription"))
        .next()
        .expect("Claude subscription option")
        .click();
    settle(&mut h);
    assert_eq!(combo_value(&h, BY_SIZE_SOURCE), "Claude subscription");

    let r2 = with_sources(true, true, &[]);
    h.state_mut().snap = std::sync::Arc::new(prw_dev::snapshot::Snapshot::of(&r2));
    settle(&mut h);
    assert_eq!(
        combo_value(&h, BY_SIZE_SOURCE),
        "Claude subscription",
        "user pick must stay when in_use moves"
    );
    h.get_by_label(BY_SIZE_SOURCE).click();
    settle(&mut h);
    let moved_in_use = h
        .query_all(
            By::new()
                .role(Role::Button)
                .label("Antigravity Claude subscription"),
        )
        .next()
        .expect("Claude sub row")
        .accesskit_node()
        .description();
    assert_eq!(moved_in_use.as_deref(), Some("in use"));

    let mut hj = drawn_from(Board::new(r), WIDE);
    fold(&mut hj, "Jobs settings");
    for _ in 0..3 {
        settle(&mut hj);
    }
    assert_eq!(
        combo_value(&hj, JOBS_SOURCE),
        "Antigravity Gemini subscription"
    );
    assert!(
        has_painted_text(&hj, "Antigravity Gemini subscription \u{b7} in use"),
        "closed Jobs picker does not show its note"
    );
    assert!(
        has_painted_text(&hj, "Auto"),
        "job row without source pick should read Auto"
    );

    let off = with_sources(false, true, &[]);
    let mut hoff = opened(off, WIDE);
    assert_eq!(combo_value(&hoff, BY_SIZE_SOURCE), "Claude subscription");
    hoff.get_by_label(BY_SIZE_SOURCE).click();
    settle(&mut hoff);
    let off_desc = hoff
        .query_all(
            By::new()
                .role(Role::Button)
                .label("Antigravity Claude subscription"),
        )
        .next()
        .expect("Claude sub row")
        .accesskit_node()
        .description();
    assert_eq!(off_desc.as_deref(), Some("off"));
}

#[test]
fn plan_pick_lists_active_source_models_and_hides_claude_cols_on_agy() {
    use prw_dev::reader::agy::AgyCatalog;
    use prw_dev::reader::settings::Settings;
    use prw_dev::reader::sources::{Pool, Step, Way};

    let mut r = saved();
    let mut s: Settings = serde_json::from_value(r["settings"].clone()).unwrap();
    s.on = Masters::two(false, true);
    s.agy = AgyCatalog::fallback("test");
    s.agy.keys = prw_dev::reader::agy::Keys::ALL;
    s.orders.plan = vec![Step::Agy(Pool::Gemini, Way::Subscription)];
    s.orders.build = s.orders.plan.clone();
    s.lanes.get_mut("testfix").unwrap().plan.model = Ok("sonnet".into());
    r["settings"] = serde_json::to_value(&s).unwrap();
    let mut h = opened(r, WIDE);

    assert_eq!(h.query_all_by_label("Runs on").count(), 0);
    assert_eq!(h.query_all_by_label("Workflows").count(), 0);
    assert_eq!(h.query_all_by_label("runs on runner").count(), 0);
    assert_eq!(h.query_all_by_label("workflows runner").count(), 0);
    assert_eq!(combo_value(&h, "testfix plan model"), "By size");
    let hover = h
        .get_by_label("testfix plan model")
        .accesskit_node()
        .description()
        .unwrap_or_default();
    assert!(
        hover.contains("Antigravity Gemini subscription"),
        "expected active source in hover: {hover}"
    );

    h.get_by_label("testfix plan model").click();
    settle(&mut h);
    assert!(
        h.query_all(By::new().role(Role::Button).label("Gemini 4 Argon"))
            .next()
            .is_some(),
        "expected Gemini model in plan_pick"
    );
    assert!(
        h.query_all(By::new().role(Role::Button).label("Sonnet 5.5"))
            .next()
            .is_none(),
        "Claude model must not be listed on Gemini"
    );
}

#[test]
fn by_size_col_l_fits_orchestrator_neon() {
    use prw_dev::reader::sources::{Pool, Step, Way};
    use prw_dev::settings::BY_SIZE_SOURCE;

    let mut r = saved();
    let mut s: prw_dev::reader::settings::Settings =
        serde_json::from_value(r["settings"].clone()).unwrap();
    s.on = Masters::two(false, true);
    s.agy = prw_dev::reader::agy::cached(Some(
        r#"{"at":1,"err":"","models":[
            {"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high"]},
            {"value":"gemini-pro-orchestrator-neon","name":"Orchestrator (Neon)","efforts":["low","medium","high"]}
        ]}"#,
    ));
    s.orders.plan = vec![Step::Agy(Pool::Gemini, Way::Subscription)];
    s.orders.build = s.orders.plan.clone();
    r["settings"] = serde_json::to_value(&s).unwrap();

    for width in [WIDE, 624.0] {
        let h = opened(r.clone(), width);
        assert_eq!(
            combo_value(&h, BY_SIZE_SOURCE),
            "Antigravity Gemini subscription"
        );
        let rect = face(&h, "by size build l model");
        let text_w = h.ctx.fonts_mut(|f| {
            f.layout_no_wrap(
                "Orchestrator (Neon)".to_string(),
                prw_ui::theme::regular(prw_ui::theme::BODY),
                prw_ui::theme::SPRING_NIGHT.text,
            )
            .size()
            .x
        });
        assert!(
            rect.width() >= text_w + 18.0,
            "at {width}: col L width {} < needed {} + 18",
            rect.width(),
            text_w
        );
    }
}
