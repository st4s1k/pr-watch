use crate::common;
use common::{card, choose, fold, picture, running, saved, set, settle, wait_for, H, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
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
    choose(&mut h, "Build step 2 source", "Claude subscription");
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
fn the_plan_list_names_the_two_claude_code_sources_with_claude() {
    let h = open(saved(), &Recorder::new());
    let shown: Vec<String> = (1..=6)
        .filter_map(|i| h.get_by_label(&format!("Plan step {i} source")).value())
        .collect();
    assert!(
        shown.contains(&"Claude subscription".to_string()),
        "{shown:?}"
    );
    assert!(
        shown.contains(&"Claude API credit".to_string()),
        "{shown:?}"
    );
    assert!(!shown
        .iter()
        .any(|s| s == "Subscription" || s == "API credit"));
}

#[test]
fn the_order_tables_hold_the_six_sources_with_no_model_column() {
    let labels = [
        "Antigravity Claude subscription",
        "Antigravity Gemini subscription",
        "Claude subscription",
        "Claude API credit",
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
    h.get_by_label("Antigravity Claude API, no key in the keychain");
    h.get_by_label("Antigravity Gemini API, no key in the keychain");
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
