use crate::common;
use common::{click, drawn_from, fold, quiet, released, tests_job, World, H, WIDE};
use egui_kittest::kittest::Queryable;
use prw_dev::reader::releases::{Made, Release};
use prw_dev::reader::testsjob::Outcome;
use prw_dev::Board;
use serde_json::Value;

fn release(tag: &str, minutes: i64, when: &str) -> Release {
    static START: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let at = START.get_or_init(|| jiff::Timestamp::now().as_second()) - minutes * 60;
    Release {
        made: Made::PrWatch,
        tag: tag.into(),
        at,
        when: when.into(),
        titles: vec![],
        sha: String::new(),
    }
}

fn four(when: &str) -> Value {
    let mut r = quiet();
    tests_job(&mut r, |j| {
        j.result = Some(Outcome::Failed);
        j.tag = "v1.0.0".into();
        j.ended = Some(1_000);
    });
    common::item(&mut r, "tools", |f| {
        f.item = "A big build".into();
        f.units = Some(9.0);
        f.usual = Some(3.0);
    });
    released(&mut r, |x| {
        x.rows = vec![release("v1.0.0", 2, when), release("v0.9.0", 3, when)];
    });
    r
}

fn window(w: &World, read: Value) -> H {
    let mut b = Board::new(read);
    b.keep_seen(w.path());
    drawn_from(b, WIDE)
}

#[test]
fn marks_seen_survive_a_new_board() {
    let w = World::new("seen-all");
    let mut h = window(&w, four("today 05:47"));
    fold(&mut h, "Notifications");
    click(&mut h, "Mark all seen", 0);
    assert!(h.query_by_label("fold Notifications").is_none());
    let h = window(&w, four("yesterday 05:47"));
    assert!(
        h.query_by_label("fold Notifications").is_none(),
        "a restart brought the seen notes back"
    );
}

#[test]
fn a_press_failing_again_shows_again() {
    let w = World::new("seen-again");
    let mut b = Board::new(quiet());
    b.keep_seen(w.path());
    b.fail("Pause all failed: it broke", 1_000);
    let mut h = drawn_from(b, WIDE);
    fold(&mut h, "Notifications");
    click(&mut h, "Mark all seen", 0);
    assert!(h.query_by_label("fold Notifications").is_none());
    h.state_mut().fail("Pause all failed: it broke", 4_000);
    common::settle(&mut h);
    assert_eq!(
        h.query_all_by_label("Pause all failed: it broke").count(),
        1
    );
    assert_eq!(
        h.query_all_by_label("Dismiss").count(),
        1,
        "the head says 1 new"
    );
}

#[test]
fn a_dismissed_note_stays_hidden_after_a_restart() {
    let w = World::new("seen-one");
    let mut h = window(&w, four("today 05:47"));
    fold(&mut h, "Notifications");
    click(&mut h, "Dismiss", 0);
    let mut h = window(&w, four("today 05:47"));
    fold(&mut h, "Notifications");
    assert_eq!(
        h.query_all_by_label("Dismiss").count(),
        3,
        "the head says 3 new"
    );
    assert!(h
        .query_by_label("The tests job failed on v1.0.0: 0 tests")
        .is_none());
}

#[test]
fn the_file_keeps_the_newest_1000() {
    let w = World::new("seen-1000");
    let shipped = release("v1.0.0", 2, "today 05:47");
    let key = format!("release:v1.0.0:{}", shipped.at);
    let mut keys: Vec<String> = vec![key.clone()];
    keys.extend((1..1000).map(|i| format!("filler:{i}")));
    std::fs::write(
        w.path().join("state/.board-seen.json"),
        serde_json::json!(keys).to_string(),
    )
    .unwrap();
    let mut r = quiet();
    released(&mut r, |x| x.rows = vec![shipped]);
    let mut b = Board::new(r);
    b.keep_seen(w.path());
    b.fail("Pause all failed: it broke", 1_000);
    let mut h = drawn_from(b, WIDE);
    fold(&mut h, "Notifications");
    assert!(
        h.query_by_label("Released v1.0.0 at today 05:47").is_none(),
        "kept, so hidden"
    );
    click(&mut h, "Dismiss", 0);
    let kept: Vec<String> = serde_json::from_str(
        &std::fs::read_to_string(w.path().join("state/.board-seen.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(kept.len(), 1000);
    assert!(!kept.contains(&key));
    h.state_mut().snap = std::sync::Arc::new((*h.state().snap).clone());
    common::settle(&mut h);
    h.get_by_label("Released v1.0.0 at today 05:47");
}

#[test]
fn a_mark_replaces_the_seen_file_whole() {
    let w = World::new("seen-whole");
    let file = w.path().join("state/.board-seen.json");
    prw_dev::seen::Seen::read(w.path()).mark(["one".to_string()]);
    let old = w.path().join("state/second-name");
    std::fs::hard_link(&file, &old).unwrap();
    prw_dev::seen::Seen::read(w.path()).mark(["two".to_string()]);
    assert_eq!(std::fs::read_to_string(&old).unwrap(), r#"["one"]"#);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), r#"["one","two"]"#);
}
