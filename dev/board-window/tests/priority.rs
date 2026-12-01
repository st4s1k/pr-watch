use crate::common::Tools;
use crate::queueworld::{git, put, queue_of, ready, World};
use prw_dev::loops::lanequeue::LaneQueue;
use prw_dev::reader::items::{check, Item, Priority};
use prw_dev::reader::priorityneeds::{lift, Lifter};
use prw_dev::reader::Kept;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use serde_json::{json, Value};
use std::fs;

fn read(w: &World, rel: &str) -> Item {
    w.q.pairs.read(rel).unwrap()
}

fn queued(w: &World, id: &str, extra: Value) {
    let title = format!("{id}.");
    put(&w.q, "queued", "tools", id, &title, extra, false);
}

fn order(w: &World) -> Vec<String> {
    let ship = Ship::on(queue_of(&w.clone), Lane::of("tools", "", "", ""));
    let lane = LaneQueue(&ship);
    let mut kept = Kept::default();
    let free = lane.buildable(&mut kept);
    lane.ordered(&mut kept, &free)
        .into_iter()
        .map(|pick| pick.name.trim_end_matches(".json").to_string())
        .collect()
}

#[test]
fn an_item_with_no_priority_reads_as_medium() {
    let item = check(
        r#"{"id":"y","title":"Y.","size":"S","kind":"bug","lane":"tools","content":["items/y.md"]}"#,
        "tools/y.json",
        "tools",
    )
    .unwrap();
    assert_eq!((item.priority(), item.priority), (Priority::Medium, None));
}

#[test]
fn a_priority_reads_back_unchanged_after_a_rewrite() {
    let w = ready("priority-rewrite");
    queued(
        &w,
        "a",
        json!({"priority": "low", "priority_by": "maintainer"}),
    );
    assert!(w.q.branch.save("added"));
    w.q.park("tools", "a", "a question").unwrap();
    w.q.unpark("tools", "a", "answered").unwrap();
    let kept = read(&w, "tools/a.json");
    assert_eq!(
        (kept.priority, kept.priority_by.as_deref()),
        (Some(Priority::Low), Some("maintainer"))
    );
}

#[test]
fn a_lane_builds_high_then_medium_then_low() {
    let w = ready("priority-order");
    queued(&w, "a-low", json!({"priority": "low"}));
    queued(&w, "b-medium", json!({}));
    queued(&w, "c-high", json!({"priority": "high"}));
    assert_eq!(order(&w), ["c-high", "b-medium", "a-low"]);
}

#[test]
fn two_high_items_build_in_queue_order() {
    let w = ready("priority-two-high");
    let high = |at: &str| json!({"priority": "high", "queued": at});
    queued(&w, "a-later", high("2026-11-08 12:00"));
    queued(&w, "b-earlier", high("2026-11-08 10:00"));
    queued(&w, "c-medium", json!({"queued": "2026-11-08 09:00"}));
    assert_eq!(order(&w), ["b-earlier", "a-later", "c-medium"]);
}

#[test]
fn a_vip_mark_file_and_a_vip_field_read_as_high_once() {
    let w = ready("priority-convert");
    queued(&w, "marked", json!({}));
    queued(&w, "field", json!({"vip": true}));
    queued(&w, "plain", json!({}));
    assert!(w.q.branch.save("added"));
    let file = w.q.tools.join("state/vip-tools.json");
    fs::write(
        &file,
        json!([{"item": "marked", "title": "marked.", "who": "you", "at": ""}]).to_string(),
    )
    .unwrap();
    Priority::convert(&w.q).unwrap();
    let marked = read(&w, "tools/marked.json");
    assert_eq!(
        (marked.priority, marked.priority_by.as_deref()),
        (Some(Priority::High), Some("maintainer"))
    );
    assert_eq!(read(&w, "tools/field.json").priority(), Priority::High);
    assert_eq!(read(&w, "tools/plain.json").priority, None);
    assert!(!file.exists(), "the mark file is gone");
    let head = git(&w.q.pairs.root, &["rev-parse", "HEAD"]);
    Priority::convert(&w.q).unwrap();
    assert_eq!(git(&w.q.pairs.root, &["rev-parse", "HEAD"]), head);
    assert_eq!(git(&w.q.pairs.root, &["status", "--porcelain"]), "");
}

#[test]
fn a_high_item_lifts_its_need_unwritten_and_unmarking_sends_it_back() {
    let t = Tools::new("priority-needs");
    t.item("app", "a", json!({"needs": ["b"]}));
    t.item("app", "b", json!({"needs": ["c"]}));
    t.item("app", "c", json!({}));
    t.item("app", "x", json!({}));
    t.item("tools", "d", json!({}));
    t.item("app", "e", json!({"needs": ["d"]}));
    let lifted = |t: &Tools| -> Vec<(String, Priority, Option<Lifter>)> {
        lift(&mut Kept::default(), t.path())
            .into_iter()
            .map(|l| (l.id, l.level, l.by))
            .collect()
    };
    let by = |id: &str| {
        Some(Lifter {
            lane: "queue".into(),
            title: format!("Title of {id}"),
        })
    };
    let before = fs::read_to_string(t.path().join("queue/app/c.json")).unwrap();
    t.priority("app", "a", "high");
    assert_eq!(
        lifted(&t),
        [
            ("c".to_string(), Priority::High, by("a")),
            ("b".to_string(), Priority::High, by("a")),
            ("a".to_string(), Priority::High, None),
        ]
    );
    assert_eq!(
        fs::read_to_string(t.path().join("queue/app/c.json")).unwrap(),
        before,
        "the lift is never written"
    );
    t.priority("app", "e", "urgent");
    t.priority("app", "c", "high");
    assert_eq!(
        lifted(&t)[..3],
        [
            ("d".to_string(), Priority::Urgent, by("e")),
            ("e".to_string(), Priority::Urgent, None),
            ("c".to_string(), Priority::High, None),
        ],
        "the urgent ones are walked first; a high item needs no lifter"
    );
    for id in ["a", "c", "e"] {
        t.priority("app", id, "medium");
    }
    assert_eq!(lifted(&t), []);
}

#[test]
fn a_session_finds_its_urgent_item_by_title() {
    let w = ready("priority-urgent-title");
    queued(&w, "now", json!({"priority": "urgent"}));
    queued(&w, "soon", json!({"priority": "high"}));
    let ship = Ship::on(queue_of(&w.clone), Lane::of("tools", "", "", ""));
    let lane = LaneQueue(&ship);
    assert!(lane.is_urgent("now."));
    assert!(lane.is_urgent("now"));
    assert!(!lane.is_urgent("soon.") && !lane.is_urgent(""));
}
