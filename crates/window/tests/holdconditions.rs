use crate::common;

use common::fixed::WORLD;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::cardouts::Outs;
use prw_window::holdconditions::HoldConditions;
use prw_window::myprs::{HoldCondition, MyPrs};
use prw_window::rowactions::Show;
use prw_window::state::State;
use serde_json::json;

const APP: &str = "https://github.example/acme/app/pull/197";

fn named(key: &str, mine: bool, url: &str) -> HoldCondition {
    serde_json::from_value(
        json!({"text": format!("{key} merged"), "status": "not met", "names": [], "check": null,
        "pr": {"key": key, "state": "open", "mine": mine, "url": url}}),
    )
    .unwrap()
}

fn hold() -> Harness<'static, State> {
    let mut state = State::new();
    let prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    state.selected = prs.band.cards.first().map(|card| card.key.clone());
    state.my_prs = Some(prs);
    let list = [
        named("api#214", true, "https://github.example/acme/api/pull/214"),
        named("app#197", false, APP),
    ];
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(720.0, 300.0))
        .build_ui_state(
            move |ui, state: &mut State| {
                let (card, mut outs) = Outs::of(state);
                HoldConditions::show(ui, card.expect("a selected card"), &list, &mut outs);
            },
            state,
        );
    harness.run_steps(2);
    harness
}

#[test]
fn a_named_pr_of_yours_opens_its_card_and_another_opens_on_github() {
    let mut harness = hold();
    harness.get_by_label("api #214").click();
    harness.step();
    assert_eq!(harness.state().show, Some(Show::Mine("api#214".into())));
    harness.get_by_label("app #197 \u{2197}").click();
    harness.step();
    let opened: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(opened, [APP]);
}
