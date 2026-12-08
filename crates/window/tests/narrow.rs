use crate::common;

use common::fixed::WORLD;
use common::watching::{cards_world, fix_clock, merged_world};
use eframe::egui::{self, CursorIcon, Event, Role};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::parts::text_width;
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::detail::Detail;
use prw_window::folds::Folds;
use prw_window::list::List;
use prw_window::mainview::MainView;
use prw_window::merged::Which;
use prw_window::mergedstate::MergedState;
use prw_window::myprs::MyPrs;
use prw_window::pending::Pending;
use prw_window::reviews::{CardPress, ReviewsState};
use prw_window::reviewspane::ReviewsPane;
use prw_window::rowroom::RowRoom;
use prw_window::state::State;
use std::path::Path;

fn my_prs_state() -> State {
    let mut state = State::new();
    let data = MyPrs::parse(WORLD).expect("valid my-prs world fixture");
    state.selected = data.band.cards.first().map(|c| c.key.clone());
    state.my_prs = Some(data);
    state.merged.answer = Some(merged_world());
    state
}

struct ReviewsFixture {
    reviews: ReviewsState,
    folds: Folds,
    merged: MergedState,
    pending: Pending,
}

impl ReviewsFixture {
    fn new(open_card: Option<&str>, back_on_first: bool) -> Self {
        fix_clock();
        let mut world = cards_world();
        if back_on_first {
            world.band.bands[0].rows[0].back = Some(CardPress {
                does: "quiet-back".into(),
                words: "Move back".into(),
                tip: "Move back".into(),
            });
        }
        let mut reviews = ReviewsState::default();
        reviews.answer = Some(world);
        if let Some(key) = open_card {
            reviews.flip_open(key);
        }
        Self {
            reviews,
            folds: Folds::default(),
            merged: MergedState::default(),
            pending: Pending::default(),
        }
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

    let mut harness = Harness::builder()
        .with_size(egui::vec2(320.0, 600.0))
        .with_context_setup(crate::common::setup)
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
fn detail_steps_take_two_lines_under_340() {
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

    let mut harness = Harness::builder()
        .with_size(egui::vec2(320.0, 600.0))
        .with_context_setup(crate::common::setup)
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

    assert!(
        rects[2].1.top() >= rects[0].1.bottom() - 0.5,
        "third step {:?} did not wrap below first step {:?}",
        rects[2].1,
        rects[0].1
    );
}

#[test]
fn a_merged_row_starts_where_a_my_prs_row_does() {
    let state = my_prs_state();
    let merged_title = state
        .merged
        .answer
        .as_ref()
        .unwrap()
        .list(Which::Mine)
        .unwrap()
        .rows[0]
        .title
        .clone();
    let first_num = format!(
        "#{} \u{2197}",
        state.my_prs.as_ref().unwrap().band.cards[0].number
    );

    let mut harness = Harness::builder()
        .with_size(egui::vec2(600.0, 600.0))
        .with_context_setup(crate::common::setup)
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
fn stages_sits_at_the_right_end_of_line_two() {
    let fixture = ReviewsFixture::new(None, true);
    let first_label = fixture.reviews.answer.as_ref().unwrap().band.bands[0].rows[0].label();

    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 900.0))
        .with_context_setup(crate::common::setup)
        .build_ui_state(
            |ui, f: &mut ReviewsFixture| {
                ReviewsPane {
                    state: &f.reviews,
                    folds: &mut f.folds,
                    merged: &f.merged,
                    pending: &f.pending,
                }
                .ui(ui);
            },
            fixture,
        );
    harness.run();

    let row_rect = harness.get_by_label(&first_label).rect();
    let stages_rect = harness
        .get_all_by_label("Stages")
        .next()
        .expect("first Stages chip")
        .rect();
    let back_rect = harness.get_by_label("Move back").rect();

    assert!(
        stages_rect.top() >= row_rect.top() + theme::ROW - 1.0,
        "Stages {stages_rect:?} is not on line 2 of row {row_rect:?}"
    );
    assert!(
        (stages_rect.right() - (row_rect.right() - theme::PAD)).abs() < 1.0,
        "Stages right {} != row right - PAD {}",
        stages_rect.right(),
        row_rect.right() - theme::PAD
    );
    assert!(
        (stages_rect.right() - back_rect.right()).abs() < 1.0,
        "Stages right {} != back link right {}",
        stages_rect.right(),
        back_rect.right()
    );
}

#[test]
fn titles_line_up_in_open_and_closed_bands() {
    let fixture = ReviewsFixture::new(None, false);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 900.0))
        .with_context_setup(crate::common::setup)
        .build_ui_state(
            |ui, f: &mut ReviewsFixture| {
                ReviewsPane {
                    state: &f.reviews,
                    folds: &mut f.folds,
                    merged: &f.merged,
                    pending: &f.pending,
                }
                .ui(ui);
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
fn a_card_bar_wraps_inside_the_card() {
    let fixture = ReviewsFixture::new(Some("api#209"), false);
    let width = 360.0;

    let mut harness = Harness::builder()
        .with_size(egui::vec2(width, 900.0))
        .with_context_setup(crate::common::setup)
        .build_ui_state(
            |ui, f: &mut ReviewsFixture| {
                ReviewsPane {
                    state: &f.reviews,
                    folds: &mut f.folds,
                    merged: &f.merged,
                    pending: &f.pending,
                }
                .ui(ui);
            },
            fixture,
        );
    harness.run();

    let limit = width - theme::PAD + 0.5;
    for label in [
        "Approve again",
        "Review now",
        "Move to Quiet",
        "What it did",
    ] {
        let mut count = 0;
        for node in harness.get_all_by_label(label) {
            count += 1;
            let rect = node.rect();
            assert!(
                rect.max.x <= limit,
                "card bar button '{label}' {rect:?} overflows right edge {limit}"
            );
        }
        assert!(count > 0, "expected at least one '{label}' button");
    }
}

#[test]
fn a_linked_pill_shows_the_pointing_hand() {
    let fixture = ReviewsFixture::new(Some("api#209"), false);

    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 900.0))
        .with_context_setup(crate::common::setup)
        .build_ui_state(
            |ui, f: &mut ReviewsFixture| {
                ReviewsPane {
                    state: &f.reviews,
                    folds: &mut f.folds,
                    merged: &f.merged,
                    pending: &f.pending,
                }
                .ui(ui);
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
    let shade = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let mut harness = Harness::builder()
        .with_size(size)
        .with_theme(shade)
        .with_context_setup(move |ctx| {
            crate::common::setup(ctx);
            theme::install(ctx, palette);
        })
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
            &format!("reviews-open-{suffix}.png"),
            egui::vec2(640.0, 900.0),
            dark,
            ReviewsFixture::new(Some("api#209"), true),
            |ui, f| {
                ReviewsPane {
                    state: &f.reviews,
                    folds: &mut f.folds,
                    merged: &f.merged,
                    pending: &f.pending,
                }
                .ui(ui);
            },
        );
    }
}
