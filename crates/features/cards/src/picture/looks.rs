//! The checks of `check.rs` run on the layouts, and on layouts made wrong on purpose.
use prw_core::table::{Registry, TableDef};

use super::arrows::moves;
use super::layout::{Layout, Pt, Route};
use super::{Map, PASS, PR, STEP};

fn registry() -> Registry {
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);
    prw_reviews::register(&mut reg);
    reg
}

fn faults(name: &str, layout: &Layout) -> Vec<String> {
    let table = kept(name);
    Map::from_config(name, name, &table, layout)
        .faults()
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn slanted(name: &str, layout: &Layout) -> Vec<String> {
    let table = kept(name);
    Map::from_config(name, name, &table, layout)
        .slanted()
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
    assert_eq!(faults("pr", &PR), Vec::<String>::new());
}

#[test]
fn no_arrow_of_the_prs_layout_runs_on_a_slant() {
    assert_eq!(slanted("pr", &PR), Vec::<String>::new());
}

#[test]
fn the_review_passs_layout_gets_nothing_wrong_and_nothing_slants() {
    assert_eq!(faults("pass", &PASS), Vec::<String>::new());
    assert_eq!(slanted("pass", &PASS), Vec::<String>::new());
    let table = kept("pass");
    let svg = Map::from_config("review", "A review's states", &table, &PASS).svg();
    // seven pairs of states and the start, each on its own line
    assert_eq!(svg.matches("<path class=\"e\"").count(), 8);
    assert!(svg.contains("data-state=\"review:Queued\""));
    assert!(svg.contains("data-moves=\"Running&gt;Ended\""));
    assert!(svg.contains("class=\"dot\""));
}

#[test]
fn the_review_pass_with_its_routes_gone_has_arrows_through_boxes_and_words_on_words() {
    let bare = Layout {
        routes: &[],
        boxes: PASS.boxes,
        groups: PASS.groups,
        starts: PASS.starts,
        sides: PASS.sides,
        lands: PASS.lands,
        says: PASS.says,
        view: PASS.view,
    };
    let found = faults("pass", &bare);
    assert!(
        found.iter().any(|f| f.contains("runs through")),
        "{found:?}"
    );
}

#[test]
fn the_tickets_layout_gets_nothing_wrong() {
    assert_eq!(faults("step", &STEP), Vec::<String>::new());
}

/// Where `bin/tickets/statelayout.py` placed each box of a PR (its states Rust has), as (id, x, y, w, h).
const OLD_PR_PLACES: [(&str, f64, f64, f64, f64); 16] = [
    ("in_review", 260.0, 698.0, 180.0, 56.0),
    ("fixing", 520.0, 691.0, 180.0, 70.0),
    ("waits_for_github", 780.0, 698.0, 180.0, 56.0),
    ("pushing", 260.0, 848.0, 180.0, 56.0),
    ("staged", 520.0, 848.0, 180.0, 56.0),
    ("your_call", 780.0, 848.0, 180.0, 56.0),
    ("behind_main", 260.0, 998.0, 180.0, 70.0),
    ("conflicts_with_main", 520.0, 998.0, 180.0, 70.0),
    ("check_failing", 780.0, 998.0, 180.0, 70.0),
    ("draft", 20.0, 691.0, 180.0, 70.0),
    ("held", 20.0, 841.0, 180.0, 70.0),
    ("reworking", 20.0, 991.0, 180.0, 70.0),
    ("closed", 20.0, 1221.0, 180.0, 70.0),
    ("merge_refused", 520.0, 1111.0, 180.0, 70.0),
    ("merging", 780.0, 1111.0, 180.0, 70.0),
    ("merged", 780.0, 1218.0, 180.0, 70.0),
];

#[test]
fn the_prs_boxes_are_where_the_old_picture_had_them() {
    for (id, x, y, w, h) in OLD_PR_PLACES {
        assert_eq!(PR.rect_of(id), Some((x, y, w, h)), "{id}");
    }
    assert_eq!(PR.boxes.len(), OLD_PR_PLACES.len());
}

#[test]
fn the_apps_picks_and_the_checks_closings_are_not_drawn() {
    let pr = kept("pr");
    let all = moves(&pr);
    let has = |from: &str, to: &str| all.iter().any(|(f, t, _)| *f == Some(from) && *t == to);
    assert!(
        has("waits_for_github", "merging"),
        "the way to Merged is drawn"
    );
    assert!(!has("in_review", "merging"), "a pick");
    assert!(!has("fixing", "merged"), "the check's move");
    assert!(pr
        .rows
        .iter()
        .any(|row| row.from == Some("fixing") && row.to == "merged" && !row.drawn));
}

/// The PR's layout with `change` made to a copy of it.
fn changed(change: impl FnOnce(&mut Layout)) -> Vec<String> {
    let mut layout = Layout {
        boxes: PR.boxes,
        groups: PR.groups,
        starts: PR.starts,
        routes: PR.routes,
        sides: PR.sides,
        lands: PR.lands,
        says: PR.says,
        view: PR.view,
    };
    change(&mut layout);
    faults("pr", &layout)
}

#[test]
fn a_state_with_no_box_and_the_moves_of_it_are_refused() {
    let found = changed(|layout| layout.boxes = &PR.boxes[1..]);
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
    const LINE: &[Pt] = &[(110.0, 691.0), (110.0, 634.0)];
    let found = changed(|layout| {
        layout.routes = &[
            Route {
                from: "draft",
                to: "in_review",
                points: LINE,
            },
            Route {
                from: "draft",
                to: "waits_for_github",
                points: LINE,
            },
        ]
    });
    assert!(
        found.iter().any(|fault| fault.contains("run on one line")),
        "{found:?}"
    );
}
#[test]
fn an_arrow_on_a_slant_is_refused() {
    let layout = Layout {
        routes: &[],
        boxes: PR.boxes,
        groups: PR.groups,
        starts: PR.starts,
        sides: PR.sides,
        lands: PR.lands,
        says: PR.says,
        view: PR.view,
    };
    let found = slanted("pr", &layout);
    assert!(
        found.contains(&"the arrow fixing to your_call runs on a slant".to_string()),
        "{found:?}"
    );
}
