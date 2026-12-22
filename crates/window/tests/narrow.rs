use crate::common;

use common::fixed::WORLD;
use common::watching::{cards_world, fix_clock, merged_world};
use eframe::egui::{self, CursorIcon, Event, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use prw_ui::parts::text_width;
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::detail::Detail;
use prw_window::folds::Folds;
use prw_window::list::{List, ListAction};
use prw_window::mainview::MainView;
use prw_window::merged::Which;
use prw_window::mergedstate::MergedState;
use prw_window::mergedview::MergedGo;
use prw_window::myprs::{Card, MyPrs};
use prw_window::pending::Pending;
use prw_window::reviewdetail::ReviewDetail;
use prw_window::reviews::{CardTone, ReviewsState, Said};
use prw_window::reviewspane::ReviewsPane;
use prw_window::rowroom::RowRoom;
use prw_window::state::State;
use std::path::Path;

fn my_prs_state() -> State {
    let mut state = State::new();
    let data = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture");
    state.selected = data.band.cards.first().map(|c| c.key.clone());
    state.my_prs = Some(data);
    state.merged.set_answer(Some(merged_world()));
    state
}

struct ReviewsFixture {
    reviews: ReviewsState,
    folds: Folds,
    merged: MergedState,
    pending: Pending,
}

impl ReviewsFixture {
    fn new(picked: Option<&str>, tag_on_first: bool) -> Self {
        fix_clock();
        let mut world = cards_world();
        if tag_on_first {
            world.band.bands[0].rows[0].tag = Some(Said {
                words: "Auto review".into(),
                tone: CardTone::Blue,
                tip: String::new(),
            });
        }
        let mut reviews = ReviewsState::default();
        reviews.set_answer(Some(world));
        if let Some(key) = picked {
            reviews.pick(key);
        }
        Self {
            reviews,
            folds: Folds::default(),
            merged: MergedState::default(),
            pending: Pending::default(),
        }
    }

    fn pane(&mut self, ui: &mut egui::Ui) {
        ReviewsPane {
            state: &self.reviews,
            folds: &mut self.folds,
            merged: &self.merged,
        }
        .ui(ui);
    }

    fn detail(&mut self, ui: &mut egui::Ui) {
        let row = self.reviews.picked_row().expect("a picked row");
        ReviewDetail {
            row,
            card: row.card.as_ref(),
            all_checks: false,
            refused: None,
            pending: &self.pending,
            folds: &mut self.folds,
        }
        .show(ui);
    }
}

#[test]
fn merged_heading_words_end_before_its_buttons() {
    let mut state = my_prs_state();
    let titles: Vec<String> = state
        .my_prs
        .as_ref()
        .unwrap()
        .band
        .cards
        .iter()
        .map(|c| c.title.clone())
        .collect();
    if let Some(data) = state.my_prs.as_mut() {
        data.band.cards[0].title =
            "A very long pull request title that must truncate before status words".into();
        data.band.cards[0].calls = 2;
    }
    let first_title = state.my_prs.as_ref().unwrap().band.cards[0].title.clone();

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(320.0, 600.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run();

    let heading = harness
        .query_all_by_role(Role::Heading)
        .find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with("Merged today"))
        })
        .expect("Merged today heading");
    let clear = harness.get_by_label("Clear all");
    let delete = harness.get_by_label("Delete merged branches\u{2026}");

    assert!(
        !heading.rect().intersects(clear.rect()),
        "heading {:?} overlaps Clear all {:?}",
        heading.rect(),
        clear.rect()
    );
    assert!(
        !heading.rect().intersects(delete.rect()),
        "heading {:?} overlaps Delete merged branches {:?}",
        heading.rect(),
        delete.rect()
    );

    let first_row = harness.get_by_label(&first_title).rect();
    let second_row = harness.get_by_label(&titles[1]).rect();
    assert!(
        first_row.max.y <= second_row.min.y + 0.5,
        "first row {first_row:?} overlaps second row {second_row:?}"
    );
}

#[test]
fn detail_steps_stack_one_per_line_under_compact() {
    let mut state = my_prs_state();
    if let Some(data) = state.my_prs.as_mut() {
        let card = &mut data.band.cards[0];
        card.fold = None;
        card.plan.clear();
        card.review = None;
    }
    let step_names: Vec<String> = state.my_prs.as_ref().unwrap().band.cards[0]
        .steps
        .iter()
        .map(|s| s.name.clone())
        .collect();
    assert_eq!(step_names.len(), 4);

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(320.0, 600.0))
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
    harness.run();

    let rects: Vec<_> = step_names
        .iter()
        .map(|name| (name.as_str(), harness.get_by_label(name).rect()))
        .collect();

    for (name, rect) in &rects {
        let longest = name
            .split_whitespace()
            .map(|word| text_width(&harness.ctx, word, theme::semibold(theme::BODY)))
            .fold(0.0_f32, f32::max);
        assert!(
            rect.width() + 0.5 >= longest,
            "step '{name}' rect {rect:?} narrower than longest word ({longest})"
        );
    }

    for pair in rects.windows(2) {
        assert!(
            pair[1].1.top() >= pair[0].1.bottom() - 0.5,
            "step '{}' {:?} did not stack below '{}' {:?}",
            pair[1].0,
            pair[1].1,
            pair[0].0,
            pair[0].1
        );
    }
}

#[test]
fn a_merged_row_starts_where_a_my_prs_row_does() {
    let state = my_prs_state();
    let merged_title = state
        .merged
        .answer()
        .unwrap()
        .list(Which::Mine)
        .unwrap()
        .rows[0]
        .title
        .clone();
    let first_num = state.my_prs.as_ref().unwrap().band.cards[0].link_words();

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(600.0, 600.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run();

    let row_left = harness.get_by_label(&first_num).rect().left();
    let merged_left = harness.get_by_label(&merged_title).rect().left();
    assert!(
        (merged_left - row_left).abs() < 0.5,
        "merged row left {merged_left} != My PRs row left {row_left}"
    );
}

#[test]
fn titles_line_up_in_open_and_closed_bands() {
    let fixture = ReviewsFixture::new(None, false);

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(800.0, 900.0))
            .build_ui_state(
                |ui, f: &mut ReviewsFixture| {
                    f.pane(ui);
                },
                fixture,
            );
    harness.run();

    let open_band_x = harness.get_by_label("#212 \u{2197}").rect().left();
    let closed_band_x = harness.get_by_label("#209 \u{2197}").rect().left();
    assert!(
        (open_band_x - closed_band_x).abs() < 0.5,
        "open band #212 left {open_band_x} != closed band #209 left {closed_band_x}"
    );
}

#[test]
fn a_row_title_ends_before_its_status() {
    for width in [120.0_f32, 200.0, 320.0] {
        let left = 20.0;
        let right = left + width;
        let room = RowRoom {
            left,
            right,
            calls: 95.0,
            state: 80.0,
            spin: 14.0,
        };
        let split = room.split();
        assert!(split.title.min >= left && split.title.max <= right);
        assert!(split.state.min >= left && split.state.max <= right);
        assert!(split.calls.min >= left && split.calls.max <= right);
        if split.title.span() > 0.0 && split.state.span() > 0.0 {
            assert!(
                split.title.max + theme::WIDE_GAP <= split.state.min - room.spin + 0.01,
                "width {width}: title {:?} overlaps state {:?}",
                split.title,
                split.state
            );
        }
        if split.title.span() > 0.0 && split.calls.span() > 0.0 {
            assert!(
                split.title.max + theme::WIDE_GAP <= split.calls.min + 0.01,
                "width {width}: title {:?} overlaps calls {:?}",
                split.title,
                split.calls
            );
        }
        if split.state.span() > 0.0 && split.calls.span() > 0.0 {
            assert!(
                split.state.max + theme::WIDE_GAP <= split.calls.min + 0.01,
                "width {width}: state {:?} overlaps calls {:?}",
                split.state,
                split.calls
            );
        }
    }

    let roomy = RowRoom {
        left: 20.0,
        right: 420.0,
        calls: 80.0,
        state: 70.0,
        spin: 14.0,
    }
    .split();
    assert!(
        (roomy.state.span() - 70.0).abs() < 0.01,
        "state {:?} did not keep its natural width when the half holds it",
        roomy.state
    );
    assert!(
        (roomy.calls.span() - 80.0).abs() < 0.01,
        "calls {:?} did not keep its natural width when the half holds it",
        roomy.calls
    );
}

#[test]
fn the_button_bar_wraps_inside_detail() {
    let fixture = ReviewsFixture::new(Some("api#209"), false);
    let width = 360.0;

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(width, 900.0))
            .build_ui_state(
                |ui, f: &mut ReviewsFixture| {
                    f.detail(ui);
                },
                fixture,
            );
    harness.run();

    let limit = width - f32::from(theme::DETAIL_PAD_X) + 0.5;
    for label in [
        "Approve again",
        "Review now",
        "Move to Not reviewed",
        "What it did",
        "Stages",
    ] {
        let mut count = 0;
        for node in harness.get_all_by_label(label) {
            count += 1;
            let rect = node.rect();
            assert!(
                rect.max.x <= limit,
                "bar button '{label}' {rect:?} overflows right edge {limit}"
            );
        }
        assert!(count > 0, "expected at least one '{label}' button");
    }
}

#[test]
fn a_linked_pill_shows_the_pointing_hand() {
    let fixture = ReviewsFixture::new(Some("api#209"), false);

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(800.0, 900.0))
            .build_ui_state(
                |ui, f: &mut ReviewsFixture| {
                    f.detail(ui);
                },
                fixture,
            );
    harness.run();

    let linked_center = harness.get_by_label("test").rect().center();
    harness
        .input_mut()
        .events
        .push(Event::PointerMoved(linked_center));
    harness.step();
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        CursorIcon::PointingHand,
        "hovering linked check pill 'test' should show PointingHand"
    );

    let plain_center = harness.get_by_label("Conflicts").rect().center();
    harness
        .input_mut()
        .events
        .push(Event::PointerMoved(plain_center));
    harness.step();
    assert_ne!(
        harness.output().platform_output.cursor_icon,
        CursorIcon::PointingHand,
        "hovering unlinked pill 'Conflicts' must not show PointingHand"
    );
}

fn save_picture<S: 'static>(
    folder: &Path,
    name: &str,
    size: egui::Vec2,
    dark: bool,
    state: S,
    draw: impl FnMut(&mut egui::Ui, &mut S) + 'static,
) {
    let palette = Scheme::default_for(dark).palette;
    let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
        .with_size(size)
        .with_render_cursor(false)
        .build_ui_state(draw, state);
    harness.run_steps(4);
    let image = harness.render().expect("draw narrow pane picture");
    std::fs::create_dir_all(folder).unwrap();
    image.save(folder.join(name)).unwrap();
}

#[test]
fn narrow_panes_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = Path::new(&folder);
    for (dark, suffix) in [(true, "dark"), (false, "light")] {
        save_picture(
            folder,
            &format!("my-prs-320-{suffix}.png"),
            egui::vec2(320.0, 600.0),
            dark,
            my_prs_state(),
            |ui, state| {
                List { state }.ui(ui);
            },
        );
        save_picture(
            folder,
            &format!("detail-320-{suffix}.png"),
            egui::vec2(320.0, 600.0),
            dark,
            my_prs_state(),
            |ui, state| {
                Detail {
                    state,
                    view: MainView::MyPrs,
                }
                .ui(ui);
            },
        );
        save_picture(
            folder,
            &format!("reviews-picked-{suffix}.png"),
            egui::vec2(640.0, 900.0),
            dark,
            ReviewsFixture::new(Some("api#209"), true),
            |ui, f| {
                f.pane(ui);
            },
        );
        save_picture(
            folder,
            &format!("reviews-detail-320-{suffix}.png"),
            egui::vec2(320.0, 600.0),
            dark,
            ReviewsFixture::new(Some("api#209"), true),
            |ui, f| f.detail(ui),
        );
    }
}

fn long_rows_state() -> State {
    let mut state = my_prs_state();
    let data = state.my_prs.as_mut().expect("my prs");
    let card = &mut data.band.cards[0];
    let path = format!("src/{}fees/uploads.rs:42", "payments/voided/".repeat(5));
    assert_eq!(path.len(), 102);
    let ended: prw_window::myprs::FoldRow = serde_json::from_value(serde_json::json!({
        "id": "ended", "kind": "ended", "mark": "act", "title": "1 fix session ended",
        "body": true, "call": true, "part": "row ended",
        "owner": {"kind": "call", "name": "you", "said": "you"},
        "opens": {"kind": "ended", "parts": [
            {"kind": "session", "id": "API-12-api-fix", "endedAt": "09:50"},
            {"kind": "comment", "id": "PRRT_1", "first": null, "thread": null,
                "place": {"text": path, "url": "https://github.example/acme/api/pull/221#discussion_r1"},
                "mark": {"choices": [{"value": "", "label": "Open"}, {"value": "done", "label": "Done"}],
                    "label": "Open", "value": ""}},
        ]},
    }))
    .expect("a fold row");
    let rows = &mut card.fold.as_mut().expect("a fold").rows;
    let approval = rows.pop().expect("the approval row");
    rows.push(ended);
    rows.push(approval);
    card.plan = (1..=3)
        .map(|n| {
            let text = format!(
                "Step {n}: Lena checks that every refund for a lost parcel in the API goes back to the same account it came from"
            );
            serde_json::from_value(serde_json::json!({
                "text": text, "pieces": [{"kind": "text", "text": text}], "status": "done",
            }))
            .expect("a plan line")
        })
        .collect();
    state
}

fn painted_text_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::Shape, found: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                if !text.galley.text().trim().is_empty() {
                    found.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
                }
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|one| walk(one, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for one in shapes {
        walk(&one.shape, &mut found);
    }
    found
}

#[test]
fn every_detail_row_ends_inside_the_panel() {
    for width in [320.0, 480.0, 640.0] {
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(width, 1600.0))
                .build_ui_state(
                    |ui, state: &mut State| {
                        Detail {
                            state,
                            view: MainView::MyPrs,
                        }
                        .ui(ui);
                    },
                    long_rows_state(),
                );
        harness.run();

        let limit = width - f32::from(theme::DETAIL_PAD_X) + 0.5;
        let mark = harness.get_by_label("Mark this comment").rect();
        assert!(
            mark.max.x <= limit,
            "at {width} the picker {mark:?} ends past {limit}"
        );
        let mut nodes = 0;
        for node in harness.get_all(egui_kittest::kittest::by()) {
            if node.accesskit_node().bounding_box().is_none() {
                continue;
            }
            let rect = node.rect();
            let role = node.accesskit_node().role();
            if role == Role::Window {
                continue;
            }
            nodes += 1;
            assert!(
                rect.max.x <= limit,
                "at {width} the node {:?} '{}' {rect:?} ends past {limit}",
                role,
                node.accesskit_node().label().unwrap_or_default()
            );
        }
        assert!(nodes > 0);
        for (text, rect) in painted_text_rects(&harness.output().shapes) {
            assert!(
                rect.max.x <= limit,
                "at {width} the text '{text}' {rect:?} ends past {limit}"
            );
        }
        assert!(
            painted_text_rects(&harness.output().shapes)
                .iter()
                .any(|(text, _)| text == "a teammate"),
            "at {width} the owner column does not show 'a teammate'"
        );
    }
}

#[test]
fn a_narrow_my_prs_row_puts_state_and_link_on_line_two() {
    let title = "Retry upload on timeout";
    for width in [320.0_f32, 480.0, 600.0] {
        let mut data = MyPrs::default();
        data.band.count = 1;
        data.band.cards.push(Card {
            key: "org/api#221".into(),
            repo: "api".into(),
            number: prw_types::PrNumber::new(221),
            title: title.into(),
            url: "https://github.com/org/api/pull/221".into(),
            word: "Ready to merge".into(),
            lines: Some(142),
            ..Card::default()
        });
        let mut state = State::new();
        state.my_prs = Some(data);
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(width, 300.0))
                .build_ui_state(
                    |ui, state: &mut State| {
                        List { state }.ui(ui);
                    },
                    state,
                );
        harness.run();

        let row = harness.get_by_label(title).rect();
        let link = harness.get_by_label("api #221 \u{2197}").rect();
        if width < 560.0 {
            assert!(
                link.top() >= row.top() + theme::ROW - 1.0,
                "{width}: link {link:?} is not on line 2 of row {row:?}"
            );
            harness.get_by_label(title).hover();
            harness.run_steps(4);
            assert_eq!(
                harness.get_all_by_label(title).count(),
                1,
                "{width}: the title is cut, so a tooltip repeats it"
            );
        } else {
            assert!(
                (link.center().y - row.center().y).abs() < 1.0,
                "{width}: link {link:?} left the middle of row {row:?}"
            );
        }
    }
}

#[test]
fn merged_today_head_keeps_its_title_under_the_break() {
    for (words, go) in [
        ("Clear all", MergedGo::Clear(Which::Mine)),
        (
            "Delete merged branches\u{2026}",
            MergedGo::Branches(Which::Mine),
        ),
    ] {
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(320.0, 600.0))
                .build_ui_state(
                    |ui, (state, got): &mut (State, Option<ListAction>)| {
                        if let Some(action) = (List { state }).ui(ui) {
                            *got = Some(action);
                        }
                    },
                    (my_prs_state(), None),
                );
        harness.run();

        let heading = harness
            .query_all_by_role(Role::Heading)
            .find(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.starts_with("Merged today"))
            })
            .expect("Merged today heading")
            .rect();
        assert!(
            heading.width() + 0.5
                >= text_width(&harness.ctx, "Merged today", theme::semibold(theme::BODY)),
            "heading {heading:?} cuts its title"
        );
        for link in ["Clear all", "Delete merged branches\u{2026}"] {
            let rect = harness.get_by_label(link).rect();
            assert!(
                rect.top() >= heading.bottom() - 0.5,
                "{link} {rect:?} is not under the heading {heading:?}"
            );
        }

        harness.get_by_label(words).click();
        harness.run_steps(2);
        assert_eq!(harness.state().1, Some(ListAction::Merged(go)), "{words}");
    }
}

#[test]
fn detail_switches_align_vertically_in_narrow_panel() {
    let mut state = my_prs_state();
    if let Some(data) = state.my_prs.as_mut() {
        data.band.cards[0].auto_review = Some(prw_window::autoreview::AutoReviewLine {
            on: true,
            words: "From the repo rule".into(),
        });
    }

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(260.0, 600.0))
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
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Automation")
        .click();
    harness.run_steps(4);

    let fix = harness
        .get_by_role_and_label(Role::CheckBox, "Auto-fix")
        .rect();
    let push = harness
        .get_by_role_and_label(Role::CheckBox, "Auto-push")
        .rect();
    let review = harness
        .get_by_role_and_label(Role::CheckBox, "Auto review")
        .rect();

    assert!(
        (fix.left() - push.left()).abs() <= 0.5,
        "Auto-fix {fix:?} and Auto-push {push:?} switches do not share x-position"
    );
    assert!(
        (fix.left() - review.left()).abs() <= 0.5,
        "Auto-fix {fix:?} and Auto review {review:?} switches do not share x-position"
    );
    assert!(
        fix.bottom() <= push.top() + 0.5,
        "Auto-fix {fix:?} overlaps or does not sit above Auto-push {push:?}"
    );
    assert!(
        push.bottom() <= review.top() + 0.5,
        "Auto-push {push:?} overlaps or does not sit above Auto review {review:?}"
    );
}

fn slow_my_prs_state() -> State {
    let mut state = my_prs_state();
    if let Some(data) = state.my_prs.as_mut() {
        let card = data
            .band
            .cards
            .iter_mut()
            .find(|c| c.key == "api#214")
            .expect("api#214 in my-prs fixture");
        card.ticket = Some("PAYMENTS-12345".into());
        card.last_read = Some(prw_window::lastread::LastRead {
            age: "12 min".into(),
            when: "14:34".into(),
        });
        state.selected = Some(card.key.clone());
    }
    state
}

fn slow_reviews_fixture() -> ReviewsFixture {
    let mut fixture = ReviewsFixture::new(Some("api#212"), false);
    if let Some(mut answer) = fixture.reviews.answer().cloned() {
        let row = &mut answer.band.bands[0].rows[0];
        row.repo = "payments-api".into();
        row.checks = prw_window::reviews::Checks::Red;
        row.last_read = Some(prw_window::lastread::LastRead {
            age: "12 min".into(),
            when: "14:34".into(),
        });
        fixture.reviews.set_answer(Some(answer));
    }
    fixture
}

#[test]
fn slow_repo_age_shows_on_narrow_and_wide_rows_and_hovers_and_clears() {
    for (width, expected_age, number) in [
        (400.0_f32, "12 min old", "#214 \u{2197}"),
        (640.0_f32, "read 12 min ago", "api #214 \u{2197}"),
    ] {
        let mut state = slow_my_prs_state();
        if width < 560.0 {
            if let Some(data) = state.my_prs.as_mut() {
                let card = data
                    .band
                    .cards
                    .iter_mut()
                    .find(|c| c.key == "api#214")
                    .unwrap();
                card.word = "Reviewing · Waiting for required checks".into();
            }
        }
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(width, 600.0))
                .build_ui_state(
                    |ui, state: &mut State| {
                        List { state }.ui(ui);
                    },
                    state,
                );
        harness.run();

        let row = harness.get_by_label("Split the ledger writer").rect();
        let link = harness.get_by_label(number).rect();
        let age_node = harness.get_by_label(expected_age);
        let age = age_node.rect();
        assert!(
            row.contains_rect(age)
                || (age.left() >= row.left() - 0.5
                    && age.right() <= row.right() + 0.5
                    && age.top() >= row.top() - 0.5
                    && age.bottom() <= row.bottom() + 0.5),
            "{width}: age {age:?} outside row {row:?}"
        );
        assert!(
            !link.intersects(age),
            "{width}: link {link:?} overlaps age {age:?}"
        );
        if width < 560.0 {
            let texts = painted_text_rects(&harness.output().shapes);
            assert!(
                texts.iter().any(|(t, _)| t.starts_with("Review")),
                "{width}: expected cut Reviewing state word in {texts:?}"
            );
        }

        age_node.hover();
        harness.run_steps(4);
        assert!(
            harness
                .query_by_label(
                    "api was last read at 14:34. PR Watch reads it again at the next check."
                )
                .is_some(),
            "{width}: hover tooltip missing on my-prs row"
        );

        let cards = &mut harness.state_mut().my_prs.as_mut().unwrap().band.cards;
        cards
            .iter_mut()
            .find(|c| c.key == "api#214")
            .unwrap()
            .last_read = None;
        harness.run_steps(2);
        assert!(
            harness.query_by_label(expected_age).is_none(),
            "{width}: age stayed after good read"
        );
        assert!(
            harness.query_by_label("read 12 min ago").is_none()
                && harness.query_by_label("12 min old").is_none()
        );
    }

    for (width, expected_age) in [(320.0_f32, "12 min old"), (640.0_f32, "read 12 min ago")] {
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(width, 600.0))
                .build_ui_state(
                    |ui, f: &mut ReviewsFixture| {
                        f.pane(ui);
                    },
                    slow_reviews_fixture(),
                );
        harness.run();

        let detail_left = harness
            .get_by_label("Open Detail for api#212")
            .rect()
            .left();
        let link = harness.get_by_label("#212 \u{2197}").rect();
        let age_node = harness.get_by_label(expected_age);
        let age = age_node.rect();
        assert!(!link.intersects(age), "{width}: review link overlaps age");
        assert!(
            age.right() <= detail_left + 0.5,
            "{width}: review age {age:?} overflows past detail {detail_left}"
        );
        age_node.hover();
        harness.run_steps(4);
        assert!(
            harness
                .query_by_label(
                    "payments-api was last read at 14:34. PR Watch reads it again at the next check."
                )
                .is_some(),
            "{width}: hover tooltip missing on review row"
        );
    }

    let mut my_empty = slow_my_prs_state();
    if let Some(data) = my_empty.my_prs.as_mut() {
        let card = data
            .band
            .cards
            .iter_mut()
            .find(|c| c.key == "api#214")
            .unwrap();
        card.lines = None;
        card.age = None;
        card.repo.clear();
    }
    let mut detail_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(360.0, 600.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Detail {
                        state,
                        view: MainView::MyPrs,
                    }
                    .ui(ui);
                },
                my_empty,
            );
    detail_harness.run();
    assert!(detail_harness.query_by_label("read 12 min ago").is_some());

    let mut rev_empty = slow_reviews_fixture();
    if let Some(mut answer) = rev_empty.reviews.answer().cloned() {
        let row = &mut answer.band.bands[0].rows[0];
        row.author.clear();
        row.author_name.clear();
        row.lines = None;
        rev_empty.reviews.set_answer(Some(answer));
    }
    let mut rev_detail_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(360.0, 600.0))
            .build_ui_state(
                |ui, f: &mut ReviewsFixture| {
                    f.detail(ui);
                },
                rev_empty,
            );
    rev_detail_harness.run();
    let age_detail = rev_detail_harness.get_by_label("read 12 min ago");
    age_detail.hover();
    rev_detail_harness.run_steps(4);
    assert!(rev_detail_harness
        .query_by_label(
            "payments-api was last read at 14:34. PR Watch reads it again at the next check."
        )
        .is_some());
}

#[test]
fn slow_repo_age_pictures() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let folder = Path::new(&folder);
    for (dark, suffix) in [(true, "dark"), (false, "light")] {
        for width in [320.0_f32, 640.0] {
            save_picture(
                folder,
                &format!("slow-my-prs-{width:.0}-{suffix}.png"),
                egui::vec2(width, 400.0),
                dark,
                slow_my_prs_state(),
                |ui, state| {
                    List { state }.ui(ui);
                },
            );
            save_picture(
                folder,
                &format!("slow-reviews-{width:.0}-{suffix}.png"),
                egui::vec2(width, 400.0),
                dark,
                slow_reviews_fixture(),
                |ui, f| {
                    f.pane(ui);
                },
            );
        }
        save_picture(
            folder,
            &format!("slow-my-detail-{suffix}.png"),
            egui::vec2(480.0, 400.0),
            dark,
            slow_my_prs_state(),
            |ui, state| {
                Detail {
                    state,
                    view: MainView::MyPrs,
                }
                .ui(ui);
            },
        );
        save_picture(
            folder,
            &format!("slow-reviews-detail-{suffix}.png"),
            egui::vec2(480.0, 400.0),
            dark,
            slow_reviews_fixture(),
            |ui, f| {
                f.detail(ui);
            },
        );
    }

    let palette = Scheme::default_for(true).palette;
    let mut harness = prw_ui::kit_harness::builder(palette, crate::common::setup)
        .with_size(egui::vec2(640.0, 400.0))
        .with_render_cursor(false)
        .build_ui_state(
            |ui, state: &mut State| {
                List { state }.ui(ui);
            },
            slow_my_prs_state(),
        );
    harness.run_steps(4);
    harness.get_by_label("read 12 min ago").hover();
    harness.run_steps(4);
    let image = harness.render().expect("draw hover picture");
    image.save(folder.join("slow-hover-dark.png")).unwrap();
}

#[test]
fn review_detail_with_long_author_and_tag_keeps_age_inside_pane() {
    let mut fixture = slow_reviews_fixture();
    if let Some(mut answer) = fixture.reviews.answer().cloned() {
        let row = &mut answer.band.bands[0].rows[0];
        row.card = None;
        row.author_name = "Alexander Bartholomew-Montgomery".into();
        row.lines = Some(1620);
        row.tag = Some(prw_window::reviews::Said {
            words: "Needs check".into(),
            ..Default::default()
        });
        fixture.reviews.set_answer(Some(answer));
    }
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(280.0, 600.0))
            .build_ui_state(
                |ui, f: &mut ReviewsFixture| {
                    f.detail(ui);
                },
                fixture,
            );
    harness.run();
    let age = harness.get_by_label("read 12 min ago").rect();
    let tag = harness.get_by_label("Needs check").rect();
    assert!(
        age.right() <= 280.0,
        "review detail age {age:?} escaped 280 px pane"
    );
    assert!(
        age.right() <= tag.left() + 1.0,
        "review detail age {age:?} overlaps tag {tag:?}"
    );
}

#[test]
fn narrow_cut_state_word_with_empty_tip_shows_full_word_on_hover() {
    let mut state = slow_my_prs_state();
    if let Some(data) = state.my_prs.as_mut() {
        let card = data
            .band
            .cards
            .iter_mut()
            .find(|c| c.key == "api#214")
            .unwrap();
        card.word = "Reviewing · Waiting for required checks".into();
        card.tip = None;
    }
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(400.0, 600.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run();
    let stand = harness.get_by_label("Reviewing · Waiting for required checks");
    stand.hover();
    harness.run_steps(4);
    let matches = harness
        .query_all_by_label("Reviewing · Waiting for required checks")
        .count();
    assert!(
        matches >= 2,
        "expected hover tooltip repeating full state word, got {matches} labels"
    );
}

#[test]
fn tight_narrow_and_wide_my_prs_rows_keep_age_and_link_inside_buttons() {
    let mut narrow_state = slow_my_prs_state();
    if let Some(data) = narrow_state.my_prs.as_mut() {
        let card = data
            .band
            .cards
            .iter_mut()
            .find(|c| c.key == "api#214")
            .unwrap();
        card.calls = 2;
        card.word = "Reviewing · Waiting for required checks".into();
    }
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(320.0, 600.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                narrow_state,
            );
    harness.run();
    let detail_left = harness
        .get_by_label("Open Detail for api#214")
        .rect()
        .left();
    let link = harness.get_by_label("#214 \u{2197}").rect();
    let age = harness.get_by_label("12 min old").rect();
    assert!(
        link.right() <= age.left() + 1.0,
        "narrow link {link:?} overlaps age {age:?}"
    );
    assert!(
        age.right() <= detail_left + 0.5,
        "narrow age {age:?} overflows past detail {detail_left}"
    );

    let mut wide_state = slow_my_prs_state();
    if let Some(data) = wide_state.my_prs.as_mut() {
        let card = data
            .band
            .cards
            .iter_mut()
            .find(|c| c.key == "api#214")
            .unwrap();
        card.calls = 2;
        card.word = "Reviewing · Waiting for required checks".into();
        card.icon = None;
    }
    let mut wide_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(580.0, 600.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                wide_state,
            );
    wide_harness.run();
    let detail_left = wide_harness
        .get_by_label("Open Detail for api#214")
        .rect()
        .left();
    let age = wide_harness
        .query_by_label("12 min old")
        .or_else(|| wide_harness.query_by_label("read 12 min ago"))
        .expect("age label on tight wide row")
        .rect();
    let stand = wide_harness
        .get_by_label("Reviewing · Waiting for required checks")
        .rect();
    assert!(
        age.right() <= stand.left() + 1.0,
        "wide age {age:?} overlaps state word {stand:?}"
    );
    assert!(
        age.right() <= detail_left + 0.5,
        "wide age {age:?} overflows past detail {detail_left}"
    );
}

#[test]
fn narrow_review_row_with_long_repo_keeps_link_and_age_inside_row() {
    let mut fixture = slow_reviews_fixture();
    if let Some(mut answer) = fixture.reviews.answer().cloned() {
        let row = &mut answer.band.bands[0].rows[0];
        row.repo = "ledger-reporting-checkout-frontend".into();
        row.number = prw_types::PrNumber::new(182);
        row.url = "https://github.com/acme/ledger/pull/182".into();
        fixture.reviews.set_answer(Some(answer));
    }
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(320.0, 600.0))
            .build_ui_state(
                |ui, f: &mut ReviewsFixture| {
                    f.pane(ui);
                },
                fixture,
            );
    harness.run();
    let detail_left = harness
        .get_by_label("Open Detail for api#212")
        .rect()
        .left();
    let link = harness.get_by_label("#182 \u{2197}").rect();
    let age = harness.get_by_label("12 min old").rect();
    assert!(
        link.right() <= age.left() + 1.0,
        "review link {link:?} overlaps age {age:?}"
    );
    assert!(
        age.right() <= detail_left + 0.5,
        "review age {age:?} overflows past detail {detail_left}"
    );
}
