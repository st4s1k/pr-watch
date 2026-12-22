use std::sync::Arc;

use prw_core::notifier::KeptNotices;
use prw_errors::Report;
use prw_store::store;
use prw_types::{clock, fresh_dir};

use super::*;

struct World {
    state_dir: StateDir,
    watch: ConfigWatch,
    notices: KeptNotices,
}

impl World {
    fn new(name: &str) -> World {
        let state_dir = StateDir::new(fresh_dir(&format!("prw-configwatch-{name}")));
        let notices = KeptNotices::default();
        Report::notices_through(Arc::new(notices.clone()));
        let world = World {
            state_dir,
            watch: ConfigWatch::default(),
            notices,
        };
        world.write(r#"{"notifications": {"on": false}}"#);
        prw_core::config::Settings::of(&world.state_dir);
        world
    }

    fn write(&self, text: &str) {
        std::fs::write(self.state_dir.config(), text).unwrap();
    }

    fn look_at(&mut self, at: &str) -> usize {
        clock::fix(at);
        self.watch.look(&self.state_dir);
        self.notices.all().len()
    }

    fn open_records(&self) -> Vec<Record> {
        Record::list(&store::open(&self.state_dir.db()).unwrap(), false).unwrap()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.state_dir);
    }
}

#[test]
fn a_typo_is_told_with_notifications_off_and_again_only_as_still_failing() {
    let mut world = World::new("typo");
    world.write("{ oops");
    assert_eq!(world.look_at("2026-11-02T22:00:00Z"), 1);
    assert_eq!(world.look_at("2026-11-02T22:00:05Z"), 1);
    assert_eq!(world.look_at("2026-11-02T22:29:59Z"), 1);
    assert_eq!(world.open_records()[0].count, 1);
    assert_eq!(world.look_at("2026-11-02T22:30:00Z"), 2);
    assert!(world.notices.messages()[1].starts_with("Still failing since"));
}

#[test]
fn another_typo_and_a_list_stay_the_one_record_and_say_what_is_wrong_now() {
    let mut world = World::new("one-record");
    world.write("{ oops");
    world.look_at("2026-11-02T22:00:00Z");
    world.write("{\"a\": 1,");
    world.look_at("2026-11-02T22:00:05Z");
    world.write("[]");
    assert_eq!(world.look_at("2026-11-02T22:00:10Z"), 1);
    let open = world.open_records();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].message, "config.json is not a JSON object");
}

#[test]
fn a_record_left_open_by_the_last_run_closes_at_the_first_look_that_reads() {
    let mut world = World::new("last-run");
    world.write("{ oops");
    world.look_at("2026-11-02T22:00:00Z");
    world.write("{}");
    world.watch = ConfigWatch::default();
    world.look_at("2026-11-02T23:00:00Z");
    assert!(world.open_records().is_empty());
}

#[test]
fn shut_down_keeps_the_record_and_tells_it_at_the_next_look_after_power_on() {
    let mut world = World::new("shut-down");
    Power::of(&world.state_dir).set(false).unwrap();
    world.write("{ oops");
    assert_eq!(world.look_at("2026-11-02T22:00:00Z"), 0);
    assert_eq!(world.open_records().len(), 1);
    Power::of(&world.state_dir).set(true).unwrap();
    assert_eq!(world.look_at("2026-11-02T22:00:05Z"), 1);
}

#[test]
fn a_file_that_is_not_there_is_no_error() {
    let mut world = World::new("missing");
    std::fs::remove_file(world.state_dir.config()).unwrap();
    assert_eq!(world.look_at("2026-11-02T22:00:00Z"), 0);
    assert!(world.open_records().is_empty());
}
