//! The Stages pictures, end to end: `prw serve` with the fake gh draws a PR's and a ticket's step at the old
//! hand-placed places, and a teammate's PR shows its ten states, lit by the page's own classes.
use crate::common;

use common::reviewsworld::{check, github, CONFIG, T1, T1_5};
use common::World;
use serde_json::{json, Value};

use crate::common::reviewsworld::serve;

const ID: &str = "orders-201-review";

fn get(server: &common::server::Server, path: &str) -> common::server::Reply {
    server.api("GET", path, &json!({}))
}

/// A world where the pass of a teammate's PR (orders#201) began and ended.
fn ended_pass() -> World {
    // on Sonnet: an idle Opus review is told to go on first (reviews_goon.rs)
    let sonnet = CONFIG.replace(
        "\"auto_review\": {",
        "\"auto_review\": {\"models\": {\"full\": {\"model\": \"sonnet\"}},",
    );
    let w = World::new(&sonnet);
    github(&w);
    check(&w, T1);
    let idle = w.s.prw(&["event", ID, "idle"]);
    assert_eq!(idle.code, 0, "{}", idle.err);
    check(&w, T1_5);
    w
}

fn states(map: &Value, list: &str) -> Vec<String> {
    map[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["state"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_teammates_pr_shows_its_ten_states_never_the_prs_picture() {
    let w = ended_pass();
    let server = serve(&w, T1_5);
    let map = get(&server, "/api/map/review?repo=orders&number=201").json();
    let picture = get(&server, "/api/map/review/diagram").json();
    server.stop();
    // the page opens its review panel on `review`, and heads it with the repo, the number and the author
    assert_eq!(map["review"], "orders#201");
    assert_eq!(map["repo"], "orders");
    assert_eq!(map["number"], 201);
    assert_eq!(map["author"], "ann");
    // the pass was cut short (idle), so the PR waits for you again: the band and the map's Now are the same one
    assert_eq!(states(&map, "done"), ["Queued", "Reviewing now"]);
    assert_eq!(map["now"]["state"], "Your turn");
    assert_eq!(map["now"]["part"], "review");
    // the map is read from the card and the kept pass: the page prints no "Kept from" line
    assert_eq!(map["partial"], false);
    let svg = picture["svg"].as_str().unwrap();
    for state in [
        "Draft",
        "Queued",
        "Your turn",
        "Reviewing now",
        "Ready for your approval",
        "Author's turn",
        "Approved",
        "Reviewed, nothing open",
        "Not reviewed",
        "Merged",
        "Closed",
    ] {
        assert!(
            svg.contains(&format!(
                "data-state=\"review:{}\"",
                state.replace('\'', "&#x27;")
            )),
            "no box for {state}"
        );
    }
    assert!(!svg.contains("data-state=\"pr:"), "the PR's picture");
    assert!(picture["css"].as_str().unwrap().contains(".smap svg .b"));
}

#[test]
fn the_picture_is_served_by_part_with_no_colour_of_its_own() {
    let w = ended_pass();
    let server = serve(&w, T1_5);
    let pr = get(&server, "/api/map/diagram").json();
    let step = get(&server, "/api/map/diagram?part=step").json();
    let none = get(&server, "/api/map/diagram?part=review");
    server.stop();
    let (pr_svg, step_svg) = (pr["svg"].as_str().unwrap(), step["svg"].as_str().unwrap());
    // the PR's: the old hand-placed boxes, an arrow with its moves, and the OPEN frame
    assert!(pr_svg.contains(
        "data-state=\"pr:Waits for GitHub\" data-id=\"waits_for_github\"><rect x=\"780\" y=\"698\" width=\"180\" height=\"56\""
    ));
    assert!(pr_svg.contains("data-moves=\"Fixing&gt;Staged\""));
    assert!(pr_svg.contains(">OPEN</text>"));
    assert!(!pr_svg.contains("data-state=\"step:"));
    // a ticket's own steps, not the PR's
    assert!(step_svg.contains("data-state=\"step:Plan ready\""));
    assert!(step_svg.contains("data-state=\"step:Stopped\""));
    assert!(!step_svg.contains("data-state=\"pr:"));
    assert_eq!(none.code, 400, "a part with no picture");
    // no fill or stroke colour of its own: the page's variables colour every class
    for svg in [pr_svg, step_svg] {
        assert!(
            !svg.replace("url(#a)", "")
                .replace("&#x27;", "")
                .contains('#'),
            "a colour in the picture"
        );
        assert!(!svg.contains("<style"), "a style of its own");
    }
    for css in [pr["css"].as_str().unwrap(), step["css"].as_str().unwrap()] {
        assert!(css
            .contains(".smap svg .ses rect { fill: var(--accent-soft); stroke: var(--accent); }"));
        assert!(!css.contains('#'), "a colour in the rules");
    }
}
