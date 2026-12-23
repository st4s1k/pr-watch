use crate::common;
use crate::common::fixed::WORLD;
use crate::common::painted::{painted, shapes, starting, Painted};
use crate::history::sample_history;
use crate::mineshape::stories;
use crate::widthmatrix::TicketsHarness;
use eframe::egui::{self, epaint::ColorMode, vec2, Rect, Shape};
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme::{self, Palette, SPRING_NIGHT};
use prw_ui::themes::SPRING;
use prw_window::folds::Folds;
use prw_window::handsteps::HandSteps;
use prw_window::list::List;
use prw_window::myprs::MyPrs;
use prw_window::state::State;
use serde_json::json;

const NARROW: f32 = 400.0;
const WIDE: f32 = 1000.0;
const TALL: f32 = 1500.0;

fn list_in(palette: &'static Palette, width: f32, data: MyPrs) -> Harness<'static, State> {
    let mut state = State::new();
    state.my_prs = Some(data);
    state.history.set_answer(Some(sample_history()));
    for fold in [
        Folds::history("all"),
        Folds::history_story("23", "KIT-140"),
        Folds::history_sprint("none"),
    ] {
        state.folds.keep(&fold, true);
    }
    let mut harness = prw_ui::kit_harness::builder(palette, common::setup)
        .with_size(vec2(width, TALL))
        .build_ui_state(
            |ui, state: &mut State| {
                List { state }.ui(ui);
            },
            state,
        );
    harness.run_steps(4);
    harness
}

fn list(width: f32, data: MyPrs) -> Harness<'static, State> {
    list_in(&SPRING_NIGHT, width, data)
}

fn named<'a>(texts: &'a [Painted], words: &str) -> &'a Painted {
    texts
        .iter()
        .find(|text| text.words == words)
        .unwrap_or_else(|| {
            let all: Vec<_> = texts.iter().map(|text| &text.words).collect();
            panic!("no {words:?} among {all:?}")
        })
}

fn branch_ends(harness: &Harness<'_, State>) -> Vec<egui::Pos2> {
    let guide = theme::tokens(&harness.ctx).guide;
    shapes(&harness.output().shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Path(path) if path.stroke.color == ColorMode::Solid(guide) => {
                path.points.last().copied()
            }
            Shape::LineSegment { points, stroke } if stroke.color == guide => Some(points[1]),
            _ => None,
        })
        .collect()
}

fn gap_before(harness: &Harness<'_, State>, text: &Painted) -> f32 {
    let end = branch_ends(harness)
        .into_iter()
        .filter(|end| (end.y - text.rect.center().y).abs() <= 1.0)
        .map(|end| end.x)
        .fold(f32::NEG_INFINITY, f32::max);
    text.rect.left() - end
}

#[test]
fn a_narrow_story_keeps_its_title_whole_and_says_its_key_once() {
    let harness = list(NARROW, stories());
    let texts = painted(&harness);
    let title = named(&texts, "Cancel an order");
    assert!(!title.cut, "the title is drawn whole");
    let on_head = |text: &&Painted| {
        (text.rect.center().y - title.rect.center().y).abs() < theme::STORY_HEAD / 2.0
    };
    let keyed = texts
        .iter()
        .filter(on_head)
        .filter(|text| text.words.contains("API-5"));
    assert_eq!(keyed.count(), 1, "the key stands once, as the head's link");
}

#[test]
fn a_narrow_row_cuts_no_grey_fact_and_keeps_its_age() {
    let mut data = stories();
    for card in &mut data.band.cards {
        card.draft = true;
        card.lines = Some(12_345);
    }
    for width in [NARROW, 320.0] {
        let harness = list(width, data.clone());
        let texts = painted(&harness);
        for card in &data.band.cards {
            let title = named(&texts, &card.title).rect;
            let age = card.age.clone().unwrap();
            let grey: Vec<&Painted> = texts
                .iter()
                .filter(|text| text.colour == SPRING_NIGHT.muted)
                .filter(|text| text.rect.top() >= title.center().y)
                .filter(|text| text.rect.top() < title.top() + theme::CARD_ROW)
                .collect();
            for text in grey.iter().filter(|text| text.words != card.word) {
                assert!(!text.cut, "{width}: {:?} is cut", text.words);
            }
            assert!(
                grey.iter().any(|text| text.words.ends_with(&age)),
                "{width}: {} does not say {age}",
                card.key
            );
        }
    }
}

#[test]
fn every_word_after_a_caret_or_a_mark_starts_on_one_edge() {
    for width in [NARROW, WIDE] {
        let harness = list(width, stories());
        let texts = painted(&harness);
        let head = named(&texts, "Cancel an order").mesh_left;
        let first = if width < theme::ROW_BREAK {
            "Bump the retry crate"
        } else {
            "api #219 \u{2197}"
        };
        for words in [first, "History", "Cache the totals"] {
            let left = named(&texts, words).mesh_left;
            assert!((left - head).abs() <= 1.0, "{width} {words}: {left} {head}");
        }
    }
}

#[test]
fn a_box_of_left_for_you_starts_on_the_edge_of_its_heads_words() {
    let hand: HandSteps = serde_json::from_value(json!({
        "word": "Left for you", "done": false, "tickable": true,
        "steps": [{"text": "Tell the support team", "ticked": false}],
    }))
    .unwrap();
    for width in [NARROW, WIDE] {
        let hand = hand.clone();
        let mut harness = prw_ui::kit_harness::builder(&SPRING_NIGHT, common::setup)
            .with_size(vec2(width, 200.0))
            .build_ui_state(
                move |ui, folds: &mut Folds| {
                    prw_window::handsteps::HandView::plain("api#1", &hand).ui(ui, folds);
                },
                Folds::default(),
            );
        harness.run_steps(2);
        let head = named(&painted(&harness), "Left for you").rect.left();
        let step = harness.get_by_label("Tell the support team").rect().left();
        assert!((step - head).abs() <= 1.0, "{width}: {step} against {head}");
    }
}

fn covers(rect: Rect, line: &[egui::Pos2; 2]) -> bool {
    let pixel = Rect::from_min_max(line[0], egui::pos2(line[1].x, line[1].y + 1.0));
    let both = rect.intersect(pixel);
    both.width() > 0.5 && both.height() > 0.5
}

#[test]
fn a_head_leaves_the_line_of_the_row_above_it_whole() {
    let harness = list_in(&SPRING, WIDE, stories());
    let output = harness.output();
    let all = shapes(&output.shapes);
    let mut lines = 0;
    for (at, shape) in all.iter().enumerate() {
        let Shape::LineSegment { points, stroke } = shape else {
            continue;
        };
        if stroke.color != SPRING.hair || (points[0].y - points[1].y).abs() > 0.5 {
            continue;
        }
        lines += 1;
        for later in &all[at + 1..] {
            if let Shape::Rect(ground) = later {
                if ground.rect.width() <= theme::CARD_EDGE {
                    continue;
                }
                assert!(
                    ground.fill == egui::Color32::TRANSPARENT || !covers(ground.rect, points),
                    "{:?} covers the line {points:?}",
                    ground.rect
                );
            }
        }
    }
    assert!(lines > 10, "the rows draw their lines: {lines}");
}

fn centre<S>(harness: &Harness<'_, S>, label: &str) -> f32 {
    let node = harness
        .query_all_by_label(label)
        .next()
        .unwrap_or_else(|| panic!("no {label:?}"));
    node.rect().center().x
}

fn last_chat<S>(harness: &Harness<'_, S>) -> f32 {
    harness
        .query_all_by_label_contains("Chat about ")
        .map(|node| node.rect().center().x)
        .fold(0.0, f32::max)
}

#[test]
fn the_refresh_icon_stands_over_the_chat_buttons() {
    for width in [NARROW, WIDE] {
        let prs = list(width, stories());
        let (refresh, chat) = (centre(&prs, "Refresh My PRs"), last_chat(&prs));
        assert!((refresh - chat).abs() <= 0.5, "{width}: {refresh} {chat}");

        let mut tickets = prw_ui::kit_harness::builder(&SPRING_NIGHT, common::setup)
            .with_size(vec2(width, TALL))
            .build_ui_state(
                |ui, state: &mut TicketsHarness| state.show(ui),
                TicketsHarness::of(common::world()),
            );
        tickets.run_steps(4);
        let refresh = tickets.get_by_label("Refresh My tickets").rect();
        let above = if width < theme::ROW_BREAK {
            last_chat(&tickets)
        } else {
            let row = tickets.get_by_role_and_label(egui::Role::Button, "Sprint 24");
            row.rect().right() - theme::PAD - theme::ICON_BUTTON.x / 2.0
        };
        assert!(
            (refresh.center().x - above).abs() <= 0.5,
            "{width}: {refresh:?} {above}"
        );
    }
}

#[test]
fn a_branch_ends_a_gap_before_the_words_it_leads_to() {
    let harness = list(WIDE, stories());
    let texts = painted(&harness);
    let row = named(&texts, "Drop the old report flag").rect.center().y;
    let state = texts
        .iter()
        .find(|text| text.words == "closed" && (text.rect.center().y - row).abs() < 1.0)
        .expect("the PR's state");
    for text in [
        &starting(&harness, "KIT-151"),
        &starting(&harness, "KIT-143"),
        state,
    ] {
        let gap = gap_before(&harness, text);
        assert!((gap - 4.0).abs() <= 0.5, "{}: {gap}", text.words);
    }
}

#[test]
fn a_group_without_an_address_shows_its_key_in_its_title() {
    let mut data = serde_json::from_str::<MyPrs>(WORLD).unwrap();
    data.band.groups = stories().band.groups;
    data.band.cards = stories().band.cards;
    data.band.groups[0].url = String::new();
    data.band.groups[0].title = "[API-5] Cancel an order".into();
    let harness = list(NARROW, data);
    let texts = painted(&harness);
    assert!(starting(&harness, "[API-5]").words.contains("API-5"));
    assert!(texts.iter().all(|text| text.words != "API-5 \u{2197}"));
}
