use crate::common;
use crate::common::fixed::WORLD;
use crate::common::painted::{find, painted, starting};
use crate::common::watching::cards_world;
use eframe::egui::vec2;
use egui_kittest::Harness;
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_window::detail::Detail;
use prw_window::folds::Folds;
use prw_window::mainview::MainView;
use prw_window::myprs::MyPrs;
use prw_window::pending::Pending;
use prw_window::reviewdetail::ReviewDetail;
use prw_window::reviews::{CardTone, ReviewRow, Said};
use prw_window::state::State;
use serde_json::json;

const WIDTHS: [f32; 3] = [280.0, 400.0, 1100.0];

fn pr_detail(width: f32, state: State) -> Harness<'static, State> {
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, common::setup)
        .with_size(vec2(width, 900.0))
        .build_ui_state(
            |ui, state: &mut State| {
                Detail {
                    state,
                    view: MainView::MyPrs,
                }
                .ui(ui);
            },
            state,
        );
    harness.run_steps(4);
    harness
}

fn wait_state() -> State {
    let mut state = State::new();
    let mut prs: MyPrs = serde_json::from_str(WORLD).expect("valid world");
    let card = &mut prs.band.cards[0];
    let key = card.key.clone();
    card.ticket_claim = Some(
        serde_json::from_value(json!({
            "key": "API-10",
            "line": "Claimed by Alex · idle since 01:12",
            "mine": false
        }))
        .unwrap(),
    );
    card.fold = Some(
        serde_json::from_value(json!({
            "line": { "state": "not_ready", "left": 1, "say": "", "checks": false, "asked": [] },
            "green": "Comments, criteria: clear",
            "heads": ["Check the migration before merge"],
            "rows": [{
                "id": "wait-1",
                "part": "wait",
                "title": "Waiting on condition",
                "body": true,
                "call": true,
                "mark": "wait",
                "owner": { "kind": "you", "name": "You", "said": "" },
                "opens": {
                    "kind": "wait",
                    "mark": {
                        "ticket": "API-10",
                        "yours": true,
                        "who": "You",
                        "what": "Wait for release window",
                        "by": "set by you, 11:40",
                        "conditions": [{
                            "text": "Smoke test green",
                            "status": "met",
                            "names": [],
                            "check": null,
                            "pr": null
                        }]
                    }
                }
            }]
        }))
        .unwrap(),
    );
    state.selected = Some(key);
    state.my_prs = Some(prs);
    state
}

#[test]
fn opened_wait_starts_after_caret_and_ends_at_owner_edge() {
    for width in WIDTHS {
        let state = wait_state();
        let title_words = state.my_prs.as_ref().unwrap().band.cards[0].title.clone();
        let harness = pr_detail(width, state);
        let row_left = find(&harness, &title_words).ink_left;
        let first = find(&harness, "Wait for release window");
        let want_left = row_left + theme::HEAD_TEXT;
        assert!(
            (first.ink_left - want_left).abs() <= 1.0,
            "width {width}: body starts at {}, want {want_left}",
            first.ink_left
        );
        let owner = find(&harness, "You");
        let met = find(&harness, "Met");
        assert!(
            (met.rect.right() - owner.rect.right()).abs() <= 0.5,
            "width {width}: Met right {} vs owner right {}",
            met.rect.right(),
            owner.rect.right()
        );
    }
}

#[test]
fn clear_and_headsup_align_under_not_ready_and_stay_at_edge_when_ready() {
    for width in WIDTHS {
        let state = wait_state();
        let title_words = state.my_prs.as_ref().unwrap().band.cards[0].title.clone();
        let harness = pr_detail(width, state);
        let row_left = find(&harness, &title_words).ink_left;
        let want_left = row_left + theme::HEAD_TEXT;
        let clear = find(&harness, "Comments, criteria: clear");
        let heads = find(&harness, "Heads-up: Check the migration before merge");
        assert!(
            (clear.ink_left - want_left).abs() <= 1.0,
            "width {width}: clear starts at {}, want {want_left}",
            clear.ink_left
        );
        assert!(
            (heads.ink_left - want_left).abs() <= 1.0,
            "width {width}: heads-up starts at {}, want {want_left}",
            heads.ink_left
        );

        let mut ready = wait_state();
        ready.my_prs.as_mut().unwrap().band.cards[0]
            .fold
            .as_mut()
            .unwrap()
            .line
            .state = "ready".into();
        let harness = pr_detail(width, ready);
        let ready_heads = find(&harness, "Heads-up: Check the migration before merge");
        assert!(
            (ready_heads.ink_left - row_left).abs() <= 1.0,
            "width {width}: ready heads-up starts at {}, want {row_left}",
            ready_heads.ink_left
        );
    }
}

#[test]
fn narrow_detail_keeps_mark_by_and_claim_facts_whole_and_uncut() {
    let harness = pr_detail(280.0, wait_state());
    let by = starting(&harness, "set");
    assert_eq!(by.lines, 1, "mark.by broke across lines: {:?}", by.words);
    assert!(!by.cut, "mark.by was cut: {:?}", by.words);
    let claim = starting(&harness, "Claimed");
    assert!(!claim.cut, "claim line was cut: {:?}", claim.words);
    assert!(
        !claim.last_line.ends_with('\u{2026}'),
        "claim line ended with ellipsis: {:?}",
        claim.last_line
    );
}

#[test]
fn review_summary_never_starts_a_line_with_dot() {
    let reviews = cards_world();
    let mut row: ReviewRow = reviews.band.bands[0].rows[0].clone();
    if let Some(card) = row.card.as_mut() {
        card.line = vec![
            Said {
                words: "comments only".into(),
                tone: CardTone::Blue,
                tip: String::new(),
            },
            Said {
                words: "yesterday 11:17".into(),
                tone: CardTone::Blue,
                tip: String::new(),
            },
            Said {
                words: "2 rounds".into(),
                tone: CardTone::Blue,
                tip: String::new(),
            },
        ];
    }
    for width in WIDTHS {
        let mut folds = Folds::default();
        let pending = Pending::default();
        let row_copy = row.clone();
        let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, common::setup)
            .with_size(vec2(width, 600.0))
            .build_ui(move |ui| {
                ReviewDetail {
                    row: &row_copy,
                    card: row_copy.card.as_ref(),
                    all_checks: false,
                    refused: None,
                    pending: &pending,
                    folds: &mut folds,
                }
                .show(ui);
            });
        harness.run_steps(3);
        for item in painted(&harness) {
            if item.words.contains("yesterday") {
                assert!(
                    !item.last_line.trim_start().starts_with('\u{00B7}'),
                    "width {width}: line started with dot: {:?}",
                    item.last_line
                );
            }
        }
    }
}

#[test]
fn chat_and_stages_share_letter_size_top_and_height() {
    let mut state = wait_state();
    state.my_prs.as_mut().unwrap().band.cards[0].ticket_claim = None;
    let harness = pr_detail(1100.0, state);
    let chat = find(&harness, "Chat");
    let stages = find(&harness, "Stages");
    assert_eq!(chat.font.size, stages.font.size, "PR Detail font size");
    assert!(
        (chat.rect.top() - stages.rect.top()).abs() <= 1.0,
        "PR Detail top: chat {} vs stages {}",
        chat.rect.top(),
        stages.rect.top()
    );
    assert!(
        (chat.rect.height() - stages.rect.height()).abs() <= 1.0,
        "PR Detail height: chat {} vs stages {}",
        chat.rect.height(),
        stages.rect.height()
    );

    let reviews = cards_world();
    let row = reviews
        .band
        .bands
        .iter()
        .flat_map(|band| &band.rows)
        .find(|row| row.card.is_some())
        .expect("a review row with a card")
        .clone();
    let mut folds = Folds::default();
    let pending = Pending::default();
    let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, common::setup)
        .with_size(vec2(1100.0, 600.0))
        .build_ui(move |ui| {
            ReviewDetail {
                row: &row,
                card: row.card.as_ref(),
                all_checks: false,
                refused: None,
                pending: &pending,
                folds: &mut folds,
            }
            .show(ui);
        });
    harness.run_steps(3);
    let review_stages = find(&harness, "Stages");
    assert_eq!(
        chat.font.size, review_stages.font.size,
        "Review Detail Stages font size"
    );
    assert!(
        (chat.rect.height() - review_stages.rect.height()).abs() <= 1.0,
        "Review Detail Stages height: chat {} vs stages {}",
        chat.rect.height(),
        review_stages.rect.height()
    );
}
