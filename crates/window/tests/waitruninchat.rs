use crate::common;

use common::fixed::WORLD;
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::cardouts::Outs;
use prw_window::chatstate::ChatUse;
use prw_window::detail::Detail;
use prw_window::foldbody::FoldBody;
use prw_window::mainview::MainView;
use prw_window::myprs::{CardFold, FoldLine, FoldRow, MyPrs};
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
        opens: prw_window::myprs::FoldOpens::from_json(json!({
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
        })),
        ..FoldRow::default()
    }
}

fn harness_for(row: FoldRow) -> Harness<'static, State> {
    let mut state = State::new();
    let prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    state.selected = prs.band.cards.first().map(|card| card.key.clone());
    state.my_prs = Some(prs);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(720.0, 300.0))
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

#[test]
fn detail_wraps_long_your_go_tip_and_opens_your_go_row() {
    let tip = "Your go: Run the smoke check in staging, verify the webhook delivery logs, and confirm the rollback switch before merging this pull request.";
    let mut state = State::new();
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    let card = prs.band.cards.first_mut().expect("a card");
    card.tip = Some(tip.into());
    let mut row = wait_row(true, "Run the smoke check");
    row.kind = "go".into();
    row.call = true;
    row.part = "row go-Your go".into();
    card.fold = Some(CardFold {
        line: FoldLine {
            state: "not".into(),
            left: Some(1),
            ..FoldLine::default()
        },
        rows: vec![row],
        ..CardFold::default()
    });
    state.selected = Some(card.key.clone());
    state.my_prs = Some(prs);
    let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(320.0, 600.0))
        .build_ui_state(
            move |ui, state: &mut State| {
                Detail {
                    state,
                    view: MainView::MyPrs,
                }
                .ui(ui);
            },
            state,
        );
    harness.run_steps(2);
    assert!(harness
        .query_by_role_and_label(egui::Role::Button, "Run in Chat")
        .is_some());
    assert!(harness
        .query_by_role_and_label(egui::Role::Button, "Clear the wait")
        .is_some());
    let label = harness.get_by_label(tip);
    assert!(
        label.rect().height() > 30.0,
        "expected wrapped multi-line tip, got height {}",
        label.rect().height()
    );
}
