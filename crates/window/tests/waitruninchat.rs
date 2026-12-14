use crate::common;

use common::fixed::WORLD;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::cardouts::Outs;
use prw_window::chatstate::ChatUse;
use prw_window::foldbody::FoldBody;
use prw_window::myprs::{FoldRow, MyPrs};
use prw_window::rowactions::Show;
use prw_window::state::State;
use serde_json::json;

fn wait_row(yours: bool, what: &str) -> FoldRow {
    FoldRow {
        id: "wait-1".into(),
        kind: "wait".into(),
        title: if yours {
            "Your go".into()
        } else {
            "Waits for Lena".into()
        },
        body: true,
        opens: json!({
            "kind": "wait",
            "key": "api#221",
            "after": null,
            "mark": {
                "yours": yours,
                "ticket": "API-12",
                "who": if yours { "you" } else { "Lena" },
                "what": what,
                "link": null,
                "by": "set by you, 11:40",
            },
        }),
        ..FoldRow::default()
    }
}

fn harness_for(row: FoldRow) -> Harness<'static, State> {
    let mut state = State::new();
    let prs = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
    state.selected = prs.band.cards.first().map(|card| card.key.clone());
    state.my_prs = Some(prs);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(720.0, 300.0))
        .with_context_setup(common::setup)
        .build_ui_state(
            move |ui, state: &mut State| {
                let (card, mut outs) = Outs::of(state);
                FoldBody::show(ui, card.expect("a selected card"), &row, &mut outs);
            },
            state,
        );
    harness.run_steps(2);
    harness
}

#[test]
fn your_go_wait_shows_run_in_chat_and_opens_pr_chat_with_instruction() {
    let mut harness = harness_for(wait_row(true, "Run the smoke check"));
    harness
        .get_by_role_and_label(egui::Role::Button, "Run in Chat")
        .click();
    harness.step();
    let card = harness
        .state()
        .my_prs
        .as_ref()
        .and_then(|prs| prs.band.cards.first())
        .expect("a card");
    let expected = ChatUse::pr(&card.key, card.ticket.as_deref());
    assert_eq!(
        harness.state().show,
        Some(Show::Ask(expected, "Run the smoke check".into()))
    );
}

#[test]
fn non_yours_or_empty_wait_hides_run_in_chat() {
    let harness = harness_for(wait_row(false, "Waiting on Lena"));
    assert!(harness
        .query_by_role_and_label(egui::Role::Button, "Run in Chat")
        .is_none());

    let harness = harness_for(wait_row(true, "   "));
    assert!(harness
        .query_by_role_and_label(egui::Role::Button, "Run in Chat")
        .is_none());
}
