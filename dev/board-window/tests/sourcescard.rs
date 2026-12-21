use crate::common;
use common::{card, choose, fold, picture, running, saved, set, settle, wait_for, H, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use prw_dev::reader::sources::{Pool, Step, Way};
use prw_dev::session::masters::Masters;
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

const LEFT_OUT: Step = Step::Agy(Pool::Claude, Way::Api);

fn unmirrored() -> Value {
    let mut r = saved();
    set(&mut r, |s| s.orders.mirror = false);
    r
}

fn plan_without_one() -> Value {
    let mut r = unmirrored();
    set(&mut r, |s| s.orders.plan.retain(|step| *step != LEFT_OUT));
    r
}

fn dropdowns(h: &H, label: &str) -> usize {
    h.query_all(By::new().label(label).role(Role::ComboBox))
        .count()
}

#[test]
fn with_six_steps_a_table_has_no_add_step_row() {
    let h = open(unmirrored(), &Recorder::new());
    for stage in ["Plan", "Build"] {
        assert_eq!(
            h.query_all(By::new().label_contains(&format!("{stage} add step")))
                .count(),
            0,
            "{stage}"
        );
    }
    let h = open(plan_without_one(), &Recorder::new());
    assert_eq!(dropdowns(&h, "Plan add step"), 1);
    assert_eq!(dropdowns(&h, "Build add step"), 0);
}

#[test]
fn the_add_step_menu_holds_only_the_sources_not_in_the_table() {
    let mut h = open(plan_without_one(), &Recorder::new());
    let add = h.get_by_label("Plan add step").rect();
    h.get_by_label("Plan add step").click();
    settle(&mut h);
    let offered: Vec<String> = h
        .query_all(By::new())
        .filter(|n| {
            let label = n.accesskit_node().label();
            Step::ALL
                .iter()
                .any(|step| label.as_deref() == Some(step.label()))
        })
        .filter(|n| n.accesskit_node().role() != Role::Label && n.rect().min.y > add.min.y)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(offered, [LEFT_OUT.label()]);
}

#[test]
fn a_step_shows_its_source_as_plain_text_with_no_dropdown() {
    let h = open(unmirrored(), &Recorder::new());
    for stage in ["Plan", "Build"] {
        for i in 1..=6 {
            let name = format!("{stage} step {i} source");
            assert_eq!(dropdowns(&h, &name), 0, "{name}");
            assert!(h.get_by_label(&name).value().is_some(), "{name}");
        }
    }
}

#[test]
fn add_remove_and_move_presses_run_set_order() {
    let rec = Recorder::new();
    let mut h = open(plan_without_one(), &rec);
    choose(&mut h, "Plan add step", "Antigravity Claude API");
    wait_for(&mut h, &rec, 1);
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
    wait_for(&mut h, &rec, 2);
    press(&mut h, "Plan step 2", "Move up");
    wait_for(&mut h, &rec, 3);
    press(&mut h, "Plan step 2", "Remove step");
    wait_for(&mut h, &rec, 4);
    assert_eq!(
        rec.calls(),
        [
            "set-order plan add antigravity-claude-api",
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
    let h = open(unmirrored(), &Recorder::new());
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
}

#[test]
fn the_add_step_menu_lists_the_six_sources_in_order_when_the_table_is_empty() {
    let mut r = saved();
    set(&mut r, |s| s.orders.plan.clear());
    let mut h = open(r, &Recorder::new());
    let add = h.get_by_label("Plan add step").rect();
    h.get_by_label("Plan add step").click();
    settle(&mut h);
    let at: Vec<f32> = Step::ALL
        .iter()
        .map(|step| {
            h.query_all(By::new().label(step.label()))
                .filter(|n| n.accesskit_node().role() != Role::Label && n.rect().min.y > add.min.y)
                .map(|n| n.rect().min.y)
                .next()
                .unwrap_or_else(|| panic!("no {} in the dropdown", step.label()))
        })
        .collect();
    assert!(
        at.windows(2).all(|pair| pair[0] < pair[1]),
        "the six labels in order: {at:?}"
    );
}

#[test]
fn the_sources_card_with_one_source_to_add() {
    let mut h = open(plan_without_one(), &Recorder::new());
    h.get_by_label("Plan add step").click();
    settle(&mut h);
    let frame = card(&h, "SOURCES").frame;
    picture(&mut h, "sources", Some(frame));
}

#[test]
fn the_antigravity_row_has_no_quota_link() {
    let mut r = saved();
    set(&mut r, |s| s.on = Masters::two(s.on.is_on(Step::Api), true));
    let mut h = open(r, &Recorder::new());
    let frame = card(&h, "SOURCES").frame;
    picture(&mut h, "sources-antigravity", Some(frame));
    assert_eq!(h.query_all(By::new().label("Quota")).count(), 0);
}

#[test]
fn each_api_source_with_no_key_has_its_own_line_in_the_keychain_note() {
    let mut r = saved();
    set(&mut r, |s| {
        s.on = Masters::two(s.on.is_on(Step::Api), true);
        s.agy.keys = prw_dev::reader::agy::Keys::default();
    });
    let mut h = open(r, &Recorder::new());
    let frame = card(&h, "SOURCES").frame;
    picture(&mut h, "sources-antigravity-no-key", Some(frame));
    assert_eq!(
        h.query_all(By::new().label("No key in the keychain"))
            .count(),
        2,
        "one note on each API row"
    );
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
        s.on = Masters::two(s.on.is_on(Step::Api), false);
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
        s.on = Masters::two(true, s.on.any_agy());
        s.used_up = Ok(Some(jiff::Timestamp::now().as_second()));
    });
    let h = open(r, &Recorder::new());
    h.get_by_label_contains("Sessions run on the subscription meanwhile.");
    h.get_by_label_contains("tries again");
}

fn switches_in(h: &H) -> Vec<(f32, String)> {
    let frame = card(h, "SOURCES").frame;
    let mut found: Vec<(f32, String)> = h
        .query_all(By::new().role(Role::Switch))
        .filter(|n| frame.contains(n.rect().center()))
        .map(|n| {
            (
                n.rect().min.y,
                n.accesskit_node().label().unwrap_or_default(),
            )
        })
        .filter(|(_, name)| name != "Mirror Plan" && name != "Fall back on usage gate")
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

fn switch_named<'a>(h: &'a H, name: &'a str) -> egui_kittest::Node<'a> {
    h.query_all(By::new().label(name).role(Role::Switch))
        .next()
        .unwrap_or_else(|| panic!("no switch {name}"))
}

#[test]
fn six_switches_in_source_order_each_runs_source_switch() {
    let rec = Recorder::new();
    let mut h = open(saved(), &rec);
    let names: Vec<String> = switches_in(&h).into_iter().map(|(_, n)| n).collect();
    let want: Vec<&str> = Step::ALL.iter().map(Step::label).collect();
    assert_eq!(names, want);
    switch_named(&h, Step::ALL[1].label()).click();
    wait_for(&mut h, &rec, 1);
    switch_named(&h, Step::Subscription.label()).click();
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        [
            "source-switch antigravity-gemini-subscription on",
            "source-switch subscription off",
        ]
    );
    let frame = card(&h, "SOURCES").frame;
    let row = switch_named(&h, Step::Api.label()).rect();
    let link = h
        .query_all(By::new().label("Billing"))
        .find(|n| frame.contains(n.rect().center()))
        .expect("a Billing link on the card")
        .rect();
    assert!(
        row.y_range().contains(link.center().y),
        "Billing link not aligned with API row"
    );
}

#[test]
fn an_off_source_fades_and_its_controls_still_run_set_order() {
    let rec = Recorder::new();
    let mut h = open(saved(), &rec);
    assert_eq!(
        h.get_by_label("Plan step 4 source")
            .accesskit_node()
            .description()
            .as_deref(),
        Some("off")
    );
    assert_eq!(
        h.get_by_label("Plan step 3 source")
            .accesskit_node()
            .description(),
        None
    );
    let frame = card(&h, "SOURCES").frame;
    let row = h.get_by_label("Plan step 4 source").rect();
    h.query_all(By::new().label("Move up").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()) && row.y_range().contains(n.rect().center().y))
        .expect("Move up on step 4")
        .click();
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-order plan up 4"]);
}

#[test]
fn mirror_on_hides_the_build_table() {
    let rec = Recorder::new();
    let mut h = open(saved(), &rec);
    h.get_by_label("Builds follow the Plan order.");
    for name in ["Build step 1 source", "Build add step"] {
        assert_eq!(h.query_all(By::new().label(name)).count(), 0, "{name}");
    }
    switch_named(&h, "Mirror Plan").click();
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-order build mirror off"]);

    let rec = Recorder::new();
    let mut h = open(unmirrored(), &rec);
    assert_eq!(
        h.query_all(By::new().label("Builds follow the Plan order."))
            .count(),
        0
    );
    for step in Step::ALL {
        assert_eq!(
            h.query_all(By::new().label_contains("Build step"))
                .filter(|n| n.accesskit_node().value().as_deref() == Some(step.label()))
                .count(),
            1,
            "{}",
            step.label()
        );
    }
    let frame = card(&h, "SOURCES").frame;
    let row = h.get_by_label("Build step 1 source").rect();
    h.query_all(By::new().label("Move down").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()) && row.y_range().contains(n.rect().center().y))
        .expect("Move down on Build step 1")
        .click();
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-order build down 1"]);
}

#[test]
fn the_mirror_switch_keeps_its_rect_when_it_flips() {
    let at = |read: Value| {
        let h = open(read, &Recorder::new());
        switch_named(&h, "Mirror Plan").rect()
    };
    assert_eq!(at(saved()), at(unmirrored()));
}

#[test]
fn gate_fallback_toggle_and_info_circle_wire_set_order() {
    let rec = Recorder::new();
    let mut h = open(saved(), &rec);
    h.get_by_label("About Fall back on usage gate");
    let sw = switch_named(&h, "Fall back on usage gate");
    sw.click();
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-order gate-fallback on"]);
}

#[test]
fn synced_use_picker_and_auto_button_wire_set_order_pin() {
    use prw_ui::theme::{self, Palette, SPRING_NIGHT};

    let rec = Recorder::new();
    let mut h = open(saved(), &rec);
    assert_eq!(
        h.query_all(By::new().label("Auto").role(Role::Button))
            .count(),
        0,
        "Auto reset button hidden when unpinned"
    );
    assert!(
        h.query_by_label_contains("Plan and Build rows follow this.")
            .is_some(),
        "footnote shown when unpinned"
    );
    assert_eq!(
        h.get_by_label("Sources use").value().as_deref(),
        Some("Auto (priority order)")
    );
    assert_eq!(
        h.get_by_label("Build usage source").value().as_deref(),
        Some("Auto (priority order)")
    );

    choose(&mut h, "Build usage source", "Claude subscription");
    wait_for(&mut h, &rec, 1);
    assert_eq!(rec.calls(), ["set-order pin subscription"]);
    assert_eq!(
        h.get_by_label("Sources use").value().as_deref(),
        Some("Claude subscription"),
        "Sources picker stays synced with Build usage picker"
    );
    assert_eq!(
        h.get_by_label("Build usage source").value().as_deref(),
        Some("Claude subscription")
    );
    h.get_by_label("Strict override \u{b7} priority order saved below");
    h.get_by_label("Paused while pinned to Claude subscription.");
    assert!(
        h.query_by_label_contains("Plan and Build rows follow this.")
            .is_none(),
        "footnote hidden while pinned"
    );

    h.query_all(By::new().label("Auto").role(Role::Button))
        .next()
        .expect("Auto reset button shown while pinned")
        .click();
    wait_for(&mut h, &rec, 2);
    assert_eq!(
        rec.calls(),
        ["set-order pin subscription", "set-order pin auto"]
    );
    assert_eq!(
        h.get_by_label("Sources use").value().as_deref(),
        Some("Auto (priority order)")
    );

    let mut r = saved();
    set(&mut r, |s| s.orders.pinned = Some(Step::Subscription));
    let h = open(r, &Recorder::new());
    h.get_by_label("Pinned \u{b7} in use");
    h.get_by_label("Paused while pinned to Claude subscription.");
    assert!(h
        .query_by_label_contains("Plan and Build rows follow this.")
        .is_none());

    let palettes: [(&str, Palette); 2] =
        [("Dark", SPRING_NIGHT), ("Light", prw_ui::themes::SPRING)];
    for (name, p) in palettes {
        let ratio = theme::contrast(p.muted, p.bg);
        assert!(ratio >= 4.5, "{name} muted contrast {ratio:.2} < 4.5");
    }
}
