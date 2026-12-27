use crate::common;
use common::watching::{queue_world, CHAT_DRAFT_WORLD};
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Role, Shape};
use egui_kittest::kittest::Queryable;
use prw_ui::collision;
use prw_ui::theme;
use prw_window::cardouts::Outs;
use prw_window::detail::Detail;
use prw_window::draft::Draft;
use prw_window::draftfold::DraftFold;
use prw_window::draftpane::DraftPane;
use prw_window::draftstate::DraftState;
use prw_window::folds::Folds;
use prw_window::handsteps::{HandStep, HandSteps, HandView};
use prw_window::list::List;
use prw_window::liveline::LiveLine;
use prw_window::mainview::MainView;
use prw_window::myprs::{CardStep, MyPrs};
use prw_window::neededcard::NeededCard;
use prw_window::pending::{Control, Pending};
use prw_window::queue::QueueState;
use prw_window::queuepane::QueuePane;
use prw_window::stages::{BoxMark, StagesAnswer, Zoom};
use prw_window::stagesdiagram::Diagram;
use prw_window::stageslist::List as StagesList;
use prw_window::state::State;
use prw_window::ticketasks::{NeededAnswer, TicketAsks};
use prw_window::ticketcard::TicketCardView;
use prw_window::tickets::{DraftRef, TicketCard, TicketRow};
use std::collections::HashSet;
use std::sync::Arc;

#[test]
fn hand_view_spaces_checkboxes_by_row_gap_and_survives_narrow_width() {
    let hand = HandSteps {
        word: "Left for you".into(),
        done: false,
        tickable: true,
        steps: vec![
            HandStep {
                text: "First check".into(),
                ticked: false,
            },
            HandStep {
                text: "Second check".into(),
                ticked: false,
            },
        ],
    };
    let mut folds = Folds::default();
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(360.0, 220.0))
        .build_ui(move |ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            let _ = HandView::plain("api#1", &hand).ui(ui, &mut folds);
        });
    harness.run_steps(3);
    let first = harness
        .get_by_role_and_label(Role::CheckBox, "First check")
        .rect();
    let second = harness
        .get_by_role_and_label(Role::CheckBox, "Second check")
        .rect();
    let gap = second.top() - first.bottom();
    assert!(
        gap >= theme::ROW_GAP - 0.5,
        "checkboxes should be separated by ROW_GAP, got {gap}"
    );

    harness.set_size(egui::vec2(4.0, 220.0));
    harness.run_steps(2);
}

#[test]
fn needed_card_restores_row_gap_and_uses_dot_widget() {
    let mut needed = serde_json::from_str::<NeededAnswer>(include_str!("worlds/needed.json"))
        .expect("valid needed world fixture");
    let open_ask = needed.asks[0].clone();
    let what = open_ask.what.clone();
    let from = open_ask.from.clone();
    let mut closed_ask = needed.asks.remove(0);
    closed_ask.state = "created".into();
    closed_ask.line = "SHOP-99 created.".into();

    let mut asks = TicketAsks::default();
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(720.0, 420.0))
        .build_ui(move |ui| {
            ui.spacing_mut().item_spacing.y = theme::NO_GAP;
            let _ = NeededCard {
                ask: &open_ask,
                depth: 0,
            }
            .show(ui, &mut asks);
            let _ = NeededCard {
                ask: &closed_ask,
                depth: 0,
            }
            .show(ui, &mut asks);
        });
    harness.run_steps(4);
    let what_rect = harness.get_by_label(&what).rect();
    let from_rect = harness.get_by_label(&from).rect();
    assert!(
        from_rect.top() > what_rect.bottom(),
        "NeededCard rows must stack cleanly"
    );
    let has_unicode_dot = harness.output().shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            Shape::Text(text) if text.galley.text().contains('\u{25cf}')
        )
    });
    assert!(
        !has_unicode_dot,
        "NeededCard must paint controls::dot instead of unicode bullet glyph"
    );
    let expected_dot = theme::SPRING_NIGHT.mark(theme::SPRING_NIGHT.green);
    let has_green_circle = harness.output().shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            Shape::Circle(circle) if circle.fill == expected_dot
        )
    });
    assert!(has_green_circle, "closed NeededCard paints green dot");
}

#[test]
fn queue_pane_bar_paints_head_ground_and_places_worker_refusal_below() {
    let mut state = QueueState::default();
    state.set_answer(Some(queue_world()));
    let mut pending = Pending::default();
    let why = "Cannot raise workers right now: week budget held.";
    pending.fail(&[(Control::Queue("workers".into()), "prs".into())], why);

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(520.0, 420.0))
        .build_ui(move |ui| {
            let _ = QueuePane {
                state: &state,
                pending: &pending,
            }
            .ui(ui);
        });
    harness.run_steps(4);
    let title = harness.get_by_label("PR reviews").rect();
    let reason = harness.get_by_label(why).rect();
    assert!(
        reason.top() >= title.bottom(),
        "worker refusal {reason:?} should sit below bar title {title:?}"
    );
    let has_head_ground = harness.output().shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            Shape::Rect(rect)
                if rect.fill == theme::SPRING_NIGHT.head && rect.rect.contains_rect(title)
        )
    });
    assert!(has_head_ground, "QueuePane::bar must paint t.head ground");
}

#[test]
fn draft_pane_wide_has_section_break_gutter_and_footer_separator() {
    let draft = Arc::new(Draft::from_answer(
        serde_json::from_str(CHAT_DRAFT_WORLD).expect("valid draft fixture"),
    ));
    let mut state = DraftState::default();
    state.title.clone_from(&draft.summary);
    state.shown = Some(draft);

    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(960.0, 640.0))
        .build_ui_state(
            |ui, state: &mut DraftState| {
                let _ = DraftPane { state }.ui(ui);
            },
            state,
        );
    harness.run_steps(4);

    let left_line = harness.get_by_role_and_label(Role::Label, "Title").rect();
    let right_body = harness
        .query_all_by_label_contains("Void a paid order")
        .map(|node| node.rect())
        .find(|rect| rect.left() > left_line.right())
        .expect("draft body prose on right");
    let has_vertical_divider = harness
        .output()
        .shapes
        .iter()
        .any(|clipped| match &clipped.shape {
            Shape::LineSegment { points, stroke } => {
                stroke.color == theme::SPRING_NIGHT.hair
                    && (points[0].x - points[1].x).abs() < 1.0
                    && (points[0].y - points[1].y).abs() > 80.0
                    && points[0].x >= left_line.left()
                    && points[0].x <= right_body.left()
            }
            _ => false,
        });
    assert!(
        has_vertical_divider,
        "wide DraftPane must paint a vertical hair divider between fields and body"
    );
    assert!(
        right_body.left() - left_line.right() >= theme::SECTION_BREAK,
        "wide DraftPane must keep a gutter between fields and body"
    );
}

#[test]
fn draft_fold_header_changes_color_on_hover_and_sets_pointing_hand() {
    let draft = DraftRef {
        key: "API-12".into(),
        name: "plan.md".into(),
    };
    let mut folds = Folds::default();
    let mut asks = TicketAsks::default();
    let mut harness = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(320.0, 120.0))
        .build_ui(move |ui| {
            DraftFold { draft: &draft }.show(ui, &mut folds, &mut asks);
        });
    harness.run_steps(3);
    let header_ink = |h: &egui_kittest::Harness<'_, ()>| {
        h.output()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                Shape::Text(text) if text.galley.text() == "Draft \u{b7} plan.md" => {
                    Some(text.fallback_color)
                }
                _ => None,
            })
            .expect("DraftFold header text")
    };
    assert_eq!(header_ink(&harness), theme::SPRING_NIGHT.muted);
    harness.get_by_label("Draft \u{b7} plan.md").hover();
    harness.run_steps(3);
    assert_eq!(header_ink(&harness), theme::SPRING_NIGHT.text);
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        CursorIcon::PointingHand
    );
}

#[test]
fn stages_diagram_unreached_end_uses_lit_edge_and_stages_list_centers_time() {
    let mut answer: StagesAnswer =
        serde_json::from_str(include_str!("worlds/stages-pr.json")).expect("stages-pr fixture");
    if let Some(first_done) = answer.done.first_mut() {
        first_done.time = "11:20".into();
    }
    let first_label = answer.done[0].label.clone();
    let shown = HashSet::new();
    let mut zoom = Zoom::default();
    let mut picture = answer.picture.clone();
    let end_box = picture
        .boxes
        .iter_mut()
        .find(|one| one.end)
        .expect("fixture has an end box");
    end_box.mark = BoxMark::Off;

    let mut diagram_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(720.0, 420.0))
        .build_ui(move |ui| {
            let _ = Diagram {
                picture: &picture,
                zoom: &mut zoom,
            }
            .ui(ui);
        });
    diagram_h.run_steps(3);
    let end_rect = diagram_h
        .get_by_role_and_label(Role::Button, "Stage Merged")
        .rect();
    let bad_blue = theme::SPRING_NIGHT.blue.gamma_multiply(theme::MAP_OFF);
    let good_edge = theme::SPRING_NIGHT.muted.gamma_multiply(theme::MAP_OFF);
    let has_blue_end_ring = diagram_h.output().shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            Shape::Rect(rect)
                if rect.fill == Color32::TRANSPARENT
                    && rect.stroke.color == bad_blue
                    && end_rect.contains_rect(rect.rect.shrink(1.0))
        )
    });
    assert!(
        !has_blue_end_ring,
        "unreached end node inner ring must not paint faded t.blue"
    );
    let muted_rings = diagram_h
        .output()
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(
                &clipped.shape,
                Shape::Rect(rect)
                    if rect.fill == Color32::TRANSPARENT
                        && rect.stroke.color == good_edge
                        && end_rect.contains_rect(rect.rect.shrink(1.0))
            )
        })
        .count();
    assert!(
        muted_rings >= 2,
        "unreached end node should paint outer and inner rings with lit.edge, got {muted_rings}"
    );

    let mut list_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(380.0, 420.0))
        .build_ui(move |ui| {
            let _ = StagesList {
                answer: &answer,
                shown: &shown,
            }
            .ui(ui);
        });
    list_h.run_steps(3);
    let time_rect = list_h
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            Shape::Text(text) if text.galley.text() == "11:20" => Some(text.visual_bounding_rect()),
            _ => None,
        })
        .expect("timestamp painted");
    let row_rect = list_h
        .get_by_role_and_label(Role::Button, &first_label)
        .rect();
    let expected_center = row_rect.top() + theme::ROW / 2.0;
    assert!(
        (time_rect.center().y - expected_center).abs() <= 2.0,
        "stage time {time_rect:?} should center vertically on row {row_rect:?}"
    );
}

#[test]
fn ticket_card_wait_line_renders_web_link_and_live_line_sets_pointing_hand() {
    let row = TicketRow {
        key: "API-12".into(),
        title: "Wait for partner".into(),
        card: Some(TicketCard {
            say: "Waiting on partner PR".into(),
            href: "https://github.com/acme/api/pull/99".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pending = Pending::default();
    let mut asking = None;
    let mut folds = Folds::default();
    let mut asks = TicketAsks::default();
    let mut card_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(480.0, 220.0))
        .build_ui(move |ui| {
            let _ = TicketCardView {
                row: &row,
                version: prw_types::StateVersion::default(),
                depth: 0,
                actions: &[],
                pending: &pending,
            }
            .show(ui, &mut asking, &mut folds, &mut asks);
        });
    card_h.run_steps(3);
    let link = card_h.get_by_role_and_label(Role::Link, "Waiting on partner PR \u{2197}");
    link.click();
    card_h.step();
    let opened: Vec<String> = card_h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(open) => Some(open.url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(opened, ["https://github.com/acme/api/pull/99"]);

    let step = CardStep {
        name: "Review".into(),
        life: "active".into(),
        state: "now".into(),
        doing: "Running cargo nextest".into(),
        fact: "working 2 min".into(),
        session: "sess-1".into(),
        session_name: "review-api-1".into(),
        ..Default::default()
    };
    let mut state = State::new();
    let mut live_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(480.0, 140.0))
        .build_ui(move |ui| {
            let (_, mut outs) = Outs::of(&mut state);
            LiveLine::show(ui, std::slice::from_ref(&step), &mut outs);
            LiveLine::step_fact(ui, &step, &mut outs);
        });
    live_h.run_steps(3);
    live_h
        .get_by_role_and_label(Role::Link, "Running cargo nextest")
        .hover();
    live_h.run_steps(2);
    assert_eq!(
        live_h.output().platform_output.cursor_icon,
        CursorIcon::PointingHand
    );
    live_h
        .get_by_role_and_label(Role::Link, "working 2 min")
        .hover();
    live_h.run_steps(2);
    assert_eq!(
        live_h.output().platform_output.cursor_icon,
        CursorIcon::PointingHand
    );
}

#[test]
fn detail_fold_row_and_nested_list_row_keep_clean_layout() {
    let data: MyPrs = serde_json::from_str(include_str!("worlds/my-prs.json"))
        .expect("valid my-prs world fixture");
    let first_key = data.band.cards[0].key.clone();
    let mut state = State::new();
    state.my_prs = Some(data.clone());
    state.selected = Some(first_key);
    let mut detail_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(520.0, 620.0))
        .build_ui(move |ui| {
            let _ = Detail {
                state: &mut state,
                view: MainView::MyPrs,
            }
            .ui(ui);
        });
    detail_h.run_steps(4);
    collision::assert_no_collisions(
        &detail_h.ctx,
        &detail_h.output().shapes,
        Rect::from_min_size(Pos2::ZERO, egui::vec2(520.0, 620.0)),
    );

    let mut list_state = State::new();
    list_state.my_prs = Some(data);
    let mut list_h = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(580.0, 420.0))
        .build_ui(move |ui| {
            let _ = List {
                state: &mut list_state,
            }
            .ui(ui);
        });
    list_h.run_steps(4);
    collision::assert_no_collisions(
        &list_h.ctx,
        &list_h.output().shapes,
        Rect::from_min_size(Pos2::ZERO, egui::vec2(580.0, 420.0)),
    );
}
