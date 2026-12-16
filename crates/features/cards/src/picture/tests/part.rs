use prw_core::table::TableDef;
use prw_store::registry::Registry;

use crate::picture::arrows::moves;
use crate::picture::check::Check;
use crate::picture::geometry::{Pt, Rect};
use crate::picture::layout::{Layout, Route};
use crate::picture::{Map, Part};
use crate::reviewed::Reviewed;

fn registry() -> Registry {
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);
    prw_reviews::register(&mut reg);
    reg
}

fn faults(name: &str, layout: &Layout) -> Vec<String> {
    let table = kept(name);
    let map = Map::from_config(name, name, &table, layout);
    Check(&map)
        .faults()
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn kept(name: &str) -> TableDef {
    registry()
        .table(name)
        .cloned()
        .unwrap_or_else(|| panic!("no table {name}"))
}

#[test]
fn the_prs_layout_gets_nothing_wrong() {
    assert_eq!(faults("pr", Part::Pr.layout()), Vec::<String>::new());
}

#[test]
fn the_reviewed_prs_layout_gets_nothing_wrong_and_nothing_slants() {
    let table = Reviewed::table();
    let map = Map::from_config(
        "review",
        "A reviewed PR's states",
        &table,
        Part::Review.layout(),
    );
    let svg = map.svg();
    let found: Vec<String> = Check(&map)
        .faults()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(found, Vec::<String>::new());
    assert_eq!(svg.matches("<path class=\"e\"").count(), 25);
    assert_eq!(
        svg.matches("data-from=\"After a review\" data-to=\"Waits for a review\"")
            .count(),
        1
    );
    assert!(!svg.contains("data-from=\"reviewing_now\" data-to=\"Waits for a review\""));
}

#[test]
fn the_tickets_layout_gets_nothing_wrong() {
    assert_eq!(faults("step", Part::Step.layout()), Vec::<String>::new());
}

#[test]
fn the_tickets_and_reviewed_layouts_have_no_crossing_arrows() {
    let reg = registry();
    let step = kept("step");
    let step_map = Map::from_config("step", "step", &step, Part::Step.layout());
    assert_eq!(Check(&step_map).crossings(), Vec::new());

    let review = Reviewed::table();
    let review_map = Map::from_config("review", "review", &review, Part::Review.layout());
    assert_eq!(Check(&review_map).crossings(), Vec::new());
    drop(reg);
}

#[test]
fn the_prs_layout_keeps_at_most_seven_square_crossings_away_from_labels() {
    let pr = kept("pr");
    let map = Map::from_config("pr", "pr", &pr, Part::Pr.layout());
    let crossings = Check(&map).crossings();
    assert!(
        crossings.len() <= 7,
        "PR layout has {} crossings: {crossings:?}",
        crossings.len()
    );
    assert!(
        crossings.iter().all(|c| c.square),
        "non-square crossing in PR: {crossings:?}"
    );
}

const OLD_PR_PLACES: [(&str, f64, f64, f64, f64); 19] = [
    ("in_review", 260.0, 698.0, 180.0, 56.0),
    ("fixing", 520.0, 691.0, 180.0, 70.0),
    ("checks_running", 780.0, 698.0, 180.0, 56.0),
    ("waits_for_approval", 1040.0, 698.0, 180.0, 56.0),
    ("ready_to_merge", 1040.0, 848.0, 180.0, 56.0),
    ("pushing", 260.0, 848.0, 180.0, 56.0),
    ("staged", 520.0, 848.0, 180.0, 56.0),
    ("your_call", 780.0, 848.0, 180.0, 56.0),
    ("behind_main", 260.0, 998.0, 180.0, 70.0),
    ("conflicts_with_main", 520.0, 998.0, 180.0, 70.0),
    ("check_failing", 780.0, 998.0, 180.0, 70.0),
    ("draft", 20.0, 691.0, 180.0, 70.0),
    ("held", 20.0, 841.0, 180.0, 70.0),
    ("reworking", 20.0, 991.0, 180.0, 70.0),
    ("stopped", 20.0, 1111.0, 180.0, 70.0),
    ("closed", 20.0, 1221.0, 180.0, 70.0),
    ("merge_refused", 780.0, 1111.0, 180.0, 70.0),
    ("merging", 1040.0, 1111.0, 180.0, 70.0),
    ("merged", 1040.0, 1218.0, 180.0, 70.0),
];

#[test]
fn the_prs_boxes_are_where_the_old_picture_had_them() {
    for (id, x, y, w, h) in OLD_PR_PLACES {
        assert_eq!(
            Part::Pr.layout().rect_of(id),
            Some(Rect { x, y, w, h }),
            "{id}"
        );
    }
    assert_eq!(Part::Pr.layout().boxes.len(), OLD_PR_PLACES.len());
}

#[test]
fn the_apps_picks_and_the_checks_closings_are_not_drawn() {
    let pr = kept("pr");
    let all = moves(&pr);
    let has = |from: &str, to: &str| all.iter().any(|(f, t, _)| *f == Some(from) && *t == to);
    assert!(
        has("waits_for_approval", "merging"),
        "the way to Merged is drawn"
    );
    assert!(!has("in_review", "merging"), "a pick");
    assert!(!has("fixing", "merged"), "the check's move");
    assert!(pr
        .rows
        .iter()
        .any(|row| row.from == Some("fixing") && row.to == "merged" && !row.drawn));
}

fn changed(change: impl FnOnce(&mut Layout)) -> Vec<String> {
    let mut layout = Layout {
        boxes: Part::Pr.layout().boxes,
        groups: Part::Pr.layout().groups,
        starts: Part::Pr.layout().starts,
        routes: Part::Pr.layout().routes,
        sides: Part::Pr.layout().sides,
        lands: Part::Pr.layout().lands,
        says: Part::Pr.layout().says,
        view: Part::Pr.layout().view,
    };
    change(&mut layout);
    faults("pr", &layout)
}

#[test]
fn a_state_with_no_box_and_the_moves_of_it_are_refused() {
    let found = changed(|layout| layout.boxes = &Part::Pr.layout().boxes[1..]);
    assert!(
        found.contains(&"in_review has no place".to_string()),
        "{found:?}"
    );
    assert!(
        found.iter().any(|fault| fault.contains("has no arrow")),
        "{found:?}"
    );
}

#[test]
fn an_arrow_over_a_box_is_refused() {
    let found = changed(|layout| layout.routes = &[]);
    assert!(
        found.iter().any(|fault| fault.contains("runs through")),
        "{found:?}"
    );
}

#[test]
fn words_over_other_words_are_refused() {
    let found = changed(|layout| layout.says = &[]);
    assert!(
        found
            .iter()
            .any(|fault| fault.contains("run over those of")),
        "{found:?}"
    );
}

#[test]
fn two_arrows_on_one_line_are_refused() {
    const LINE: &[Pt] = &[Pt { x: 110.0, y: 691.0 }, Pt { x: 110.0, y: 634.0 }];
    let found = changed(|layout| {
        layout.routes = &[
            Route {
                from: "draft",
                to: "in_review",
                points: LINE,
            },
            Route {
                from: "draft",
                to: "waits_for_approval",
                points: LINE,
            },
        ];
    });
    assert!(
        found.iter().any(|fault| fault.contains("run on one line")),
        "{found:?}"
    );
}
#[test]
fn an_arrow_on_a_slant_is_refused() {
    let found = changed(|layout| layout.routes = &[]);
    assert!(
        found.contains(&"the arrow fixing to your_call runs on a slant".to_string()),
        "{found:?}"
    );
}

#[test]
fn a_ticket_move_with_no_route_is_refused() {
    let bare = Layout {
        routes: &[],
        boxes: Part::Step.layout().boxes,
        groups: Part::Step.layout().groups,
        starts: Part::Step.layout().starts,
        sides: Part::Step.layout().sides,
        lands: Part::Step.layout().lands,
        says: Part::Step.layout().says,
        view: Part::Step.layout().view,
    };
    let found = faults("step", &bare);
    assert!(
        found.contains(&"the arrow stopped to read runs on a slant".to_string()),
        "{found:?}"
    );
}
