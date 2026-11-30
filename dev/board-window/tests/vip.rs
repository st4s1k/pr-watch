#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::cmds::told::Told;
use prw_dev::queue::vip::Vip;
use prw_dev::queue::Queue;
use queueworld::*;
use serde_json::{json, Value};
use std::fs;

const AT: &str = "2026-10-27T14:05:09";

fn items(name: &str, lane: &str) -> World {
    let w = world(name);
    for (id, title) in [
        ("first-item", "First item."),
        ("second-item", "Second item."),
        ("second-other", "Second other."),
    ] {
        put(&w.q, "queued", lane, id, title, json!({}), false);
    }
    w
}

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

fn vip(q: &Queue, args: &[&str]) -> Told {
    Vip(q).on(&words(args), "you", AT)
}

fn unvip(q: &Queue, args: &[&str]) -> Told {
    Vip(q).off(&words(args))
}

fn marks(q: &Queue, file: &str) -> Vec<Value> {
    fs::read_to_string(q.tools.join("state").join(file))
        .map(|t| serde_json::from_str(&t).unwrap())
        .unwrap_or_default()
}

fn titles(q: &Queue) -> Vec<String> {
    marks(q, "vip-queue.json")
        .iter()
        .map(|m| m["title"].as_str().unwrap().to_string())
        .collect()
}

fn said(q: &Queue) -> Vec<String> {
    log(q).lines().map(|l| l[17..].to_string()).collect()
}

#[test]
fn marks_append_in_order_and_a_second_mark_is_one() {
    let w = items("vip-marks", "app");
    assert_eq!(vip(&w.q, &["queue", "Second", "item"]).code, 0);
    assert_eq!(vip(&w.q, &["queue", "first-item"]).code, 0);
    assert_eq!(
        marks(&w.q, "vip-queue.json")[0],
        json!({"item": "second-item", "title": "Second item.", "who": "you", "at": AT})
    );
    assert_eq!(titles(&w.q), ["Second item.", "First item."]);
    let text = fs::read_to_string(w.q.tools.join("state/vip-queue.json")).unwrap();
    assert!(
        text.ends_with("]\n") && text.lines().count() == 1,
        "one JSON line: {text}"
    );
    let again = vip(&w.q, &["queue", "Second item"]);
    assert_eq!(
        (again.code, again.out.as_str()),
        (0, "\"Second item.\" is already VIP\n")
    );
    assert_eq!(titles(&w.q), ["Second item.", "First item."]);
    assert_eq!(
        said(&w.q),
        ["VIP: Second item. (by you)", "VIP: First item. (by you)"]
    );
}

#[test]
fn the_line_says_first_or_after_the_older_queued_mark() {
    let w = items("vip-line", "app");
    assert_eq!(vip(&w.q, &["queue", "second-item"]).out, "the runner builds \"Second item.\" first, past Bugs; the gate and your Pause still hold it\n");
    assert_eq!(
        vip(&w.q, &["queue", "first-item"]).out,
        "the runner builds \"First item.\" after \"Second item.\" (VIP 2 of 2), past Bugs; the gate and your Pause still hold it\n"
    );
    let gone = items("vip-line-gone", "app");
    fs::write(
        gone.q.tools.join("state/vip-queue.json"),
        json!([{"item": "gone", "title": "Gone.", "who": "you", "at": "x"}]).to_string(),
    )
    .unwrap();
    let told = vip(&gone.q, &["queue", "first-item"]);
    assert!(
        told.out.contains(" builds \"First item.\" first,"),
        "{}",
        told.out
    );
}

#[test]
fn a_lane_line_has_its_tag_and_tests_is_testfix() {
    let w = items("vip-tags", "bugs");
    for lane in ["tests", "tools"] {
        put(
            &w.q,
            "queued",
            lane,
            &format!("{lane}-first"),
            "First item.",
            json!({}),
            false,
        );
    }
    assert_eq!(vip(&w.q, &["bugs", "second-other"]).code, 0);
    assert_eq!(vip(&w.q, &["tests", "first"]).code, 0);
    assert_eq!(vip(&w.q, &["tools", "first"]).code, 0);
    assert_eq!(
        said(&w.q),
        [
            "[bugs] VIP: Second other. (by you)",
            "[testfix] VIP: First item. (by you)",
            "[tools] VIP: First item. (by you)"
        ]
    );
    for file in ["vip-bugs.json", "vip-testfix.json", "vip-tools.json"] {
        assert_eq!(marks(&w.q, file).len(), 1, "{file}");
    }
    fs::write(w.q.tools.join("state/.lane-ids"), "1\n").unwrap();
    assert_eq!(
        unvip(&w.q, &["tests", "first"]).code,
        2,
        "the mark under the old name is not read"
    );
    assert_eq!(vip(&w.q, &["tests", "first"]).code, 0);
    assert_eq!(marks(&w.q, "vip-tests.json").len(), 1);
}

#[test]
fn no_item_two_hits_or_a_wrong_lane_write_nothing() {
    let w = items("vip-refused", "app");
    let none = vip(&w.q, &["queue", "Nothing here"]);
    assert_eq!(
        (none.code, none.out.as_str()),
        (2, "no item called \"Nothing here\" in the runner's queue\n")
    );
    let two = vip(&w.q, &["queue", "Second"]);
    assert_eq!(
        (two.code, two.out.as_str()),
        (
            2,
            "more than one item starts \"Second\": second-item, second-other\n"
        )
    );
    let lane = vip(&w.q, &["nope", "First"]);
    assert_eq!(
        (lane.code, lane.out.as_str()),
        (
            2,
            "no build loop nope: queue, bugs, testfix, tools, refactor\n"
        )
    );
    let off = unvip(&w.q, &["queue", "First"]);
    assert_eq!(
        (off.code, off.out.as_str()),
        (2, "\"First item.\" is not VIP\n")
    );
    let short = vip(&w.q, &["queue"]);
    assert_eq!((short.code, short.err.as_str()), (2, "usage: prw-dev run vip <queue|bugs|testfix|tools|refactor> <item name or title start>\n"));
    assert_eq!(
        unvip(&w.q, &[]).err,
        "usage: prw-dev run unvip <queue|bugs|testfix|tools|refactor> <item name or title start>\n"
    );
    assert!(!w.q.tools.join("state/vip-queue.json").exists());
    assert_eq!(log(&w.q), "");
    fs::create_dir(w.q.tools.join("state/vip-queue.json")).unwrap();
    let failed = vip(&w.q, &["queue", "first-item"]);
    assert_eq!(
        (failed.code, failed.out.as_str(), log(&w.q).as_str()),
        (1, "", ""),
        "{}",
        failed.err
    );
}

#[test]
fn unvip_takes_one_mark_and_the_file_goes_with_the_last() {
    let w = items("vip-unvip", "app");
    vip(&w.q, &["queue", "first-item"]);
    vip(&w.q, &["features", "second-item"]);
    fs::write(w.q.tools.join("state/queue.log"), "").unwrap();
    let off = unvip(&w.q, &["queue", "Second item"]);
    assert_eq!(
        (off.code, off.out.as_str()),
        (0, "\"Second item.\" is no longer VIP\n")
    );
    assert_eq!(titles(&w.q), ["First item."]);
    assert_eq!(said(&w.q), ["un-VIP: Second item. (by you)"]);
    assert_eq!(unvip(&w.q, &["queue", "Second item"]).code, 2);
    assert_eq!(unvip(&w.q, &["app", "First item"]).code, 0);
    assert!(!w.q.tools.join("state/vip-queue.json").exists());
}

#[test]
fn a_mark_names_who_made_it() {
    let w = items("vip-who", "app");
    let told = Vip(&w.q).on(&words(&["queue", "first-item"]), "the release", AT);
    assert_eq!(told.code, 0);
    assert_eq!(marks(&w.q, "vip-queue.json")[0]["who"], "the release");
    assert_eq!(said(&w.q), ["VIP: First item. (by the release)"]);
}

#[test]
fn a_fold_keeps_its_parts_mark_in_place() {
    let w = items("vip-fold", "app");
    assert_eq!(vip(&w.q, &["queue", "first-item"]).code, 0);
    assert_eq!(vip(&w.q, &["queue", "second-item"]).code, 0);
    assert_eq!(vip(&w.q, &["queue", "second-other"]).code, 0);
    let id =
        w.q.fold("app", "S", "Folded.", &["second-item", "second-other"])
            .expect("fold");
    assert_eq!(titles(&w.q), ["First item.", "Folded."]);
    assert_eq!(marks(&w.q, "vip-queue.json")[1]["item"], id.as_str());
}

fn marked(w: &World) {
    for id in ["first-item", "second-item", "second-other"] {
        assert_eq!(vip(&w.q, &["queue", id]).code, 0);
    }
    fs::write(w.q.tools.join("state/queue.log"), "").unwrap();
}

fn shift(q: &Queue, args: &[&str]) -> Told {
    Vip(q).shift(&words(args))
}

#[test]
fn vip_move_swaps_the_item_with_its_neighbour_and_logs_one_line() {
    let w = items("vip-move", "app");
    marked(&w);
    let up = shift(&w.q, &["queue", "second-other", "up"]);
    assert_eq!(
        (up.code, up.out.as_str()),
        (0, "\"Second other.\" is now VIP 2 of 3\n")
    );
    assert_eq!(
        titles(&w.q),
        ["First item.", "Second other.", "Second item."]
    );
    let down = shift(&w.q, &["queue", "First item", "down"]);
    assert_eq!(
        (down.code, down.out.as_str()),
        (0, "\"First item.\" is now VIP 2 of 3\n")
    );
    assert_eq!(
        titles(&w.q),
        ["Second other.", "First item.", "Second item."]
    );
    assert_eq!(
        said(&w.q),
        [
            "VIP moved up: Second other. (by you)",
            "VIP moved down: First item. (by you)"
        ]
    );
}

#[test]
fn vip_move_refuses_a_first_up_a_last_down_and_an_item_not_vip() {
    let w = items("vip-move-refused", "app");
    vip(&w.q, &["queue", "first-item"]);
    vip(&w.q, &["queue", "second-item"]);
    fs::write(w.q.tools.join("state/queue.log"), "").unwrap();
    let first = shift(&w.q, &["queue", "first-item", "up"]);
    assert_eq!(
        (first.code, first.out.as_str()),
        (2, "\"First item.\" is already first\n")
    );
    let last = shift(&w.q, &["queue", "second-item", "down"]);
    assert_eq!(
        (last.code, last.out.as_str()),
        (2, "\"Second item.\" is already last\n")
    );
    let not = shift(&w.q, &["queue", "second-other", "up"]);
    assert_eq!(
        (not.code, not.out.as_str()),
        (2, "\"Second other.\" is not VIP\n")
    );
    let way = shift(&w.q, &["queue", "first-item", "sideways"]);
    assert_eq!((way.code, way.err.as_str()), (2, "usage: prw-dev run vip-move <queue|bugs|testfix|tools|refactor> <item name or title start> up|down\n"));
    assert_eq!(titles(&w.q), ["First item.", "Second item."]);
    assert_eq!(log(&w.q), "");
}

#[test]
fn vip_move_steps_over_a_mark_whose_item_left_the_queue() {
    let w = items("vip-move-gone", "app");
    fs::write(
        w.q.tools.join("state/vip-queue.json"),
        json!([
            {"item": "first-item", "title": "First item.", "who": "you", "at": AT},
            {"item": "gone", "title": "Gone.", "who": "you", "at": AT},
            {"item": "second-item", "title": "Second item.", "who": "you", "at": AT}
        ])
        .to_string(),
    )
    .unwrap();
    assert_eq!(shift(&w.q, &["queue", "second-item", "up"]).code, 0);
    assert_eq!(titles(&w.q), ["Second item.", "Gone.", "First item."]);
}

#[test]
fn a_fold_of_a_vip_item_keeps_the_new_item_vip_on_the_board() {
    let w = items("vip-fold-board", "app");
    assert_eq!(vip(&w.q, &["queue", "second-item"]).code, 0);
    let id =
        w.q.fold("app", "S", "Folded.", &["second-item", "second-other"])
            .expect("fold");
    let found =
        prw_dev::reader::vipneeds::lifted(&mut prw_dev::reader::Kept::default(), &w.q.tools);
    assert_eq!(found, [id]);
}
