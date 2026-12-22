use crate::common;

use crate::common::Told;
use common::fixed::WORLD;
use common::watching::{
    activity_world, cards_world, errors_world, events_world, fix_clock, merged_world, window,
    Watching, CHAT_DRAFT_WORLD, CHAT_WORLD,
};
use eframe::egui::{self, Pos2, Rect};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::collision;
use prw_window::activity::ActivityState;
use prw_window::activitypane::ActivityPane;
use prw_window::addrepo::{AddRepo, SeenRepo};
use prw_window::chatinput::AddText;
use prw_window::chatpane::ChatPane;
use prw_window::chatstate::ChatUse;
use prw_window::detail::Detail;
use prw_window::draft::Draft;
use prw_window::draftpane::DraftPane;
use prw_window::draftstate::DraftState;
use prw_window::errors::{ErrorsAnswer, ErrorsState};
use prw_window::errorspane::ErrorsPane;
use prw_window::folds::Folds;
use prw_window::health::Health;
use prw_window::list::List;
use prw_window::logs::{LogName, LogsState};
use prw_window::logspane::LogsPane;
use prw_window::mainview::MainView;
use prw_window::mergedstate::MergedState;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::pending::Pending;
use prw_window::reviews::ReviewsState;
use prw_window::reviewspane::ReviewsPane;
use prw_window::sidebar::Sidebar;
use prw_window::state::State;
use prw_window::ticketlist::{MyTickets, TicketsState};
use serde_json::{json, Value};

const WIDTHS: [f32; 4] = [320.0, 480.0, 800.0, 1200.0];
const ERRORS_WORLD: &str = include_str!("worlds/errors.json");
const CHAT_ROUND_PARTIAL: &str = include_str!("worlds/chat-round-partial.json");

fn frame_rect(width: f32, height: f32) -> Rect {
    Rect::from_min_size(Pos2::ZERO, egui::vec2(width, height))
}

fn check_harness<S: 'static>(harness: &Harness<'static, S>, width: f32, height: f32) {
    collision::assert_no_collisions(
        &harness.ctx,
        &harness.output().shapes,
        frame_rect(width, height),
    );
}

fn my_prs_state() -> State {
    let mut state = State::new();
    let mut data = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    if let Some(card) = data.band.cards.first_mut() {
        let wait: prw_window::myprs::FoldRow = serde_json::from_value(json!({
            "id": "wait-hold",
            "kind": "wait",
            "mark": "wait",
            "title": "Waiting on hold conditions",
            "body": true,
            "call": true,
            "part": "row wait-hold",
            "opens": {
                "kind": "wait",
                "mark": {
                    "yours": true,
                    "what": "Hold before merging",
                    "conditions": [
                        {
                            "text": "Wait for api#214 merge before releasing",
                            "status": "you check",
                            "names": [],
                            "check": {"kind": "command", "text": "gh pr view 214"},
                            "pr": {"key": "api#214", "state": "open", "mine": true, "url": "https://github.example/acme/api/pull/214"}
                        },
                        {
                            "text": "CI checks green across services",
                            "status": "met",
                            "names": [],
                            "check": null
                        }
                    ]
                }
            }
        }))
        .expect("hold row");
        card.fold
            .get_or_insert_with(Default::default)
            .rows
            .push(wait);
    }
    state.selected = data.band.cards.first().map(|c| c.key.clone());
    state.my_prs = Some(data);
    state.merged.set_answer(Some(merged_world()));
    state
}

#[test]
fn my_prs_pane_has_no_collisions_across_width_matrix() {
    fix_clock();
    for width in WIDTHS {
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                my_prs_state(),
            );
        harness.run();
        check_harness(&harness, width, 800.0);
    }
}

#[test]
fn detail_pane_with_hold_conditions_has_no_collisions_across_width_matrix() {
    fix_clock();
    for width in WIDTHS {
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 900.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Detail {
                        state,
                        view: MainView::MyPrs,
                    }
                    .ui(ui);
                },
                my_prs_state(),
            );
        harness.run();
        harness.get_by_label("Mark met");
        harness.get_by_label("api#214");
        check_harness(&harness, width, 900.0);
    }
}

#[test]
fn reviews_pane_has_no_collisions_across_width_matrix() {
    fix_clock();
    for width in WIDTHS {
        let mut reviews = ReviewsState::default();
        reviews.set_answer(Some(cards_world()));
        let folds = Folds::default();
        let merged = MergedState::default();
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, (reviews, folds, merged): &mut (ReviewsState, Folds, MergedState)| {
                    ReviewsPane {
                        state: reviews,
                        folds,
                        merged,
                    }
                    .ui(ui);
                },
                (reviews, folds, merged),
            );
        harness.run();
        check_harness(&harness, width, 800.0);
    }
}

pub(crate) struct TicketsHarness {
    tickets: TicketsState,
    pub(crate) folds: Folds,
    asking: Option<prw_window::ask::Ask>,
    starting: Option<prw_window::startask::StartAsk>,
    claim_wanted: Option<prw_window::claimask::ClaimTarget>,
    pressed: Option<prw_window::prw::CardAction>,
    watch: Option<prw_window::sessions::Watch>,
    show: Option<prw_window::rowactions::Show>,
    pending: Pending,
}

impl TicketsHarness {
    pub(crate) fn of(world: prw_window::tickets::Tickets) -> Self {
        let mut tickets = TicketsState::new();
        tickets.answer = Some(world);
        Self {
            tickets,
            folds: Folds::default(),
            asking: None,
            starting: None,
            claim_wanted: None,
            pressed: None,
            watch: None,
            show: None,
            pending: Pending::default(),
        }
    }

    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        MyTickets {
            state: &mut self.tickets,
            folds: &mut self.folds,
            asking: &mut self.asking,
            starting: &mut self.starting,
            claim_wanted: &mut self.claim_wanted,
            pressed: &mut self.pressed,
            watch: &mut self.watch,
            show: &mut self.show,
            pending: &self.pending,
        }
        .ui(ui);
    }
}

#[test]
fn my_tickets_pane_has_no_collisions_across_width_matrix() {
    fix_clock();
    for width in WIDTHS {
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, state: &mut TicketsHarness| {
                    state.show(ui);
                },
                TicketsHarness::of(common::world()),
            );
        harness.run();
        check_harness(&harness, width, 800.0);
    }
}

#[test]
fn ticket_row_switches_to_two_lines_below_medium_breakpoint() {
    fix_clock();
    for width in WIDTHS {
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, state: &mut TicketsHarness| {
                    state.show(ui);
                },
                TicketsHarness::of(common::world()),
            );
        harness.run();
        let detail = harness
            .query_all_by_label("Open Detail for API-31")
            .next()
            .expect("detail button")
            .rect();
        let key = harness
            .query_all_by_label("API-31 ↗")
            .next()
            .expect("ticket key link")
            .rect();
        if width < prw_ui::theme::MEDIUM {
            assert!(
                detail.top() > key.bottom() - 2.0,
                "at {width}: detail {detail:?} should be on line 2 below key {key:?}"
            );
        } else {
            assert!(
                (detail.center().y - key.center().y).abs() <= 4.0,
                "at {width}: detail {detail:?} should share line 1 with key {key:?}"
            );
        }
    }
}

#[test]
fn chat_pane_with_tabs_round_and_add_text_has_no_collisions_across_width_matrix() {
    fix_clock();
    let round_body: Value = serde_json::from_str(CHAT_ROUND_PARTIAL).unwrap();
    let thread_body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    for width in WIDTHS {
        let (prw, _) = Watching::new();
        let prw = prw.tool_read_answers(
            "/api/chat",
            vec![
                Told {
                    ok: true,
                    body: thread_body.clone(),
                },
                Told {
                    ok: true,
                    body: round_body.clone(),
                },
            ],
        );
        let mut harness = window("chat-matrix.json", prw);
        harness.state_mut().close_pane(Pane::List);
        harness.state_mut().close_pane(Pane::Detail);
        harness.state_mut().open_chat(ChatUse::clean());
        harness.state_mut().open_chat(ChatUse::clean());
        harness.run_steps(8);
        if let Some(tab) = harness.state_mut().state.chats.current_mut() {
            tab.input.adding = Some(AddText {
                name: "Long note name".into(),
                text: "Some attached text".into(),
            });
        }
        let mut tabs = std::mem::take(&mut harness.state_mut().state.chats);
        let mut ui_harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
                .with_size(egui::vec2(width, 800.0))
                .build_ui_state(
                    move |ui, tabs: &mut prw_window::chattabs::ChatTabs| {
                        ChatPane {
                            tabs,
                            draft_on: false,
                        }
                        .ui(ui);
                    },
                    std::mem::take(&mut tabs),
                );
        ui_harness.run();
        check_harness(&ui_harness, width, 800.0);
    }
}

#[test]
fn draft_pane_has_no_collisions_across_width_matrix() {
    fix_clock();
    let draft_json: Value = serde_json::from_str(CHAT_DRAFT_WORLD).unwrap();
    let draft = std::sync::Arc::new(Draft::from_answer(
        serde_json::from_value(draft_json).expect("valid draft fixture"),
    ));
    let long = "Close the payment check ".repeat(5);
    for (width, title) in WIDTHS
        .into_iter()
        .flat_map(|width| [(width, &draft.summary), (width, &long)])
    {
        let mut state = DraftState::default();
        state.title.clone_from(title);
        state.shown = Some(std::sync::Arc::clone(&draft));
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, state: &mut DraftState| {
                    DraftPane { state }.ui(ui);
                },
                state,
            );
        harness.run();
        check_harness(&harness, width, 800.0);
    }
}

#[test]
fn errors_pane_has_no_collisions_across_width_matrix() {
    fix_clock();
    let answer = serde_json::from_str::<ErrorsAnswer>(ERRORS_WORLD).expect("valid errors fixture");
    for width in WIDTHS {
        let mut state = ErrorsState::default();
        state.set_answer(Some(answer.clone()));
        state.health.answer = Some(Health {
            at: "2026-11-23T14:41:00Z".into(),
            when: "14:41".into(),
            checks: vec![],
            changed: None,
        });
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, state: &mut ErrorsState| {
                    ErrorsPane { state }.ui(ui);
                },
                state,
            );
        harness.run();
        check_harness(&harness, width, 800.0);
    }
}

#[test]
fn logs_pane_has_no_collisions_across_width_matrix() {
    fix_clock();
    for picked in [LogName::Events, LogName::Errors] {
        for width in WIDTHS {
            let (prw, _) = Watching::new();
            let prw = prw
                .log_answers(LogName::Events, vec![Ok(events_world())])
                .log_answers(LogName::Errors, vec![Ok(errors_world())]);
            let mut state = LogsState::default();
            state.pick(&prw, picked);
            state.poll(&prw, 0.1, true);
            let mut harness =
                prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
                    .with_size(egui::vec2(width, 800.0))
                    .build_ui_state(
                        |ui, state: &mut LogsState| {
                            LogsPane { state }.ui(ui);
                        },
                        state,
                    );
            harness.run();
            check_harness(&harness, width, 800.0);
        }
    }
}

#[test]
fn activity_pane_has_no_collisions_across_width_matrix() {
    fix_clock();
    for width in WIDTHS {
        let (prw, _) = Watching::new();
        let prw = prw.activity_answers(vec![Ok(activity_world())]);
        let mut state = ActivityState::default();
        state.poll(&prw);
        state.poll(&prw);
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, state: &mut ActivityState| {
                    ActivityPane { state }.ui(ui);
                },
                state,
            );
        harness.run();
        check_harness(&harness, width, 800.0);
    }
}

#[test]
fn repos_sidebar_has_no_collisions_across_width_matrix() {
    fix_clock();
    for width in WIDTHS {
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 800.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Sidebar { state }.ui(ui);
                },
                my_prs_state(),
            );
        harness.run();
        check_harness(&harness, width, 800.0);
    }
}

#[test]
fn add_repo_modal_has_no_collisions_across_width_matrix() {
    fix_clock();
    let seen = vec![
        SeenRepo {
            repo: "acme/very-long-service-repository-name-with-many-words".into(),
            private: true,
            watched: false,
            folder: String::new(),
        },
        SeenRepo {
            repo: "acme/orders-api".into(),
            private: false,
            watched: true,
            folder: "/Users/me/Workspace/orders-api".into(),
        },
    ];
    for width in WIDTHS {
        let (prw, _) = Watching::new();
        let prw = prw.seeing(seen.clone());
        let slot = Some(AddRepo::new());
        let mut harness = prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, common::setup)
            .with_size(egui::vec2(width, 600.0))
            .build_ui_state(
                move |ui, slot: &mut Option<AddRepo>| {
                    let _ = AddRepo::show(ui.ctx(), slot, &prw);
                },
                slot,
            );
        harness.run_steps(3);
        check_harness(&harness, width, 600.0);
    }
}
