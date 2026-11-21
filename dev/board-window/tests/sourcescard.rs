// The Plan and Build orders on the Sources card (src/orders.rs): the add, source, model, move and remove presses run
// `set-order`, and a stored model agy does not list shows red as stored. By node labels and recorded commands; BOARD_PICTURES
// names a folder for the picture.
mod common;
use common::{card, choose, fold, picture, running, saved, set, settle, texts_and_dots, wait_for, H, WIDE};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use prw_dev::reader::agy;
use prw_dev::reader::sources::Step;
use prw_dev::Recorder;
use serde_json::Value;

/// The board with the Settings parts open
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
fn add_remove_move_and_model_presses_run_set_order() {
    let rec = Recorder::new();
    let mut h = open(saved(), &rec);
    choose(&mut h, "Plan add step", "Antigravity");
    wait_for(&mut h, &rec, 1);
    choose(&mut h, "Build step 2 source", "Subscription");
    wait_for(&mut h, &rec, 2);
    choose(&mut h, "Build step 3 model", "Gemini 3.8 Flash");
    wait_for(&mut h, &rec, 3);
    let frame = card(&h, "SOURCES").frame;
    let press = |h: &mut H, step: &str, name: &str| {
        let row = h.get_by_label(&format!("{step} source")).rect();
        h.query_all(By::new().label(name).role(Role::Button))
            .find(|n| frame.contains(n.rect().center()) && row.y_range().contains(n.rect().center().y))
            .unwrap_or_else(|| panic!("no {name} on {step}"))
            .click();
    };
    press(&mut h, "Plan step 1", "Move down");
    wait_for(&mut h, &rec, 4);
    press(&mut h, "Plan step 2", "Move up");
    wait_for(&mut h, &rec, 5);
    press(&mut h, "Plan step 2", "Remove step");
    wait_for(&mut h, &rec, 6);
    assert_eq!(
        rec.calls(),
        [
            "set-order plan add antigravity",
            "set-order build source 2 subscription",
            "set-order build model 3 gemini-3.8-flash",
            "set-order plan down 1",
            "set-order plan up 2",
            "set-order plan remove 2",
        ]
    );
}

#[test]
fn a_stored_model_agy_does_not_list_is_shown_as_stored() {
    let list = r#"{"at":1,"err":"","models":[{"value":"gemini-3.8-flash","name":"Gemini 3.8 Flash","efforts":["low","medium","high"]}]}"#;
    let long = "gemini-9-nova-extra-long-unlisted-model-id";
    let mut r = saved();
    set(&mut r, |s| {
        s.agy = agy::cached(Some(list));
        s.orders.build[1] = Step::Agy(long.into());
        s.orders.plan.push(Step::Api); // after Subscription: never tried
    });
    let mut h = open(r, &Recorder::new());
    let model_node = h.get_by_label("Build step 2 model");
    assert_eq!(model_node.value().as_deref(), Some(long));
    let model_rect = model_node.rect();
    assert_eq!(h.get_by_label("Build step 1 source").value().as_deref(), Some("API credit"));
    assert_eq!(h.get_by_label("Plan step 2 model").value().as_deref(), Some("Row's Claude"));
    let frame = card(&h, "SOURCES").frame;
    let row = h.get_by_label("Build step 2 source").rect();
    let move_up = h
        .query_all(By::new().label("Move up").role(Role::Button))
        .find(|n| frame.contains(n.rect().center()) && row.y_range().contains(n.rect().center().y))
        .expect("no Move up on Build step 2")
        .rect();
    assert!(
        model_rect.max.x <= move_up.min.x,
        "wide unlisted model overflows into Move up: model {model_rect:?}, move_up {move_up:?}"
    );
    let (texts, _) = texts_and_dots(&h);
    let unlisted = texts.iter().find(|x| x.words == long && frame.contains(x.rect.center())).expect("no unlisted model on the card");
    assert_eq!(unlisted.colour, prw_dev::theme::RED);
    assert!(unlisted.rect.max.x <= move_up.min.x, "unlisted text overflows Move up: {:?} vs {:?}", unlisted.rect, move_up);
    let after_sub = h.get_by_label("Plan step 4 source").rect();
    let never_tried = texts
        .iter()
        .find(|x| x.words == "Never tried" && frame.contains(x.rect.center()) && after_sub.y_range().contains(x.rect.center().y));
    assert!(never_tried.is_some(), "step after Subscription should say Never tried");
    picture(&mut h, "sources", Some(frame));
}
