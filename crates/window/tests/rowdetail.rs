use crate::common;

use common::fixed::{Fixed, REVIEWS_CARDS_WORLD, STAGES_TICKETS_WORLD, TICKETS_WORLD, WORLD};
use common::painted::{find, painted, shapes};
use eframe::egui::{self, Color32, Pos2, Rect, Role, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::collision;
use prw_ui::theme;
use prw_window::app::App;
use prw_window::detail::Detail;
use prw_window::folds::Folds;
use prw_window::list::List;
use prw_window::mainview::MainView;
use prw_window::myprs::MyPrs;
use prw_window::pane::Pane;
use prw_window::state::State;
use prw_window::tool::Tool;
use std::path::PathBuf;

fn pane_window(name: &str, pane: Pane) -> Harness<'static, App> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rowdetail");
    std::fs::create_dir_all(&dir).unwrap();
    let layout = dir.join(name);
    let _ = std::fs::remove_file(&layout);
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world");
    prs.jira_signed_in = true;
    let prw = Fixed::new(prs, STAGES_TICKETS_WORLD, REVIEWS_CARDS_WORLD);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1400.0, 900.0))
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(4);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(pane);
    harness.run_steps(6);
    harness
}

fn double_click(harness: &mut Harness<'static, App>, label: &str) {
    let rect = harness
        .get_by_role_and_label(egui::Role::Button, label)
        .rect();
    let at = egui::pos2(rect.center().x, rect.center().y);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(at));
    for _ in 0..2 {
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run_steps(4);
}

#[test]
fn my_prs_single_click_keeps_detail_closed_while_double_click_and_button_open_it() {
    let mut harness = pane_window("myprs.json", Pane::List);
    assert!(!harness.state().on_screen(Pane::Detail));

    let detail_btn = harness.get_by_label("Open Detail for api#221").rect();
    let chat_btn = harness.get_by_label("Chat about api#221").rect();
    assert!(
        detail_btn.right() < chat_btn.left(),
        "Detail button stands to the left of Chat: detail={detail_btn:?}, chat={chat_btn:?}"
    );
    assert!(
        ((chat_btn.left() - detail_btn.right()) - theme::ICON_BAR_GAP).abs() <= 1.0,
        "4 px gap between Detail and Chat: {}",
        chat_btn.left() - detail_btn.right()
    );

    harness
        .get_by_role_and_label(egui::Role::Button, "Retry upload on timeout")
        .click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.selected.as_deref(), Some("api#221"));
    assert!(
        !harness.state().on_screen(Pane::Detail),
        "single-click must not open a closed Detail"
    );

    double_click(&mut harness, "Retry upload on timeout");
    assert_eq!(harness.state().state.selected.as_deref(), Some("api#221"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "double-click opens Detail"
    );

    harness.state_mut().close_pane(Pane::Detail);
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Detail));

    harness.get_by_label("Open Detail for api#221").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.selected.as_deref(), Some("api#221"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "row Detail button opens Detail in one click"
    );
}

#[test]
fn my_tickets_single_click_folds_while_double_click_and_button_open_detail_without_flipping_fold() {
    let mut harness = pane_window("mytickets.json", Pane::Tickets);
    assert!(!harness.state().on_screen(Pane::Detail));
    let fold = Folds::ticket("API-212");
    assert!(!harness.state().state.folds.open(&fold, false));

    let detail_btn = harness.get_by_label("Open Detail for API-212").rect();
    let chat_btn = harness.get_by_label("Chat about API-212").rect();
    assert!(
        detail_btn.right() < chat_btn.left(),
        "Detail button stands to the left of Chat: detail={detail_btn:?}, chat={chat_btn:?}"
    );

    harness
        .get_by_role_and_label(egui::Role::Button, "Refunds for lost parcels")
        .click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().state.tickets.picked.as_deref(),
        Some("API-212")
    );
    assert!(
        harness.state().state.folds.open(&fold, false),
        "single-click keeps toggling the fold"
    );
    assert!(
        !harness.state().on_screen(Pane::Detail),
        "single-click must not open a closed Detail"
    );

    double_click(&mut harness, "Refunds for lost parcels");
    assert!(
        harness.state().on_screen(Pane::Detail),
        "double-click opens Detail"
    );
    assert!(
        harness.state().state.folds.open(&fold, false),
        "double-click preserves the fold state"
    );

    harness.state_mut().close_pane(Pane::Detail);
    harness.run_steps(4);
    let was_open = harness.state().state.folds.open(&fold, false);
    harness.get_by_label("Open Detail for API-212").click();
    harness.run_steps(4);
    assert_eq!(
        harness.state().state.tickets.picked.as_deref(),
        Some("API-212")
    );
    assert!(
        harness.state().on_screen(Pane::Detail),
        "row Detail button opens Detail in one click"
    );
    assert_eq!(
        harness.state().state.folds.open(&fold, false),
        was_open,
        "row Detail button leaves fold unchanged"
    );
}

#[test]
fn pr_reviews_single_click_keeps_detail_closed_while_double_click_and_button_open_it() {
    let mut harness = pane_window("reviews.json", Pane::Reviews);
    let row = "Cap the daily orders per customer, #209, Checks failed · Inês fixes them";
    assert!(!harness.state().on_screen(Pane::Detail));

    harness
        .get_by_role_and_label(egui::Role::Button, row)
        .click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.reviews.picked(), Some("api#209"));
    assert!(
        !harness.state().on_screen(Pane::Detail),
        "single-click must not open a closed Detail"
    );

    double_click(&mut harness, row);
    assert_eq!(harness.state().state.reviews.picked(), Some("api#209"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "double-click opens Detail"
    );

    harness.state_mut().close_pane(Pane::Detail);
    harness.run_steps(4);
    assert!(!harness.state().on_screen(Pane::Detail));

    harness.get_by_label("Open Detail for api#209").click();
    harness.run_steps(4);
    assert_eq!(harness.state().state.reviews.picked(), Some("api#209"));
    assert!(
        harness.state().on_screen(Pane::Detail),
        "row Detail button opens Detail in one click"
    );
}

fn has_icon_mesh<S>(harness: &Harness<'_, S>, rect: Rect) -> bool {
    let area = rect.expand(1.5);
    shapes(&harness.output().shapes)
        .into_iter()
        .any(|shape| match shape {
            Shape::Rect(r) => {
                r.fill_texture_id() != egui::TextureId::default() && area.contains_rect(r.rect)
            }
            Shape::Mesh(mesh) => area.contains_rect(mesh.calc_bounds()),
            _ => false,
        })
}

fn has_unread_dot<S>(harness: &Harness<'_, S>, rect: Rect) -> bool {
    let area = rect.expand(theme::UNREAD_DOT + 3.0);
    let blue = theme::SPRING_NIGHT.blue;
    shapes(&harness.output().shapes).into_iter().any(|shape| {
        matches!(
            shape,
            Shape::Circle(circle)
                if circle.fill == blue
                    && (circle.radius - theme::UNREAD_DOT).abs() <= 0.5
                    && area.contains(circle.center)
        )
    })
}

fn has_filled_pill<S>(harness: &Harness<'_, S>, text_rect: Rect) -> bool {
    shapes(&harness.output().shapes).into_iter().any(|shape| {
        matches!(
            shape,
            Shape::Rect(rect)
                if rect.fill != Color32::TRANSPARENT
                    && rect.rect.width() < 240.0
                    && rect.rect.height() < theme::REVIEW_ROW
                    && rect.rect.contains_rect(text_rect.shrink(1.0))
        )
    })
}

fn pane_window_with(
    name: &str,
    pane: Pane,
    tickets: &'static str,
    size: egui::Vec2,
) -> Harness<'static, App> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rowdetail");
    std::fs::create_dir_all(&dir).unwrap();
    let layout = dir.join(name);
    let _ = std::fs::remove_file(&layout);
    let mut prs = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world");
    prs.jira_signed_in = true;
    let prw = Fixed::new(prs, tickets, REVIEWS_CARDS_WORLD);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(size)
            .build_eframe(move |_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(4);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().focus_pane(pane);
    harness.run_steps(6);
    harness
}

#[test]
fn row_actions_hide_at_rest_and_reveal_on_hover_select_and_focus_without_shift() {
    let mut prs = pane_window_with(
        "disclosure-prs.json",
        Pane::List,
        TICKETS_WORLD,
        egui::vec2(1400.0, 900.0),
    );
    prs.state_mut().state.selected = None;
    prs.hover_at(Pos2::new(2.0, 2.0));
    prs.run_steps(4);
    let d1 = prs.get_by_label("Open Detail for api#221").rect();
    let c1 = prs.get_by_label("Chat about api#221").rect();
    let stand_rest = find(&prs, "Needs your call \u{b7} 2").rect;
    assert!(
        !has_icon_mesh(&prs, d1),
        "My PRs Detail icon hidden at rest"
    );
    assert!(!has_icon_mesh(&prs, c1), "My PRs Chat icon hidden at rest");

    let row1 = prs
        .get_by_role_and_label(Role::Button, "Retry upload on timeout")
        .rect();
    prs.hover_at(row1.center());
    prs.run_steps(4);
    assert!(has_icon_mesh(&prs, d1), "My PRs Detail icon shown on hover");
    assert!(has_icon_mesh(&prs, c1), "My PRs Chat icon shown on hover");
    let stand_hover = find(&prs, "Needs your call \u{b7} 2").rect;
    assert!(
        (stand_hover.left() - stand_rest.left()).abs() <= 0.5,
        "status column must not shift on hover: rest={stand_rest:?} hover={stand_hover:?}"
    );

    prs.hover_at(Pos2::new(2.0, 2.0));
    prs.state_mut().state.selected = Some("api#214".into());
    prs.run_steps(4);
    let d2 = prs.get_by_label("Open Detail for api#214").rect();
    let c2 = prs.get_by_label("Chat about api#214").rect();
    assert!(!has_icon_mesh(&prs, d1), "unselected row stays hidden");
    assert!(has_icon_mesh(&prs, d2), "selected row shows Detail icon");
    assert!(has_icon_mesh(&prs, c2), "selected row shows Chat icon");

    prs.get_by_role_and_label(Role::Button, "Retry upload on timeout")
        .focus();
    prs.run_steps(4);
    assert!(has_icon_mesh(&prs, d1), "focused row shows Detail icon");
    assert!(has_icon_mesh(&prs, c1), "focused row shows Chat icon");

    let mut reviews = pane_window_with(
        "disclosure-rev.json",
        Pane::Reviews,
        TICKETS_WORLD,
        egui::vec2(1400.0, 900.0),
    );
    reviews.hover_at(Pos2::new(2.0, 2.0));
    reviews.run_steps(4);
    let rd = reviews.get_by_label("Open Detail for api#220").rect();
    let tag_rest = find(&reviews, "Ready to approve").rect;
    assert!(
        !has_icon_mesh(&reviews, rd),
        "PR reviews Detail icon hidden at rest"
    );
    let rev_row = reviews
        .get_by_label_contains("Round the refunds to cents")
        .rect();
    reviews.hover_at(rev_row.center());
    reviews.run_steps(4);
    assert!(
        has_icon_mesh(&reviews, rd),
        "PR reviews Detail icon shown on hover"
    );
    let tag_hover = find(&reviews, "Ready to approve").rect;
    assert!(
        (tag_hover.left() - tag_rest.left()).abs() <= 0.5,
        "PR reviews status must not shift on hover: rest={tag_rest:?} hover={tag_hover:?}"
    );

    let mut tickets = pane_window_with(
        "disclosure-tkt.json",
        Pane::Tickets,
        TICKETS_WORLD,
        egui::vec2(1400.0, 900.0),
    );
    tickets.hover_at(Pos2::new(2.0, 2.0));
    tickets.run_steps(4);
    let td = tickets.get_by_label("Open Detail for API-40").rect();
    let tc = tickets.get_by_label("Chat about API-40").rect();
    let row40 = tickets
        .get_by_role_and_label(Role::Button, "Cache the price list")
        .rect();
    let pts_rest = painted(&tickets)
        .into_iter()
        .find(|t| t.words == "2" && row40.contains(t.rect.center()))
        .expect("API-40 points at rest")
        .rect;
    assert!(
        !has_icon_mesh(&tickets, td),
        "My tickets Detail icon hidden at rest"
    );
    assert!(
        !has_icon_mesh(&tickets, tc),
        "My tickets Chat icon hidden at rest"
    );

    tickets.hover_at(row40.center());
    tickets.run_steps(4);
    assert!(
        has_icon_mesh(&tickets, td),
        "My tickets Detail icon shown on hover"
    );
    assert!(
        has_icon_mesh(&tickets, tc),
        "My tickets Chat icon shown on hover"
    );
    let pts_hover = painted(&tickets)
        .into_iter()
        .find(|t| t.words == "2" && row40.contains(t.rect.center()))
        .expect("API-40 points on hover")
        .rect;
    assert!(
        (pts_hover.left() - pts_rest.left()).abs() <= 0.5,
        "My tickets metadata must not shift on hover: rest={pts_rest:?} hover={pts_hover:?}"
    );
}

#[test]
fn unread_chat_keeps_quiet_icon_and_dot_anchored_at_rest_and_on_hover() {
    let mut harness = pane_window_with(
        "unread-anchor.json",
        Pane::Tickets,
        TICKETS_WORLD,
        egui::vec2(1400.0, 900.0),
    );
    harness.hover_at(Pos2::new(2.0, 2.0));
    harness.run_steps(6);

    let chat_rest = harness
        .get_by_label("Chat about API-31, new messages")
        .rect();
    let detail_rest = harness.get_by_label("Open Detail for API-31").rect();
    assert!(
        has_icon_mesh(&harness, chat_rest),
        "unread chat row keeps quiet Chat icon visible at rest"
    );
    assert!(
        has_unread_dot(&harness, chat_rest),
        "unread chat row keeps blue unread dot visible at rest"
    );
    assert!(
        !has_icon_mesh(&harness, detail_rest),
        "Detail icon stays hidden at rest even when chat is unread"
    );

    let row = harness
        .get_by_role_and_label(Role::Button, "Rotate the keys of the upload client")
        .rect();
    harness.hover_at(row.center());
    harness.run_steps(4);
    let chat_hover = harness
        .get_by_label("Chat about API-31, new messages")
        .rect();
    let detail_hover = harness.get_by_label("Open Detail for API-31").rect();
    assert!(
        has_icon_mesh(&harness, detail_hover),
        "Detail icon reveals on hover"
    );
    assert!(
        has_icon_mesh(&harness, chat_hover),
        "Chat icon stays visible on hover"
    );
    assert!(
        has_unread_dot(&harness, chat_hover),
        "unread dot stays visible on hover"
    );
    assert!(
        (chat_hover.left() - chat_rest.left()).abs() <= 0.5,
        "revealing Detail must not shift Chat: rest={chat_rest:?} hover={chat_hover:?}"
    );
    assert!(
        detail_hover.right() < chat_hover.left(),
        "Detail sits to the left of anchored Chat"
    );
}

#[test]
fn my_tickets_metadata_rail_is_contiguous_without_blank_status_hole() {
    let mut harness = pane_window_with(
        "tickets-rail.json",
        Pane::Tickets,
        TICKETS_WORLD,
        egui::vec2(1200.0, 900.0),
    );
    harness
        .state_mut()
        .state
        .folds
        .keep(&Folds::ticket("API-31"), true);
    harness.run_steps(4);

    let row33 = harness
        .get_by_role_and_label(Role::Button, "Drop the old keys")
        .rect();
    let row40 = harness
        .get_by_role_and_label(Role::Button, "Cache the price list")
        .rect();
    let text_in = |row: Rect, words: &str| {
        painted(&harness)
            .into_iter()
            .find(|t| t.words == words && row.contains(t.rect.center()))
            .unwrap_or_else(|| panic!("{words:?} not found in {row:?}"))
            .rect
    };

    let todo = text_in(row33, "To Do");
    let one = text_in(row33, "1");
    let low = text_in(row33, "\u{2193}");
    let detail33 = harness.get_by_label("Open Detail for API-33").rect();
    let chat33 = harness.get_by_label("Chat about API-33").rect();

    assert!(
        one.left() - todo.right() <= theme::WIDE_GAP + 6.0,
        "To Do must sit contiguously beside points: todo={todo:?} one={one:?}"
    );
    assert!(
        low.left() - one.right() <= theme::WIDE_GAP + 6.0,
        "points must sit contiguously beside priority: one={one:?} low={low:?}"
    );
    assert!(
        detail33.right() < chat33.left() && chat33.right() < todo.left(),
        "Detail & Chat sit left of To Do: detail={detail33:?} chat={chat33:?} todo={todo:?}"
    );

    let two = text_in(row40, "2");
    let med = text_in(row40, "=");
    let chat40 = harness.get_by_label("Chat about API-40").rect();
    let gap = two.left() - chat40.right();
    assert!(
        gap <= theme::WIDE_GAP + 8.0,
        "statusless row must not leave a ~55 px hole between Chat and points: gap={gap} chat={chat40:?} two={two:?}"
    );
    assert!(
        (one.center().x - two.center().x).abs() <= 1.0,
        "points stay aligned across rows: one={one:?} two={two:?}"
    );
    assert!(
        (low.left() - med.left()).abs() <= 1.0,
        "priority marks stay aligned across rows: low={low:?} med={med:?}"
    );
}

#[test]
fn pr_reviews_uses_bare_colored_status_text_and_keeps_blocker_chips() {
    let harness = pane_window_with(
        "reviews-bare-status.json",
        Pane::Reviews,
        TICKETS_WORLD,
        egui::vec2(1200.0, 900.0),
    );
    for status in ["Ready to approve", "Reviewing", "Queued", "Changes asked"] {
        let drawn = find(&harness, status);
        assert_eq!(
            drawn.font,
            theme::semibold(theme::BODY),
            "{status} uses semibold BODY matching My PRs"
        );
        assert!(
            !has_filled_pill(&harness, drawn.rect),
            "{status} must render as bare text without a filled pill background"
        );
    }
    let conflict = find(&harness, "Conflict");
    assert!(
        has_filled_pill(&harness, conflict.rect),
        "inline Conflict blocker must keep its filled red chip"
    );
}

#[test]
fn my_prs_aligns_titles_on_one_axis_and_places_repo_link_on_line_two() {
    let mut data: MyPrs = serde_json::from_str(WORLD).expect("valid my-prs fixture");
    data.band.cards[0].repo = "api".into();
    data.band.cards[1].repo = "payments-ledger-service".into();
    data.band.cards[2].repo = "web".into();

    let mut wide_state = State::new();
    wide_state.my_prs = Some(data.clone());
    let mut wide = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(900.0, 500.0))
        .build_ui(move |ui| {
            let _ = List {
                state: &mut wide_state,
            }
            .ui(ui);
        });
    wide.run_steps(4);

    let t0 = find(&wide, "Retry upload on timeout").rect;
    let t1 = find(&wide, "Split the ledger writer").rect;
    let t2 = find(&wide, "Fix the header on small screens").rect;
    assert!(
        (t0.left() - t1.left()).abs() <= 0.5 && (t0.left() - t2.left()).abs() <= 0.5,
        "titles across varying repo slugs must share one left X: t0={t0:?} t1={t1:?} t2={t2:?}"
    );
    let l0 = wide.get_by_label("api #221 \u{2197}").rect();
    let l1 = wide
        .get_by_label("payments-ledger-service #214 \u{2197}")
        .rect();
    let l2 = wide.get_by_label("web #88 \u{2197}").rect();
    for (title, link) in [(t0, l0), (t1, l1), (t2, l2)] {
        assert!(
            link.center().y > title.center().y + theme::ROW * 0.5,
            "repo #num link sits on line 2 under title: title={title:?} link={link:?}"
        );
        assert!(
            (link.left() - title.left()).abs() <= 1.0,
            "repo #num link aligns with title left X: title={title:?} link={link:?}"
        );
    }

    let mut narrow_state = State::new();
    narrow_state.my_prs = Some(data);
    let mut narrow = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(360.0, 500.0))
        .build_ui(move |ui| {
            let _ = List {
                state: &mut narrow_state,
            }
            .ui(ui);
        });
    narrow.run_steps(4);
    collision::assert_no_collisions(
        &narrow.ctx,
        &narrow.output().shapes,
        Rect::from_min_size(Pos2::ZERO, egui::vec2(360.0, 500.0)),
    );
}

#[test]
fn my_prs_detail_stage_strip_is_horizontal_clean_and_fits_automation_at_720_height() {
    let data: MyPrs = serde_json::from_str(WORLD).expect("valid my-prs fixture");
    let first_key = data.band.cards[0].key.clone();
    let mut state = State::new();
    state.my_prs = Some(data);
    state.selected = Some(first_key);
    let mut detail = prw_ui::kit_harness::builder(&theme::SPRING_NIGHT, common::setup)
        .with_size(egui::vec2(340.0, 620.0))
        .build_ui(move |ui| {
            let _ = Detail {
                state: &mut state,
                view: MainView::MyPrs,
            }
            .ui(ui);
        });
    detail.run_steps(4);

    let review = find(&detail, "Review (2)").rect;
    let fix = find(&detail, "Fix (0/2)").rect;
    let push = find(&detail, "Push").rect;
    let merge = find(&detail, "Merge").rect;
    for stage in [fix, push, merge] {
        assert!(
            (stage.center().y - review.center().y).abs() <= 2.0,
            "all 4 stages must sit on one horizontal line at 340 px: review={review:?} stage={stage:?}"
        );
    }
    assert!(
        review.right() < fix.left() && fix.right() < push.left() && push.right() < merge.left()
    );

    let chat_top = detail.get_by_label("Stages").rect().top();
    let strip_texts: Vec<_> = painted(&detail)
        .into_iter()
        .filter(|t| t.rect.bottom() <= chat_top)
        .collect();
    assert!(
        !strip_texts.iter().any(|t| t.words.contains("Fix:")),
        "sub-label must not contain stray Fix: colon: {strip_texts:?}"
    );
    assert!(
        !strip_texts.iter().any(|t| t.words.contains("0 of 2")),
        "sub-label must not duplicate 0 of 2 count: {strip_texts:?}"
    );
    assert!(
        strip_texts.iter().any(|t| t.words.contains("11:15")),
        "sub-label carries review timestamp: {strip_texts:?}"
    );
    collision::assert_no_collisions(
        &detail.ctx,
        &detail.output().shapes,
        Rect::from_min_size(Pos2::ZERO, egui::vec2(340.0, 620.0)),
    );

    detail.hover_at(review.center());
    detail.run_steps(10);
    detail.get_by_label_contains("11:15 \u{b7} 2 found");

    detail.hover_at(fix.center());
    detail.run_steps(10);
    detail.get_by_label_contains("0 of 2 \u{b7} yours");

    let mut full = pane_window_with(
        "detail-720.json",
        Pane::List,
        TICKETS_WORLD,
        egui::vec2(1280.0, 720.0),
    );
    full.state_mut().state.selected = Some("api#221".into());
    full.state_mut().frame.open_tool(Tool::Detail);
    full.run_steps(6);
    let detail_pane = full.state().pane_rect(Pane::Detail).expect("Detail open");
    let automation = full
        .get_by_role_and_label(Role::Button, "Automation")
        .rect();
    assert!(
        automation.bottom() <= detail_pane.bottom() + 1.0,
        "Automation must fit inside 720 px height without clipping: auto={automation:?} pane={detail_pane:?}"
    );
}
