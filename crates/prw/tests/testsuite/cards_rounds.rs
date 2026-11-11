//! The review map's Reviewing now row lists its rounds: each pass, when it began, what kind it was and how it ended.
use crate::common;

use common::ghworld::{answer, node, world_for};
use common::server::Server;
use common::World;
use serde_json::json;

const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";
const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

fn github(w: &World) {
    let prs = [(301, node(301, "ann", "Fix a thing", json!({})))];
    w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "301\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
        ]})
        .to_string(),
    );
}

fn review(w: &World, words: &[&str]) {
    let run = w.run(&[("PR_WATCH_BACKGROUND", "s1")], "", words);
    assert_eq!(run.code, 0, "{}{}", run.out, run.err);
}

#[test]
fn the_review_map_lists_the_rounds_of_its_reviewing_now_row() {
    let w = World::new(CONFIG);
    github(&w);
    assert_eq!(w.run(&[], "", &["check", "--once"]).code, 0);
    for _ in 0..1 {
        review(&w, &["review", "start-pass", "orders", "301"]);
        review(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "none",
            ],
        );
    }
    let server = Server::start(&w.s, &[]);
    let map = server.api("GET", "/api/map/review?repo=orders&number=301", &json!({}));
    assert_eq!(map.code, 200, "{}", map.body);
    let map = map.json();
    let rows = map["done"].as_array().unwrap();
    let row = |state: &str| {
        rows.iter()
            .find(|one| one["state"] == state)
            .unwrap()
            .clone()
    };
    assert_eq!(row("Queued")["rounds"], json!([]), "{map}");
    let rounds = row("Reviewing now")["rounds"].clone();
    assert_eq!(rounds.as_array().unwrap().len(), 1, "{map}");
    assert_eq!(rounds[0]["kind"], "review", "{rounds}");
    assert_eq!(rounds[0]["outcome"], "reviewed", "{rounds}");
    assert_eq!(rounds[0]["at"], row("Reviewing now")["first"], "{rounds}");
    server.stop();
}
