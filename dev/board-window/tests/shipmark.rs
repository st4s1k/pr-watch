// An item leaves the queue when a doctor's push lands it (src/ship/mark.rs, the twin of markShipped, recordOf and markPushedIn in
// runner/ts/shipmark.ts): by the title its build recorded, else by the commit's subject, in the queue folder that has it; a mark
// that fails is said and kept in the record. They were in runner/ts/tests/shipmark.test.mjs. The last two are new: the parts left
// by an item's words, and the real world's mark of a part on a made-up clone with a bare origin.
#[path = "common/queueworld.rs"]
mod queueworld;
#[path = "common/shipkit.rs"]
mod shipkit;
use prw_dev::ship::mark::{mark_pushed_in, Flight};
use prw_dev::ship::world::{more_parts, not_last_part, Real};
use prw_dev::ship::{Lane, World};
use serde_json::json;
use shipkit::{kit, Kit};
use std::fs;

const BUILT: &str = "built00aaa";
const SUBJECT: &str = "First item. What it does."; // the kit's commit subject
const FOLDERS: [&str; 5] = ["app", "bugs", "tests", "tools", "refactor"];

/// The feature queue's record: that item in flight for the built commit
fn in_flight(title: &str) -> Vec<(String, Flight)> {
    vec![("app".to_string(), Flight { titles: vec![title.to_string()], sha: BUILT.into(), subject: SUBJECT.into(), pushed: false })]
}

/// A kit with that record, after the feature runner's push of `sha` was marked
fn marked(flights: Vec<(String, Flight)>, sha: &str, change: impl FnOnce(&mut Kit)) -> Kit {
    let mut w = kit();
    w.flights = flights;
    change(&mut w);
    mark_pushed_in(&mut w, "app", &FOLDERS, sha);
    w
}

#[test]
fn a_push_marks_the_recorded_item_though_the_subject_differs() {
    let w = marked(in_flight("Second item."), BUILT, |_| {});
    assert_eq!(w.steps_of("done"), ["done app Second item. built00aaa"]);
    assert!(w.flights.is_empty(), "{:?}", w.flights);
}

#[test]
fn no_record_marks_by_the_subject() {
    let w = marked(vec![], BUILT, |_| {});
    assert_eq!(w.steps, ["done app First item. What it does. built00aaa"]); // and no record is written
}

#[test]
fn a_record_of_another_commit_stays() {
    let w = marked(in_flight("Next item."), "doctor00", |w| w.subject = "Doctor fix.".into());
    assert_eq!(w.steps, ["done app Doctor fix. doctor00"]);
    assert_eq!(w.flights, in_flight("Next item."));
}

#[test]
fn a_bugs_item_is_marked_in_bugs_not_app() {
    let w = marked(vec![], BUILT, |w| w.queued = vec![("bugs".into(), SUBJECT.into())]); // the feature queue has no such item
    assert_eq!(w.steps_of("done"), ["done bugs First item. What it does. built00aaa"]);
}

#[test]
fn a_mark_that_fails_is_said_and_kept_in_the_record() {
    let w = marked(in_flight("First item."), "moved00bbb", |w| w.done_whys = vec!["the queue branch did not push".into()]); // a replay: the same subject
    assert_eq!(w.said, ["  could not mark First item. done: the queue branch did not push"]);
    let kept = Flight { titles: vec!["First item.".into()], sha: "moved00bbb".into(), subject: SUBJECT.into(), pushed: true };
    assert_eq!(w.flights, [("app".to_string(), kept.clone())]); // the next ship tries it again
    let line = r#"{"titles":["First item."],"sha":"moved00bbb","subject":"First item. What it does.","pushed":true}"#;
    assert_eq!(serde_json::to_string(&kept).unwrap(), line); // node's key order: both read the file
}

#[test]
fn parts_left_are_counted_from_the_items_words() {
    assert!(more_parts("Built in 3 parts: a, b, c.\nPart 1 built 2026-11-07.\nPart 2, first slice built.\n"));
    assert!(!more_parts("Built in 2 parts.\nPart 1 built.\nPart 2, second slice built.\n"));
    assert!(!more_parts("Part 1 built.\n")); // no "Built in" line: the mark stays to the last part
    assert!(more_parts("Built in 2 parts.\nParts are built one by one.\n")); // no part named: none built
    assert!(!not_last_part("Built in 3 parts.\nPart 1 built.\nPart 2 built.\n")); // one left: a build with no part text was the last
    assert!(not_last_part("Built in 3 parts.\nPart 1 built.\n"));
    assert!(!not_last_part("Words only.\n"));
    assert!(!more_parts("Tests: an item \"Built in 3 parts\" with two lines is done.\n")); // a quoted one is talk about parts, not the item's own line
    assert!(not_last_part("He asked for \"Built in 9 parts\". Built in 3 parts.\nPart 1 built.\n")); // the item's own line still counts
}

#[test]
fn the_real_mark_of_a_part_puts_its_new_words_in_and_the_item_stays_queued() {
    let queueworld::World { tmp: _tmp, origin: _origin, clone: _clone, q } = queueworld::ready("mark-part");
    queueworld::put(&q, "queued", "tools", "big", "Big item.", json!({}), false);
    fs::write(q.root.join("items/big.md"), "Words.\nBuilt in 2 parts.\n").unwrap();
    assert!(q.save("added"));
    let part = q.tools.join("state/items/tools-big-item.item");
    let mut w = Real::on(q, Lane::of("tools", "", "", ""));

    assert_eq!(w.queue_done("tools", "Big item", "abcdef0123"), ""); // a part with no new text: nothing more to try
    assert_eq!(w.said, ["  'Big item' has parts left and its build wrote no part text: it stays queued"]);
    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"]);

    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(&part, "**Big item.** *(S · bug)* Words.\nBuilt in 2 parts.\nPart 1 built.\n").unwrap();
    assert_eq!(w.queue_done("tools", "Big item", "abcdef0123"), "");
    assert_eq!(fs::read_to_string(w.q.root.join("items/big.md")).unwrap(), "Words.\nBuilt in 2 parts.\nPart 1 built.\n");
    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"], "a part's new words never mark the item done");
    assert!(!part.exists(), "the part text is used once");

    assert_eq!(w.queue_done("tools", "No such item.", "abcdef0123"), "");
    assert_eq!(w.said.last().unwrap(), "  could not mark No such item. done: no queued item has that title");
    assert!(!w.queued_as("tools", "Big") && w.queued_as("tools", "Big item"), "the whole title only, its full stop or not");

    assert_eq!(w.queue_done("tools", "Big item", "abcdef0123"), ""); // one part left and no new text: the last part, done
    assert!(queueworld::files(&w.q, "tools").is_empty(), "the last part closes its item");
}
