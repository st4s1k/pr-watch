use crate::common;
use common::watching::merged_world;
use eframe::egui::{self, CursorIcon, Role, Shape};
use egui_kittest::kittest::{NodeT, Queryable};
use prw_answers::mineparts::{
    BehindNow, BehindOpens, CardFold, FoldLine, FoldOpens, FoldRow, FoldStep, GroupChoice,
    Reviewers, TakenOff,
};
use prw_answers::myprs::{parts, Card, MyPrs, StoppedInfo};
use prw_answers::reviews::{CardGo, QueuedLine, ReviewCard, Reviews};
use prw_ui::theme;
use prw_window::detail::Detail;
use prw_window::folds::Folds;
use prw_window::mainview::MainView;
use prw_window::merged::{Can, MergedAnswer, Which};
use prw_window::mergedstate::MergedState;
use prw_window::mergedview::MergedView;
use prw_window::pending::{Control, Pending};
use prw_window::prw::{CardAction, TicketPress};
use prw_window::reviewdetail::ReviewDetail;
use prw_window::stages::StagesAnswer;
use prw_window::stageslist::List as StagesList;
use prw_window::state::State;
use prw_window::tickets::{StepState, StepView, StepsView};
use prw_window::ticketsteps::TicketSteps;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

#[test]
fn ticket_steps_shows_pending_intent_and_refusals_with_per_ticket_owner_salt() {
    let steps = StepsView {
        list: vec![
            StepView {
                by: "agent".into(),
                words: "Build the cap".into(),
                state: StepState::Open,
            },
            StepView {
                by: "you".into(),
                words: "Check on staging".into(),
                state: StepState::Open,
            },
        ],
        mixed: true,
        done: "on".into(),
        ..Default::default()
    };
    let mut pending = Pending::default();
    let (_tx_done, rx_done) = std::sync::mpsc::channel::<Result<String, String>>();
    pending.press(
        CardAction::Ticket {
            key: "API-10".into(),
            version: None,
            press: TicketPress::Steps {
                does: "done".into(),
                step: String::new(),
            },
        },
        |_| Box::new(rx_done),
    );
    let (_tx_tick, rx_tick) = std::sync::mpsc::channel::<Result<String, String>>();
    pending.press(
        CardAction::Ticket {
            key: "API-10".into(),
            version: None,
            press: TicketPress::Steps {
                does: "tick".into(),
                step: "Check on staging".into(),
            },
        },
        |_| Box::new(rx_tick),
    );
    let why = "Jira refused step handoff.";
    pending.fail(
        &[(
            Control::Ticket("step-give:Build the cap".into()),
            "API-10".into(),
        )],
        why,
    );

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(480.0, 260.0))
        .build_ui(move |ui| {
            let _ = TicketSteps {
                key: "API-10",
                steps: &steps,
                pending: &pending,
            }
            .ui(ui);
        });
    harness.run_steps(3);
    harness.get_by_label("Moving\u{2026}");
    harness.get_by_label("Sending\u{2026}");
    harness.get_by_label(why);
    assert!(harness
        .query_by_role_and_label(Role::Button, "Done")
        .is_none());
}

#[test]
fn review_detail_shows_refusal_alongside_queued_line_and_main_resume_button() {
    let answer: Reviews = serde_json::from_str(include_str!("worlds/reviews-cards.json"))
        .expect("reviews-cards fixture");
    let row = answer.band.bands[0].rows[0].clone();
    let card = ReviewCard {
        queued: Some(QueuedLine {
            words: "Queued behind 1 review".into(),
            spin: false,
            held: None,
        }),
        resume: Some(CardGo {
            words: "Resume".into(),
            tip: "Resume review".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pending = Pending::default();
    let mut folds = Folds::default();
    let why = "Review now refused: rate limit.";

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(520.0, 380.0))
        .build_ui(move |ui| {
            let _ = ReviewDetail {
                row: &row,
                card: Some(&card),
                all_checks: false,
                refused: Some(why),
                pending: &pending,
                folds: &mut folds,
            }
            .show(ui);
        });
    harness.run_steps(3);
    harness.get_by_label("Queued behind 1 review");
    harness.get_by_label(why);
    harness.get_by_role_and_label(Role::Button, "Resume");
}

#[test]
fn disabled_delete_branch_rebase_now_and_auto_push_keep_hover_tooltips() {
    let mut world: MergedAnswer = merged_world();
    let list = world.prs.take().expect("prs merged list");
    assert_eq!(list.rows[1].delete.as_ref().map(|d| d.can), Some(Can::Used));
    let expected_tip = list.rows[1].delete.as_ref().unwrap().tip.clone();
    let delete_label = list.rows[1].delete.as_ref().unwrap().label.clone();
    let row_title = list.rows[1].title.clone();
    let state = MergedState::default();
    let mut folds = Folds::default();
    let mut merged_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(640.0, 420.0))
        .build_ui(move |ui| {
            let _ = MergedView {
                which: Which::Prs,
                list: &list,
                state: &state,
                folds: &mut folds,
                indent: theme::HEAD_TEXT,
            }
            .ui(ui);
        });
    merged_h.run_steps(3);
    merged_h.get_by_label(&row_title).hover();
    merged_h.run_steps(3);
    merged_h
        .get_by_role_and_label(Role::Link, &delete_label)
        .hover();
    merged_h.run_steps(6);
    assert!(
        merged_h.query_all_by_label(&expected_tip).next().is_some(),
        "disabled Delete branch link must show its tooltip on hover"
    );

    let mut card = Card {
        key: "api#42".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(42),
        title: "Retry upload".into(),
        stopped: Some(StoppedInfo {
            left: "step 2".into(),
            stays: String::new(),
            gated: false,
        }),
        ..Default::default()
    };
    card.auto.auto_fix = false;
    card.fold = Some(CardFold {
        line: FoldLine {
            state: "not".into(),
            left: Some(1),
            ..Default::default()
        },
        rows: vec![FoldRow {
            id: "behind".into(),
            kind: "behind".into(),
            title: "3 commits behind main".into(),
            body: true,
            part: "behind".into(),
            opens: Some(FoldOpens::Behind(Box::new(BehindOpens {
                now: Some(BehindNow {
                    state: FoldStep::Button,
                    disabled: true,
                    title: "Wait for running check before rebasing".into(),
                }),
                ..Default::default()
            }))),
            ..Default::default()
        }],
        green: String::new(),
        heads: Vec::new(),
        soft: None,
    });
    let mut data = MyPrs::default();
    data.band.count = 1;
    data.band.cards.push(card);
    let mut pr_state = State::new();
    pr_state.my_prs = Some(data);
    pr_state.selected = Some("api#42".into());
    pr_state.folds.keep(&Folds::part("api#42", "behind"), true);
    pr_state
        .folds
        .keep(&Folds::part("api#42", parts::AUTO), true);
    let mut detail_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(560.0, 560.0))
        .build_ui(move |ui| {
            let _ = Detail {
                state: &mut pr_state,
                view: MainView::MyPrs,
            }
            .ui(ui);
        });
    detail_h.run_steps(4);
    detail_h.get_by_role_and_label(Role::Button, "Resume");
    detail_h
        .get_by_role_and_label(Role::Switch, "Auto-push")
        .hover();
    detail_h.run_steps(6);
    assert!(
        detail_h
            .query_all_by_label("Turn on Auto-fix first")
            .next()
            .is_some(),
        "disabled Auto-push switch must show tooltip when Auto-fix is off"
    );
    detail_h
        .get_by_role_and_label(Role::Button, "Rebase now")
        .hover();
    detail_h.run_steps(6);
    assert!(
        detail_h
            .query_all_by_label("Wait for running check before rebasing")
            .next()
            .is_some(),
        "disabled Rebase now must show tooltip on hover"
    );
}

#[test]
fn stages_list_sets_pointing_hand_on_clickable_rows_and_label_on_to_go() {
    let answer: StagesAnswer =
        serde_json::from_str(include_str!("worlds/stages-pr.json")).expect("stages-pr fixture");
    let clickable_label = answer.done[0].label.clone();
    let to_go_label = answer.to_go[0].label.clone();
    let shown = HashSet::new();
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(380.0, 420.0))
        .build_ui(move |ui| {
            let _ = StagesList {
                answer: &answer,
                shown: &shown,
            }
            .ui(ui);
        });
    harness.run_steps(3);
    harness
        .get_by_role_and_label(Role::Button, &clickable_label)
        .hover();
    harness.run_steps(2);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        CursorIcon::PointingHand
    );
    harness
        .get_by_role_and_label(Role::Label, &to_go_label)
        .hover();
    harness.run_steps(2);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        CursorIcon::Default
    );
}

#[test]
fn reviewers_popup_focuses_field_submits_with_add_button_and_caps_scroll_height() {
    let mut card = Card {
        key: "api#77".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(77),
        title: "Add reviewers".into(),
        ..Default::default()
    };
    card.reviewers = Some(Reviewers {
        people: Vec::new(),
        asked_line: String::new(),
        off: (0..20)
            .map(|i| TakenOff {
                login: format!("dev-{i}"),
                at: "10:00".into(),
            })
            .collect(),
        default: None,
        groups: vec![GroupChoice {
            name: "backend".into(),
            count: 3,
            new: vec!["alice".into()],
        }],
    });
    let mut data = MyPrs::default();
    data.band.count = 1;
    data.band.cards.push(card);
    let mut state = State::new();
    state.my_prs = Some(data);
    state.selected = Some("api#77".into());
    state
        .folds
        .keep(&Folds::part("api#77", parts::REVIEWERS), true);
    let sent = Rc::new(RefCell::new(Vec::new()));
    let sent_in = Rc::clone(&sent);

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(520.0, 520.0))
        .build_ui(move |ui| {
            if let Some(action) = (Detail {
                state: &mut state,
                view: MainView::MyPrs,
            })
            .ui(ui)
            {
                sent_in.borrow_mut().push(action);
            }
        });
    harness.run_steps(3);
    harness.get_by_label("+ Add").click();
    harness.run_steps(4);
    let add_btn = harness.get_by_role_and_label(Role::Button, "Add");
    assert!(
        add_btn.accesskit_node().is_disabled(),
        "Add button starts disabled while login field is empty"
    );
    let clip_h = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text().contains("asks again") => {
                Some(clipped.clip_rect.height())
            }
            _ => None,
        })
        .expect("first candidate painted inside scroll area");
    assert!(
        clip_h <= theme::DIALOG_LIST + 2.0,
        "candidate scroll viewport {clip_h} must be capped by DIALOG_LIST ({})",
        theme::DIALOG_LIST
    );
    let input = harness.get_by_role_and_label(Role::TextInput, "Type a login or a group");
    assert!(
        input.is_focused(),
        "+ Add popup must focus the login text field when opened"
    );
    input.type_text("octocat");
    harness.run_steps(2);
    harness.get_by_role_and_label(Role::Button, "Add").click();
    harness.run_steps(3);
    assert!(
        !sent.borrow().is_empty(),
        "clicking Add button must submit typed reviewer login"
    );
}
