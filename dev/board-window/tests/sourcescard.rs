use crate::common;
use common::{
    card, choose, fold, picture, running, saved, set, settle, texts_and_dots, wait_for, H, WIDE,
};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::agy;
use prw_dev::Recorder;
use serde_json::Value;

fn open(read: Value, rec: &Recorder) -> H {
    let mut h = running(read, rec, WIDE);
    for title in ["Settings", "Jobs settings"] {
        fold(&mut h, title);
    }
    for _ in 0..3 {
        settle(&mut h);
    }
    h
}

#[test]
fn add_remove_and_move_presses_run_set_order() {
    let rec = Recorder::new();
    let mut h = open(saved(), &rec);
    choose(&mut h, "Plan add step", "Antigravity Claude API");
    wait_for(&mut h, &rec, 1);
    choose(&mut h, "Build step 2 source", "Subscription");
    wait_for(&mut h, &rec, 2);
    let frame = card(&h, "SOURCES").frame;
    let press = |h: &mut H, step: &str, name: &str| {
        let row = h.get_by_label(&format!("{step} source")).rect();
        h.query_all(By::new().label(name).role(Role::Button))
            .find(|n| {
                frame.contains(n.rect().center()) && row.y_range().contains(n.rect().center().y)
            })
            .unwrap_or_else(|| panic!("no {name} on {step}"))
            .click();
    };
    press(&mut h, "Plan step 1", "Move down");
    wait_for(&mut h, &rec, 3);
    press(&mut h, "Plan step 2", "Move up");
    wait_for(&mut h, &rec, 4);
    press(&mut h, "Plan step 2", "Remove step");
    wait_for(&mut h, &rec, 5);
    assert_eq!(
        rec.calls(),
        [
            "set-order plan add antigravity-claude-api",
            "set-order build source 2 subscription",
            "set-order plan down 1",
            "set-order plan up 2",
            "set-order plan remove 2",
        ]
    );
}

#[test]
fn the_order_tables_hold_the_six_sources_with_no_model_column() {
    let labels = [
        "Antigravity Claude subscription",
        "Antigravity Gemini subscription",
        "Subscription",
        "API credit",
        "Antigravity Claude API",
        "Antigravity Gemini API",
    ];
    let mut h = open(saved(), &Recorder::new());
    for stage in ["Plan", "Build"] {
        for (i, label) in labels.iter().enumerate() {
            assert_eq!(
                h.get_by_label(&format!("{stage} step {} source", i + 1))
                    .value()
                    .as_deref(),
                Some(*label),
                "{stage} {}",
                i + 1
            );
        }
        assert_eq!(
            h.query_all(By::new().label(&format!("{stage} step 1 model")))
                .count(),
            0,
            "no Model column"
        );
    }
    let add = h.get_by_label("Plan add step").rect();
    h.get_by_label("Plan add step").click();
    settle(&mut h);
    let at: Vec<f32> = labels
        .iter()
        .map(|label| {
            h.query_all(By::new().label(label))
                .filter(|n| n.accesskit_node().role() != Role::Label && n.rect().min.y > add.min.y)
                .map(|n| n.rect().min.y)
                .next()
                .unwrap_or_else(|| panic!("no {label} in the dropdown"))
        })
        .collect();
    assert!(
        at.windows(2).all(|pair| pair[0] < pair[1]),
        "the six labels in order: {at:?}"
    );
    h.get_by_label("Plan add step").click();
    settle(&mut h);
    let frame = card(&h, "SOURCES").frame;
    picture(&mut h, "sources", Some(frame));
}

#[test]
fn excluded_rows_render_and_add_or_remove_calls_set_order_exclude() {
    let rec = Recorder::new();
    let mut r = saved();
    set(&mut r, |s| {
        s.orders
            .excluded
            .entry("antigravity".into())
            .or_default()
            .insert(0, "gemini-4-neon".into());
    });
    let mut h = open(r, &rec);
    let frame = card(&h, "SOURCES").frame;
    let (texts, _) = texts_and_dots(&h);
    assert!(
        texts.iter().any(|x| x.words
            == "Build: Antigravity Gemini subscription is skipped, it is excluded"
            && frame.contains(x.rect.center())),
        "no skip line for the Gemini subscription step: {:?}",
        texts
            .iter()
            .filter(|x| frame.contains(x.rect.center()))
            .map(|x| &x.words)
            .collect::<Vec<_>>()
    );
    let agy_row = texts
        .iter()
        .find(|x| {
            x.words == "Antigravity"
                && frame.contains(x.rect.center())
                && x.rect.center().y > h.get_by_label("Build add step").rect().max.y
        })
        .expect("no Antigravity row in Excluded")
        .rect;
    for model in ["gemini-4-neon", "gemini-4-hydrogen"] {
        assert!(
            texts.iter().any(|x| x.words == model
                && frame.contains(x.rect.center())
                && agy_row.y_range().contains(x.rect.center().y)),
            "missing {model} on Antigravity Excluded row"
        );
    }
    choose(&mut h, "Exclude antigravity", "Gemini 3.8 Flash");
    wait_for(&mut h, &rec, 1);
    h.query_all(By::new().label("Remove gemini-4-neon").role(Role::Button))
        .find(|n| {
            frame.contains(n.rect().center()) && agy_row.y_range().contains(n.rect().center().y)
        })
        .expect("no Remove gemini-4-neon button")
        .click();
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        [
            "set-order exclude antigravity add gemini-3.8-flash",
            "set-order exclude antigravity remove gemini-4-neon",
        ]
    );
}

#[test]
fn skip_lines_cover_order_rows() {
    let list = r#"{"at":1,"err":"","models":[{"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high"]}]}"#;
    let mut r = saved();
    set(&mut r, |s| {
        s.agy = agy::cached(Some(list));
        s.orders
            .excluded
            .insert("api".into(), vec!["sonnet".into()]);
        s.orders
            .excluded
            .insert("antigravity".into(), vec!["gemini-4-neon".into()]);
    });
    let h = open(r, &Recorder::new());
    let frame = card(&h, "SOURCES").frame;
    let (texts, _) = texts_and_dots(&h);
    let in_card: Vec<&str> = texts
        .iter()
        .filter(|x| frame.contains(x.rect.center()))
        .map(|x| x.words.as_str())
        .collect();
    assert!(
        in_card
            .iter()
            .any(|w| w.starts_with("App features build: API credit ")
                && w.ends_with(" is skipped, it is excluded")),
        "missing Order runner API skip line: {in_card:?}"
    );
    assert!(
        in_card
            .iter()
            .any(|w| w == &"Build: Antigravity Gemini subscription is skipped, it is excluded"),
        "missing Build order Antigravity skip line: {in_card:?}"
    );
}

#[test]
fn skip_lines_cover_agy_full_claude_ids_when_alias_is_excluded() {
    let mut r = saved();
    set(&mut r, |s| {
        s.orders
            .excluded
            .insert("subscription".into(), vec!["opus".into()]);
        s.orders
            .excluded
            .insert("api".into(), vec!["sonnet".into()]);
        s.jobs.get_mut("doctor").unwrap().source =
            Ok(prw_dev::reader::settings::Source::Antigravity);
        s.jobs.get_mut("doctor").unwrap().model = Ok("claude-opus-5-5".into());
        s.jobs.get_mut("docsweep").unwrap().source = Ok(prw_dev::reader::settings::Source::Order);
        s.jobs.get_mut("docsweep").unwrap().model = Ok("claude-sonnet-5-5".into());
    });
    let h = open(r, &Recorder::new());
    let frame = card(&h, "SOURCES").frame;
    let (texts, _) = texts_and_dots(&h);
    let in_card: Vec<&str> = texts
        .iter()
        .filter(|x| frame.contains(x.rect.center()))
        .map(|x| x.words.as_str())
        .collect();
    assert!(
        in_card
            .iter()
            .any(|w| w.starts_with("Doctors: Subscription ")
                && !w.contains("claude-opus-5-5")
                && w.ends_with(" is skipped, it is excluded")),
        "missing Subscription skip line for job with full Claude id: {in_card:?}"
    );
    assert!(
        in_card
            .iter()
            .any(|w| w.starts_with("Docs sweep, release: API credit ")
                && !w.contains("claude-sonnet-5-5")
                && w.ends_with(" is skipped, it is excluded")),
        "missing API skip line for job with full Claude id: {in_card:?}"
    );
}

#[test]
fn skip_lines_use_equal_mapped_claude_model_for_non_claude_rows() {
    let mut r = saved();
    set(&mut r, |s| {
        s.orders
            .excluded
            .insert("subscription".into(), vec!["opus".into()]);
        s.orders
            .excluded
            .insert("api".into(), vec!["sonnet".into()]);
        s.jobs.get_mut("docsweep").unwrap().source = Ok(prw_dev::reader::settings::Source::Order);
        s.jobs.get_mut("docsweep").unwrap().model = Ok("gemini-4-neon".into());
        s.jobs.get_mut("docsweep").unwrap().effort = Ok("high".into());
    });
    let h = open(r, &Recorder::new());
    let frame = card(&h, "SOURCES").frame;
    let (texts, _) = texts_and_dots(&h);
    let in_card: Vec<&str> = texts
        .iter()
        .filter(|x| frame.contains(x.rect.center()))
        .map(|x| x.words.as_str())
        .collect();
    assert!(
        in_card.iter().any(|w| w.starts_with("Docs sweep, release: API credit Sonnet") && w.ends_with(" is skipped, it is excluded")),
        "missing API credit Sonnet skip line for Neon high docsweep (a build falls to its own Sonnet): {in_card:?}"
    );
    assert!(
        in_card.iter().all(|w| !w.starts_with("Docs sweep, release: Subscription ")),
        "opus Subscription exclusion must not flag Neon high docsweep (it falls to Sonnet): {in_card:?}"
    );
}

#[test]
fn excluded_row_wraps_when_many_models_are_excluded() {
    let rec = Recorder::new();
    let list = r#"{"at":1,"err":"","models":[
        {"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high"]},
        {"value":"gemini-4-argon","name":"Gemini 4 Argon","efforts":["low","medium","high"]},
        {"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":["low","medium","high"]}
    ]}"#;
    let mut r = saved();
    set(&mut r, |s| {
        s.agy = agy::cached(Some(list));
        s.orders.excluded.insert(
            "antigravity".into(),
            vec![
                "gemini-4-argon".into(),
                "gemini-4-hydrogen".into(),
                "gemini-3.8-flash".into(),
                "gemini-4-helium".into(),
            ],
        );
    });
    let mut h = open(r, &rec);
    let frame = card(&h, "SOURCES").frame;
    for label in [
        "Remove Gemini 4 Argon",
        "Remove gemini-4-hydrogen",
        "Remove Gemini 3.8 Flash",
        "Remove gemini-4-helium",
    ] {
        let btn = h.get_by_label(label);
        let rect = btn.rect();
        assert!(
            rect.min.x >= frame.min.x && rect.max.x <= frame.max.x && rect.max.y <= frame.max.y,
            "{label} clips outside Sources card: {rect:?} vs {frame:?}"
        );
    }
    let pick = h.get_by_label("Exclude antigravity").rect();
    assert!(
        pick.min.x >= frame.min.x && pick.max.x <= frame.max.x && pick.max.y <= frame.max.y,
        "Exclude antigravity clips outside Sources card: {pick:?} vs {frame:?}"
    );
    h.get_by_label("Remove gemini-4-helium").click();
    wait_for(&mut h, &rec, 1);
    choose(&mut h, "Exclude antigravity", "Gemini 4 Neon");
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        [
            "set-order exclude antigravity remove gemini-4-helium",
            "set-order exclude antigravity add gemini-4-neon",
        ]
    );
}

#[test]
fn equal_levels_table_renders_and_edits_call_set_order_equal() {
    let list = r#"{"at":1,"err":"","models":[
        {"value":"gemini-4-neon","name":"Gemini 4 Neon","efforts":["low","medium","high","xhigh"]},
        {"value":"gemini-4-argon","name":"Gemini 4 Argon","efforts":["low","medium","high"]},
        {"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":["low","medium","high"]}
    ]}"#;
    let rec = Recorder::new();
    let mut r = saved();
    set(&mut r, |s| {
        s.agy = agy::cached(Some(list));
        s.orders
            .excluded
            .entry("antigravity".into())
            .or_default()
            .push("gemini-4-argon".into());
    });
    let mut h = open(r, &rec);
    let frame = card(&h, "SOURCES").frame;

    for i in 1..=10 {
        for part in ["from model", "from effort", "to model", "to effort"] {
            let label = format!("Equal level {i} {part}");
            let rect = h.get_by_label(&label).rect();
            assert!(
                rect.min.x >= frame.min.x && rect.max.x <= frame.max.x && rect.max.y <= frame.max.y,
                "{label} clips outside Sources card: {rect:?} vs {frame:?}"
            );
        }
    }
    assert_eq!(
        h.get_by_label("Equal level 1 from model")
            .value()
            .as_deref(),
        Some("Sonnet 5.5")
    );
    assert_eq!(
        h.get_by_label("Equal level 1 from effort")
            .value()
            .as_deref(),
        Some("low")
    );
    assert_eq!(
        h.get_by_label("Equal level 1 to model").value().as_deref(),
        Some("Gemini 4 Neon")
    );
    assert_eq!(
        h.get_by_label("Equal level 1 to effort").value().as_deref(),
        Some("low")
    );
    assert_eq!(
        h.get_by_label("Equal level 10 from model")
            .value()
            .as_deref(),
        Some("Fable 5.1")
    );
    assert_eq!(
        h.get_by_label("Equal level 10 to effort")
            .value()
            .as_deref(),
        Some("xhigh")
    );

    h.get_by_label("Equal level 1 to model").click();
    settle(&mut h);
    let argon_in_menu = h
        .query_all(By::new().label("Gemini 4 Argon"))
        .any(|n| n.accesskit_node().role() != Role::Label);
    assert!(
        !argon_in_menu,
        "excluded Antigravity model should leave Equal levels dropdown"
    );
    h.get_by_label("Equal level 1 to model").click();
    settle(&mut h);

    choose(&mut h, "Equal level 1 from model", "Opus 5.5");
    wait_for(&mut h, &rec, 1);
    choose(&mut h, "Equal level 1 to effort", "xhigh");
    wait_for(&mut h, &rec, 2);
    h.query_all(By::new().label("Add level").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()))
        .expect("no Add level button in SOURCES")
        .click();
    wait_for(&mut h, &rec, 3);
    let row1 = h.get_by_label("Equal level 1 from model").rect();
    h.query_all(By::new().label("Remove equal level").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()) && row1.y_range().contains(n.rect().center().y))
        .expect("no Remove equal level on row 1")
        .click();
    wait_for(&mut h, &rec, 4);
    assert_eq!(
        rec.calls(),
        [
            "set-order equal set 1 from-model opus",
            "set-order equal set 1 to-effort xhigh",
            "set-order equal add opus low gemini-4-neon low",
            "set-order equal remove 1",
        ]
    );
}

#[test]
fn the_antigravity_row_has_no_quota_link() {
    let mut r = saved();
    set(&mut r, |s| s.antigravity_on = true);
    let mut h = open(r, &Recorder::new());
    let frame = card(&h, "SOURCES").frame;
    picture(&mut h, "sources-antigravity", Some(frame));
    assert_eq!(h.query_all(By::new().label("Quota")).count(), 0);
}

#[test]
fn each_api_source_with_no_key_has_its_own_line_in_the_keychain_note() {
    let mut r = saved();
    set(&mut r, |s| {
        s.antigravity_on = true;
        s.agy.keys = prw_dev::reader::agy::Keys::default();
    });
    let mut h = open(r, &Recorder::new());
    let frame = card(&h, "SOURCES").frame;
    picture(&mut h, "sources-antigravity-no-key", Some(frame));
    h.get_by_label("Claude API, no key in the keychain");
    h.get_by_label("Gemini API, no key in the keychain");
}

#[test]
fn antigravity_off_json_reads_as_the_time_it_was_switched_off() {
    use prw_dev::reader::settings;
    use prw_dev::reader::Kept;
    let t = common::Tools::new("sources-off-reads");
    let read = |t: &common::Tools| {
        settings::read(
            &mut Kept::default(),
            &t.path().join("state"),
            &t.path().join("sessions"),
            &t.path().join("home"),
        )
    };
    assert_eq!(read(&t).antigravity_off_at, Ok(None));
    t.file(
        "state/antigravity-off.json",
        r#"{"at": "2026-12-03T14:25:00.000Z"}"#,
    );
    assert_eq!(read(&t).antigravity_off_at, Ok(Some(1_796_307_900)));
    t.file("state/antigravity-off.json", r#"{"at": "soon"}"#);
    assert!(read(&t).antigravity_off_at.is_err());
    assert!(read(&t)
        .unread()
        .iter()
        .any(|line| line.contains("antigravity-off.json")));
}

#[test]
fn a_switch_off_for_the_sign_in_shows_its_reason_in_amber() {
    let mut r = saved();
    set(&mut r, |s| {
        s.antigravity_on = false;
        s.antigravity_off_at = Ok(Some(jiff::Timestamp::now().as_second()));
    });
    let h = open(r, &Recorder::new());
    h.get_by_label_contains(
        "An Antigravity Gemini API session ran on the Google sign-in. Check the key, then turn it on.",
    );
}

#[test]
fn a_used_up_credit_says_the_subscription_runs_meanwhile() {
    let mut r = saved();
    set(&mut r, |s| {
        s.api_credit = true;
        s.used_up = Ok(Some(jiff::Timestamp::now().as_second()));
    });
    let h = open(r, &Recorder::new());
    h.get_by_label_contains("Sessions run on the subscription meanwhile.");
    h.get_by_label_contains("tries again");
}
