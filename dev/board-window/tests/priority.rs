use crate::common::Tools;
use crate::queueworld::{git, log, put, queue_of, ready, World};
use prw_dev::cmds::told::Told;
use prw_dev::loops::lanequeue::LaneQueue;
use prw_dev::queue::priority::{Priorities, Setter, ARGS};
use prw_dev::queue::Queue;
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
    Priorities::of(&w.q).convert().unwrap();
    let marked = read(&w, "tools/marked.json");
    assert_eq!(
        (marked.priority, marked.priority_by.as_deref()),
        (Some(Priority::High), Some("maintainer"))
    );
    assert_eq!(read(&w, "tools/field.json").priority(), Priority::High);
    assert_eq!(read(&w, "tools/plain.json").priority, None);
    assert!(!file.exists(), "the mark file is gone");
    let head = git(&w.q.pairs.root, &["rev-parse", "HEAD"]);
    Priorities::of(&w.q).convert().unwrap();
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

fn items(name: &str, lane: &str) -> World {
    let w = ready(name);
    for (id, title) in [
        ("first-item", "First item."),
        ("second-item", "Second item."),
        ("second-other", "Second other."),
    ] {
        put(&w.q, "queued", lane, id, title, json!({}), true);
    }
    w
}

fn set(q: &Queue, args: &[&str], setter: &Setter) -> Told {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    Priorities::of(q).set(&args, setter)
}

fn agent(name: &str) -> Setter {
    Setter::Agent(name.to_string())
}

fn said(q: &Queue) -> Vec<String> {
    log(q)
        .lines()
        .filter(|line| line.contains("priority "))
        .map(|line| line[17..].to_string())
        .collect()
}

#[test]
fn the_groom_the_watchdog_and_queue_add_cannot_set_urgent() {
    let w = items("priority-urgent", "app");
    let before = read(&w, "app/first-item.json");
    for name in ["groom", "watchdog", "queue-add", "hand"] {
        let told = set(&w.q, &["queue", "first-item", "urgent"], &agent(name));
        assert_eq!(
            (told.code, told.out.as_str()),
            (2, "only the maintainer sets urgent\n"),
            "{name}"
        );
    }
    let kept = read(&w, "app/first-item.json");
    assert_eq!((kept.priority, kept.priority_by), (before.priority, None));
    let yours = set(
        &w.q,
        &["queue", "First", "item", "urgent"],
        &Setter::Maintainer,
    );
    assert_eq!(yours.code, 0, "{yours:?}");
    assert_eq!(
        read(&w, "app/first-item.json").priority,
        Some(Priority::Urgent)
    );
}

#[test]
fn the_groom_does_not_change_a_maintainers_priority_but_changes_its_own() {
    let w = items("priority-yours", "app");
    let lane = ["queue", "first-item"];
    let with = |level: &'static str| [lane[0], lane[1], level];
    assert_eq!(set(&w.q, &with("high"), &agent("groom")).code, 0);
    assert_eq!(set(&w.q, &with("low"), &agent("groom")).code, 0);
    assert_eq!(set(&w.q, &with("low"), &Setter::Maintainer).code, 0);
    let refused = set(&w.q, &with("high"), &agent("groom"));
    assert_eq!(
        (refused.code, refused.out.as_str()),
        (2, "\"First item.\" keeps the maintainer's priority\n")
    );
    let kept = read(&w, "app/first-item.json");
    assert_eq!(
        (kept.priority, kept.priority_by.as_deref()),
        (Some(Priority::Low), Some("maintainer"))
    );
    assert_eq!(
        said(&w.q),
        [
            "priority high: First item. (by groom)",
            "priority low: First item. (by groom)",
            "priority low: First item. (by maintainer)"
        ]
    );
    let again = set(&w.q, &with("low"), &Setter::Maintainer);
    assert_eq!(
        (again.code, again.out.as_str()),
        (0, "\"First item.\" is already low\n")
    );
    assert_eq!(git(&w.q.pairs.root, &["status", "--porcelain"]), "");
}

#[test]
fn maintainer_groom_hands_a_non_urgent_priority_back_and_groom_can_change_it() {
    let w = items("priority-hand-back", "app");
    assert_eq!(
        set(&w.q, &["queue", "first-item", "high"], &Setter::Maintainer).code,
        0
    );
    let back = set(&w.q, &["queue", "first-item", "groom"], &Setter::Maintainer);
    assert_eq!(back.code, 0, "{back:?}");
    let kept = read(&w, "app/first-item.json");
    assert_eq!(
        (kept.priority, kept.priority_by.as_deref()),
        (Some(Priority::High), Some("groom"))
    );
    assert_eq!(
        said(&w.q),
        [
            "priority high: First item. (by maintainer)",
            "priority groom: First item. (by maintainer)"
        ]
    );
    assert_eq!(git(&w.q.pairs.root, &["status", "--porcelain"]), "");
    let lowered = set(&w.q, &["queue", "first-item", "low"], &agent("groom"));
    assert_eq!(lowered.code, 0, "{lowered:?}");
    assert_eq!(
        read(&w, "app/first-item.json").priority,
        Some(Priority::Low)
    );
    let urgent = set(&w.q, &["queue", "first-item", "urgent"], &agent("groom"));
    assert_eq!(urgent.code, 2, "{urgent:?}");
    assert_eq!(
        read(&w, "app/first-item.json").priority,
        Some(Priority::Low)
    );
}

#[test]
fn maintainer_groom_refuses_urgent_and_noops_when_groom_already_decides() {
    let w = items("priority-hand-back-guards", "app");
    let unset_before = fs::read_to_string(w.q.pairs.root.join("app/first-item.json")).unwrap();
    let noop_unset = set(&w.q, &["queue", "first-item", "groom"], &Setter::Maintainer);
    assert_eq!(noop_unset.code, 0, "{noop_unset:?}");
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("app/first-item.json")).unwrap(),
        unset_before
    );
    assert!(said(&w.q).is_empty(), "{:?}", said(&w.q));
    assert_eq!(
        set(&w.q, &["queue", "first-item", "high"], &agent("groom")).code,
        0
    );
    let groom_before = fs::read_to_string(w.q.pairs.root.join("app/first-item.json")).unwrap();
    let logs_before = said(&w.q);
    let noop_groom = set(&w.q, &["queue", "first-item", "groom"], &Setter::Maintainer);
    assert_eq!(noop_groom.code, 0, "{noop_groom:?}");
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("app/first-item.json")).unwrap(),
        groom_before
    );
    assert_eq!(said(&w.q), logs_before);
    assert_eq!(
        set(
            &w.q,
            &["queue", "second-item", "urgent"],
            &Setter::Maintainer
        )
        .code,
        0
    );
    let urgent_before = fs::read_to_string(w.q.pairs.root.join("app/second-item.json")).unwrap();
    let refused = set(
        &w.q,
        &["queue", "second-item", "groom"],
        &Setter::Maintainer,
    );
    assert_eq!(refused.code, 2, "{refused:?}");
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("app/second-item.json")).unwrap(),
        urgent_before
    );
}

#[test]
fn an_agent_cannot_hand_a_maintainers_priority_back_to_groom() {
    let w = items("priority-hand-back-agent", "app");
    assert_eq!(
        set(&w.q, &["queue", "first-item", "high"], &Setter::Maintainer).code,
        0
    );
    let refused = set(&w.q, &["queue", "first-item", "groom"], &agent("groom"));
    assert_eq!(refused.code, 2, "{refused:?}");
    let kept = read(&w, "app/first-item.json");
    assert_eq!(
        (kept.priority, kept.priority_by.as_deref()),
        (Some(Priority::High), Some("maintainer"))
    );
    assert!(ARGS.contains("|groom"), "{ARGS}");
}

#[test]
fn a_lane_line_has_its_tag_and_tests_is_testfix() {
    let w = items("priority-tags", "bugs");
    for lane in ["tests", "tools"] {
        let id = format!("{lane}-first");
        put(&w.q, "queued", lane, &id, "First item.", json!({}), true);
    }
    for args in [
        ["bugs", "second-other"],
        ["tests", "first"],
        ["tools", "first"],
    ] {
        let told = set(&w.q, &[args[0], args[1], "high"], &agent("groom"));
        assert_eq!(told.code, 0, "{told:?}");
    }
    assert_eq!(
        said(&w.q),
        [
            "[bugs] priority high: Second other. (by groom)",
            "[testfix] priority high: First item. (by groom)",
            "[tools] priority high: First item. (by groom)"
        ]
    );
}

#[test]
fn no_item_two_hits_or_a_wrong_lane_write_nothing() {
    let w = items("priority-refused", "app");
    let refused = |args: &[&str]| {
        let told = set(&w.q, args, &Setter::Maintainer);
        (told.code, format!("{}{}", told.out, told.err))
    };
    assert_eq!(
        refused(&["queue", "Nothing here", "high"]),
        (
            2,
            "no item called \"Nothing here\" in the runner's queue\n".into()
        )
    );
    assert_eq!(
        refused(&["queue", "Second", "high"]),
        (
            2,
            "more than one item starts \"Second\": second-item, second-other\n".into()
        )
    );
    assert_eq!(
        refused(&["nope", "First", "high"]),
        (
            2,
            "no build loop nope: queue, bugs, testfix, tools, refactor\n".into()
        )
    );
    let usage = "usage: prw-dev run priority <queue|bugs|testfix|tools|refactor> <item name or title start> <low|medium|high|urgent|groom>\n";
    for args in [&["queue", "high"][..], &["queue", "First", "highest"], &[]] {
        assert_eq!(refused(args), (2, usage.into()), "{args:?}");
    }
    assert!(said(&w.q).is_empty(), "{:?}", said(&w.q));
}

#[test]
fn a_fold_takes_the_highest_priority_of_its_parts() {
    let w = items("priority-fold", "app");
    let high = ["queue", "second-other", "high"];
    assert_eq!(set(&w.q, &high, &Setter::Maintainer).code, 0);
    let id =
        w.q.fold("app", "S", "Folded.", &["second-item", "second-other"])
            .expect("fold");
    let folded = read(&w, &format!("app/{id}.json"));
    assert_eq!(
        (folded.priority, folded.priority_by.as_deref()),
        (Some(Priority::High), Some("maintainer"))
    );
}

#[test]
fn a_move_inside_a_level_changes_order_only_there_and_across_is_refused() {
    let w = ready("priority-move");
    for id in ["h1", "h2"] {
        queued(&w, id, json!({"priority": "high"}));
    }
    for id in ["m1", "m2"] {
        queued(&w, id, json!({}));
    }
    assert!(w.q.branch.save("added"));
    let moved = |args: [&str; 4]| {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        Priorities::of(&w.q).move_row(&args, &Setter::Maintainer)
    };
    assert_eq!(order(&w), ["h1", "h2", "m1", "m2"]);
    assert_eq!(moved(["tools", "h2", "before", "h1"]).code, 0);
    assert_eq!(order(&w), ["h2", "h1", "m1", "m2"]);
    let across = moved(["tools", "m2", "before", "h1"]);
    assert_eq!(
        (across.code, across.out.as_str()),
        (
            2,
            "\"m2\" is medium, \"h1\" is high: a row moves inside its own priority\n"
        )
    );
    assert_eq!(order(&w), ["h2", "h1", "m1", "m2"]);
    assert_eq!(moved(["tools", "m1", "after", "m2"]).code, 0);
    assert_eq!(order(&w), ["h2", "h1", "m2", "m1"]);
    w.q.done("tools", "h2", crate::queueworld::LANDED).unwrap();
    let kept = fs::read_to_string(w.q.tools.join("state/order-tools.json")).unwrap();
    assert!(!kept.contains("h2") && kept.contains("m1"), "{kept}");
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

#[test]
fn a_drag_pins_one_row_and_a_later_72_h_jump_still_moves_the_others() {
    let w = ready("priority-one-row");
    for id in ["m1", "m2", "m3"] {
        queued(&w, id, json!({"queued": Queue::now()}));
    }
    assert!(w.q.branch.save("added"));
    let args: Vec<String> = ["tools", "m3", "before", "m1"].map(String::from).into();
    assert_eq!(
        Priorities::of(&w.q)
            .move_row(&args, &Setter::Maintainer)
            .code,
        0
    );
    assert_eq!(order(&w), ["m3", "m1", "m2"]);
    queued(&w, "m2", json!({"queued": "2026-01-01 00:00"}));
    assert_eq!(order(&w), ["m3", "m2", "m1"]);
}

#[test]
fn the_dev_chat_sets_urgent_and_the_file_says_so() {
    let w = items("priority-dev-chat", "app");
    let told = set(&w.q, &["queue", "first-item", "urgent"], &agent("dev-chat"));
    assert_eq!(told.code, 0, "{told:?}");
    let kept = read(&w, "app/first-item.json");
    assert_eq!(
        (kept.priority, kept.priority_by.as_deref()),
        (Some(Priority::Urgent), Some("dev-chat"))
    );
    assert_eq!(said(&w.q), ["priority urgent: First item. (by dev-chat)"]);
}

#[test]
fn the_dev_chat_raises_a_maintainers_priority_to_urgent_and_never_lowers_it() {
    let w = items("priority-dev-chat-raise", "app");
    assert_eq!(
        set(&w.q, &["queue", "first-item", "low"], &Setter::Maintainer).code,
        0
    );
    let lowered = set(&w.q, &["queue", "first-item", "high"], &agent("dev-chat"));
    assert_eq!(
        (lowered.code, lowered.out.as_str()),
        (2, "\"First item.\" keeps the maintainer's priority\n")
    );
    let raised = set(&w.q, &["queue", "first-item", "urgent"], &agent("dev-chat"));
    assert_eq!(raised.code, 0, "{raised:?}");
    assert_eq!(
        read(&w, "app/first-item.json").priority,
        Some(Priority::Urgent)
    );
}

#[test]
fn the_groom_does_not_change_a_dev_chat_urgent() {
    let w = items("priority-dev-chat-kept", "app");
    assert_eq!(
        set(&w.q, &["queue", "first-item", "urgent"], &agent("dev-chat")).code,
        0
    );
    let refused = set(&w.q, &["queue", "first-item", "low"], &agent("groom"));
    assert_eq!(
        (refused.code, refused.out.as_str()),
        (2, "\"First item.\" keeps the dev-chat's priority\n")
    );
    let kept = read(&w, "app/first-item.json");
    assert_eq!(
        (kept.priority, kept.priority_by.as_deref()),
        (Some(Priority::Urgent), Some("dev-chat"))
    );
}
