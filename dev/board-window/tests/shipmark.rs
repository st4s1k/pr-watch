use crate::queueworld;
use crate::shipkit;
use prw_dev::cmds::queuedir;
use prw_dev::reader::parts::Parts;
use prw_dev::ship::flight::Flight;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real;
use prw_dev::ship::ShipQueue as _;
use prw_dev::Error;
use serde_json::json;
use shipkit::{kit, Kit};
use std::fs;

const BUILT: &str = "built00aaa";
const SUBJECT: &str = "First item. What it does.";
const FOLDERS: [&str; 5] = ["app", "bugs", "tests", "tools", "refactor"];

fn in_flight(title: &str) -> Vec<(String, Flight)> {
    vec![(
        "app".to_string(),
        Flight {
            titles: vec![title.to_string()],
            sha: BUILT.into(),
            subject: SUBJECT.into(),
            pushed: false,
            text: String::new(),
            ..Default::default()
        },
    )]
}

fn marked(flights: Vec<(String, Flight)>, sha: &str, change: impl FnOnce(&mut Kit)) -> Kit {
    let mut w = kit();
    w.flights = flights;
    change(&mut w);
    shipkit::flight_mark_pushed_in(&mut w, "app", &FOLDERS, sha);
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
    assert_eq!(w.steps, ["done app First item. What it does. built00aaa"]);
}

#[test]
fn a_record_of_another_commit_stays() {
    let w = marked(in_flight("Next item."), "doctor00", |w| {
        w.subject = "Doctor fix.".into();
    });
    assert_eq!(w.steps, ["done app Doctor fix. doctor00"]);
    assert_eq!(w.flights, in_flight("Next item."));
}

#[test]
fn a_bugs_item_is_marked_in_bugs_not_app() {
    let w = marked(vec![], BUILT, |w| {
        w.queued = vec![("bugs".into(), SUBJECT.into())];
    });
    assert_eq!(
        w.steps_of("done"),
        ["done bugs First item. What it does. built00aaa"]
    );
}

#[test]
fn a_mark_that_fails_is_said_and_kept_in_the_record() {
    let w = marked(in_flight("First item."), "moved00bbb", |w| {
        w.done_whys = vec!["the queue branch did not push".into()];
    });
    assert_eq!(
        w.said,
        ["  could not mark First item. done: the queue branch did not push"]
    );
    let kept = Flight {
        titles: vec!["First item.".into()],
        sha: "moved00bbb".into(),
        subject: SUBJECT.into(),
        pushed: true,
        text: String::new(),
        ..Default::default()
    };
    assert_eq!(w.flights, [("app".to_string(), kept.clone())]);
    let line = r#"{"titles":["First item."],"sha":"moved00bbb","subject":"First item. What it does.","pushed":true}"#;
    assert_eq!(serde_json::to_string(&kept).unwrap(), line);
}

#[test]
fn parts_left_are_counted_from_the_items_words() {
    assert!(Parts::more(
        "Built in 3 parts: a, b, c.\nPart 1 built 2026-11-07.\nPart 2 built.\n"
    ));
    assert!(!Parts::more(
        "Built in 2 parts.\nPart 1 built.\nPart 2 built.\n"
    ));
    assert!(!Parts::more("Part 1 built.\n"));
    assert!(Parts::more(
        "Built in 2 parts.\nParts are built one by one.\n"
    ));
    assert!(!Parts::not_last(
        "Built in 3 parts.\nPart 1 built.\nPart 2 built.\n"
    ));
    assert!(Parts::not_last("Built in 3 parts.\nPart 1 built.\n"));
    assert!(Parts::more(
        "Built in three parts.\nPart 1 built.\nPart 2 built.\n"
    ));
    assert!(Parts::not_last("Built in five parts.\nPart 1 built.\n"));
    assert!(!Parts::not_last("Words only.\n"));
    assert!(!Parts::more(
        "Tests: an item \"Built in 3 parts\" with two lines is done.\n"
    ));
    assert!(Parts::not_last(
        "He asked for \"Built in 9 parts\". Built in 3 parts.\nPart 1 built.\n"
    ));
}

#[test]
fn the_real_mark_of_a_part_puts_its_new_words_in_and_the_item_stays_queued() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone: _clone,
        q,
    } = queueworld::ready("mark-part");
    queueworld::put(&q, "queued", "tools", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 2 parts.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    let part = q.tools.join("state/items/tools-big-item.item");
    let w = Real::on(q, Lane::of("tools", "", "", ""));

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert_eq!(
        *w.said.borrow(),
        ["  'Big item' has parts left and its build wrote no part text: it stays queued"]
    );
    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"]);

    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(
        &part,
        "**Big item.** *(S · bug)* Words.\nBuilt in 2 parts.\nPart 1 built.\n",
    )
    .unwrap();
    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/big.md")).unwrap(),
        "Words.\nBuilt in 2 parts.\nPart 1 built.\n"
    );
    assert_eq!(
        queueworld::files(&w.q, "tools"),
        ["big.json"],
        "a part's new words never mark the item done"
    );
    assert!(!part.exists(), "the part text is used once");

    fs::write(
        &part,
        "**Big item.** *(S · bug)* Words.\nBuilt in 2 parts.\nPart 1 built.\nPart 2 built.\n",
    )
    .unwrap();
    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert!(
        queueworld::files(&w.q, "tools").is_empty(),
        "a part text with every part built closes its item with that commit"
    );
    queueworld::put(
        &w.q,
        "queued",
        "tools",
        "big",
        "Big item.",
        json!({}),
        false,
    );
    fs::write(
        w.q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 2 parts.\nPart 1 built.\n",
    )
    .unwrap();
    assert!(w.q.branch.save("added again"));

    assert_eq!(
        w.queue_done("tools", "No such item.", queueworld::LANDED),
        ""
    );
    assert_eq!(
        w.said.borrow().last().unwrap(),
        "  could not mark No such item. done: no queued item has that title"
    );
    assert!(
        !w.queued_as("tools", "Big") && w.queued_as("tools", "Big item"),
        "the whole title only, its full stop or not"
    );

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert!(
        queueworld::files(&w.q, "tools").is_empty(),
        "the last part closes its item"
    );
}

#[test]
fn the_mark_of_a_part_takes_its_own_file_and_leaves_the_next_parts() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone: _clone,
        q,
    } = queueworld::ready("mark-own-part");
    queueworld::put(&q, "queued", "app", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 3 parts.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    let (one, two) = (
        q.tools.join("state/items/app-big-item.part-1.item"),
        q.tools.join("state/items/app-big-item.part-2.item"),
    );
    fs::create_dir_all(one.parent().unwrap()).unwrap();
    fs::write(
        &one,
        "**Big item.** *(S · bug)* Words.\nBuilt in 3 parts.\nPart 1 built.\n",
    )
    .unwrap();
    fs::write(
        &two,
        "**Big item.** *(S · bug)* Words.\nBuilt in 3 parts.\nPart 1 built.\nPart 2 built.\n",
    )
    .unwrap();
    let w = Real::on(q, Lane::of("app", "", "", ""));

    assert_eq!(w.queue_done("app", "Big item", queueworld::LANDED), "");
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/big.md")).unwrap(),
        "Words.\nBuilt in 3 parts.\nPart 1 built.\n"
    );
    assert!(
        !one.exists() && two.exists(),
        "part 1's text is used; part 2's waits for its own ship"
    );

    assert_eq!(w.queue_done("app", "Big item", queueworld::LANDED), "");
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/big.md")).unwrap(),
        "Words.\nBuilt in 3 parts.\nPart 1 built.\nPart 2 built.\n"
    );
    assert!(!two.exists());
}

#[test]
fn a_record_whose_commit_is_gone_or_whose_item_left_is_dropped_with_one_line() {
    let queued = |w: &mut Kit| w.queued = vec![("app".into(), "First item.".into())];
    let mut gone = kit();
    gone.flights = in_flight("First item.");
    gone.flights[0].1.checked = true;
    queued(&mut gone);
    gone.subject = String::new();
    assert!(shipkit::flight_resumable(&mut gone, "app").is_none() && gone.flights.is_empty());
    assert_eq!(
        gone.said,
        ["  built00 dropped from the shipping record: its commit is gone"]
    );
    let mut left = kit();
    left.flights = in_flight("Another item.");
    left.flights[0].1.checked = true;
    queued(&mut left);
    assert!(shipkit::flight_resumable(&mut left, "app").is_none() && left.flights.is_empty());
    assert_eq!(
        left.said,
        ["  built00 dropped from the shipping record: its item left the queue"]
    );
    let mut stopped = kit();
    stopped.flights = in_flight("First item.");
    queued(&mut stopped);
    assert!(shipkit::flight_resumable(&mut stopped, "app").is_none() && stopped.said.is_empty());
    let mut good = kit();
    good.flights = in_flight("First item.");
    good.flights[0].1.checked = true;
    queued(&mut good);
    let resumable = shipkit::flight_resumable(&mut good, "app");
    assert_eq!(resumable, good.flights.pop().map(|(_, record)| record));
    assert_eq!(good.said, Vec::<String>::new());
}

#[test]
fn a_kept_commit_follows_a_held_record_built_on_it() {
    let mut w = kit();
    w.flights = in_flight("First item.");
    w.texts = vec![Some("Second text.".into())];
    shipkit::flight_follow(&mut w, "app", "kept00bbb", "Second item.");
    let record = &w.flights[0].1;
    assert_eq!(
        record.later,
        [("Second item.".to_string(), "Second text.".to_string())]
    );
    assert_eq!(
        (record.sha.as_str(), record.titles.clone(), record.pushed),
        (
            "kept00bbb",
            vec!["First item.".into(), "Second item.".to_string()],
            false
        )
    );
    let mut no = kit();
    no.flights = in_flight("First item.");
    no.ancestors = vec![false];
    shipkit::flight_follow(&mut no, "app", "kept00bbb", "Second item.");
    assert_eq!(no.flights, in_flight("First item."));
}

#[test]
fn a_high_ship_over_a_held_record_keeps_it_behind_and_it_is_the_record_again_when_the_high_is_marked(
) {
    let mut w = kit();
    w.flights = in_flight("Held item.");
    w.flights[0].1.checked = true;
    shipkit::flight_note_ship(&mut w, "app", "hi000bbb", "High item.", None);
    assert!(shipkit::flight_held_behind(&mut w, "app"));
    let mut record = w.flights[0].1.clone();
    assert_eq!(
        (
            record.sha.as_str(),
            record.behind.as_ref().map(|held| held.sha.as_str())
        ),
        ("hi000bbb", Some(BUILT))
    );
    record.pushed = true;
    w.flights = vec![("app".into(), record)];
    shipkit::flight_mark_pushed_in(&mut w, "app", &FOLDERS, "hi000bbb");
    let now = &w.flights[0].1;
    assert_eq!(
        (now.sha.as_str(), now.titles.as_slice(), now.pushed),
        (BUILT, ["Held item.".to_string()].as_slice(), false)
    );
}

#[test]
fn an_item_with_its_parts_in_words_stays_until_its_last_part() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone: _clone,
        q,
    } = queueworld::ready("mark-words");
    queueworld::put(&q, "queued", "tools", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Built in three parts.\nPart 1 built.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    let w = Real::on(q, Lane::of("tools", "", "", ""));
    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert_eq!(
        *w.said.borrow(),
        ["  'Big item' has parts left and its build wrote no part text: it stays queued"]
    );
    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"]);
    fs::write(
        w.q.pairs.root.join("items/big.md"),
        "Built in three parts.\nPart 1 built.\nPart 2 built.\n",
    )
    .unwrap();
    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert!(
        queueworld::files(&w.q, "tools").is_empty(),
        "the last part closes its item"
    );
}

#[test]
fn a_part_held_with_the_last_part_after_it_is_asked_part_by_part() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone: _clone,
        q,
    } = queueworld::ready("mark-ahead");
    queueworld::put(&q, "queued", "app", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 3 parts.\nPart 1 built.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    let items = q.tools.join("state/items");
    fs::create_dir_all(&items).unwrap();
    fs::write(
        items.join("app-big-item.part-2.item"),
        "Words.\nBuilt in 3 parts.\nPart 1 built.\nPart 2 built.\n",
    )
    .unwrap();
    fs::write(
        items.join("app-big-item.part-3.item"),
        "Words.\nBuilt in 3 parts.\nPart 1 built.\nPart 2 built.\nPart 3 built.\n",
    )
    .unwrap();
    let w = Real::on(q, Lane::of("app", "", "", ""));
    assert!(
        w.not_last_part("app", "Big item", 0),
        "part 2 has part 3 after it"
    );
    assert!(!w.not_last_part("app", "Big item", 1), "part 3 is the last");
}

#[test]
fn queue_done_closes_multi_part_item_when_all_parts_are_in_commits() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("mark-all-parts-commits");
    queueworld::put(&q, "queued", "app", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 2 parts.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    queueworld::git(
        &clone,
        &[
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            "Big item, part 1: first",
        ],
    );
    queueworld::git(
        &clone,
        &[
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            "Big item, part 2: done",
        ],
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    queueworld::git(&clone, &["push", "-q", "origin", "main"]);
    queueworld::git(&clone, &["update-ref", "refs/parked/big-item", &sha]);
    let w = Real::on(q, Lane::of("app", "", "", ""));

    assert_eq!(w.queue_done("app", "Big item", &sha), "");
    assert!(
        queueworld::files(&w.q, "app").is_empty(),
        "all parts committed closes the item even without a part file"
    );
    let ref_check = std::process::Command::new("git")
        .arg("-C")
        .arg(&clone)
        .args(["rev-parse", "--verify", "--quiet", "refs/parked/big-item"])
        .status()
        .unwrap();
    assert!(
        !ref_check.success(),
        "refs/parked/big-item should be deleted"
    );
}

#[test]
fn queue_done_drops_parked_ref_when_multi_part_item_stays_queued() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("mark-parked-stays-queued");
    queueworld::put(&q, "queued", "app", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 3 parts.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    queueworld::git(
        &clone,
        &[
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            "Big item, part 1: first",
        ],
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    queueworld::git(&clone, &["update-ref", "refs/parked/big-item", &sha]);
    let w = Real::on(q, Lane::of("app", "", "", ""));

    assert_eq!(w.queue_done("app", "Big item", &sha), "");
    assert_eq!(
        queueworld::files(&w.q, "app"),
        ["big.json"],
        "item with parts left stays queued"
    );
    let ref_check = std::process::Command::new("git")
        .arg("-C")
        .arg(&clone)
        .args(["rev-parse", "--verify", "--quiet", "refs/parked/big-item"])
        .status()
        .unwrap();
    assert!(
        !ref_check.success(),
        "refs/parked/big-item should be deleted when a part ships"
    );
}

fn parked_refs(clone: &std::path::Path) -> Vec<String> {
    queueworld::git(
        clone,
        &["for-each-ref", "--format=%(refname)", "refs/parked-from/"],
    )
    .lines()
    .map(String::from)
    .collect()
}

#[test]
fn queue_done_drops_the_fork_mark_of_a_kept_build_when_it_ships() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("mark-parked-from");
    queueworld::put(&q, "queued", "app", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 3 parts.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    let from = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    queueworld::git(
        &clone,
        &[
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            "Big item, part 1: first",
        ],
    );
    let sha = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    queueworld::git(&clone, &["update-ref", "refs/parked/big-item", &sha]);
    let mark = format!("refs/parked-from/{sha}");
    queueworld::git(&clone, &["update-ref", &mark, &from]);
    assert_eq!(parked_refs(&clone), std::slice::from_ref(&mark));
    let w = Real::on(q, Lane::of("app", "", "", ""));

    assert_eq!(w.queue_done("app", "Big item", &sha), "");

    assert_eq!(parked_refs(&clone), Vec::<String>::new());
    let ref_check = std::process::Command::new("git")
        .arg("-C")
        .arg(&clone)
        .args(["rev-parse", "--verify", "--quiet", &mark])
        .status()
        .unwrap();
    assert!(!ref_check.success(), "{mark} should be deleted");
}

#[test]
fn dropping_the_parked_ref_of_a_title_with_no_kept_build_changes_nothing() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("mark-parked-none");
    let head = queueworld::git(&clone, &["rev-parse", "HEAD"]);
    queueworld::git(&clone, &["update-ref", "refs/parked/other-item", &head]);
    let mark = format!("refs/parked-from/{head}");
    queueworld::git(&clone, &["update-ref", &mark, &head]);
    let before = queueworld::git(&clone, &["for-each-ref"]);
    let w = Real::on(q, Lane::of("app", "", "", ""));

    w.drop_parked_ref("Big item");

    assert_eq!(queueworld::git(&clone, &["for-each-ref"]), before);
    assert_eq!(*w.said.borrow(), Vec::<String>::new());
}

#[test]
fn note_pushed_for_updates_flight_for_non_tip_car_and_keeps_failed_queue_done() {
    let mut w = kit();
    w.flights = in_flight("First item.");
    w.subject = "Bug item.".into();
    shipkit::flight_note_pushed_for(&mut w, "app", BUILT, "traintip99");
    let record = &w.flights[0].1;
    assert_eq!(record.sha, "traintip99");
    assert!(record.pushed);

    w.done_whys = vec!["queue refused".into()];
    shipkit::flight_mark_shipped(&mut w, "app", &["First item.".into()], "traintip99");
    let still = &w.flights[0].1;
    assert!(still.pushed);
    assert_eq!(still.sha, "traintip99");
    assert_eq!(still.titles, ["First item."]);

    w.done_whys.clear();
    shipkit::flight_settle_left(&mut w, "app");
    assert!(w.flights.is_empty(), "{:?}", w.flights);
}

pub fn a_queued_part_item(name: &str) -> queueworld::World {
    let w = queueworld::ready(name);
    queueworld::put(
        &w.q,
        "queued",
        "tools",
        "big",
        "Big item.",
        json!({}),
        false,
    );
    fs::write(
        w.q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 2 parts.\n",
    )
    .unwrap();
    assert!(w.q.branch.save("added"));
    w
}

pub const REFUSED_PART: &str =
    "**Big item.** *(S · bug)* Words.\nBuilt in 2 parts.\nPart 1 built.\nNeeds: item nosuch done\n";

struct RefusedPart {
    w: Real,
    why: String,
    _tmp: std::path::PathBuf,
}

fn a_refused_part(name: &str, file: &str) -> RefusedPart {
    a_refused_part_in(name, file).0
}

fn a_refused_part_in(name: &str, file: &str) -> (RefusedPart, std::path::PathBuf) {
    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q,
    } = a_queued_part_item(name);
    let part = q.tools.join("state/items").join(file);
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(&part, REFUSED_PART).unwrap();
    let refused = queuedir::run_on(
        &q,
        &["replace", "tools", "big", part.to_str().unwrap()].map(String::from),
    );
    let Err(Error::Refused(why)) = refused else {
        panic!("the queue takes the part text: {refused:?}");
    };
    (
        RefusedPart {
            w: Real::on(q, Lane::of("tools", "", "", "")),
            why,
            _tmp: tmp,
        },
        clone,
    )
}

pub fn parked_why(w: &Real) -> String {
    w.q.pairs
        .read("parked/tools/big.json")
        .unwrap()
        .parked
        .unwrap()
        .why
}

#[test]
fn a_part_whose_new_words_the_queue_refuses_parks_its_item_and_keeps_the_words() {
    let RefusedPart { w, why, _tmp } = a_refused_part("mark-part-refused", "tools-big-item.item");
    let items = w.q.tools.join("state/items");
    let kept = items.join("tools-big-item.part-1.refused");

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");

    assert_eq!(queueworld::files(&w.q, "tools"), Vec::<String>::new());
    assert_eq!(queueworld::files(&w.q, "parked/tools"), ["big.json"]);
    let note = parked_why(&w);
    assert!(note.contains(&why), "{note}");
    assert!(
        note.contains("state/items/tools-big-item.part-1.refused"),
        "{note}"
    );
    assert!(note.contains(queueworld::LANDED), "{note}");
    assert!(!note.contains('\n'), "{note}");
    assert_eq!(fs::read_to_string(&kept).unwrap(), REFUSED_PART);
    assert!(!items.join("tools-big-item.item").exists());
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/big.md")).unwrap(),
        "Words.\nBuilt in 2 parts.\n"
    );
    assert_eq!(
        *w.said.borrow(),
        [
            format!("  {why}"),
            format!("  parked \"Big item\": {note} (dev/queue/parked; the queue goes on)"),
        ]
    );
}

#[test]
fn a_refused_part_file_of_the_build_loop_survives_the_park() {
    let RefusedPart { w, why, _tmp } =
        a_refused_part("mark-part-refused-loop", "tools-big-item.part-1.item");
    let items = w.q.tools.join("state/items");

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");

    assert_eq!(queueworld::files(&w.q, "parked/tools"), ["big.json"]);
    assert!(parked_why(&w).contains(&why));
    assert_eq!(
        fs::read_to_string(items.join("tools-big-item.part-1.refused")).unwrap(),
        REFUSED_PART
    );
    assert!(!items.join("tools-big-item.part-1.item").exists());
}

#[test]
fn a_refused_part_that_cannot_be_set_aside_stays_queued_for_one_more_try() {
    let RefusedPart { w, why, _tmp } =
        a_refused_part("mark-part-refused-no-aside", "tools-big-item.item");
    let items = w.q.tools.join("state/items");
    fs::create_dir_all(items.join("tools-big-item.part-1.refused/in-the-way")).unwrap();

    assert_eq!(
        w.queue_done("tools", "Big item", queueworld::LANDED),
        "the queue folder refused the part's new words (see queue.log)"
    );

    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"]);
    assert_eq!(
        fs::read_to_string(items.join("tools-big-item.item")).unwrap(),
        REFUSED_PART
    );
    assert_eq!(*w.said.borrow(), [format!("  {why}")]);
}

#[test]
fn a_second_ship_after_a_refused_part_changes_nothing() {
    let RefusedPart { w, why: _, _tmp } =
        a_refused_part("mark-part-refused-twice", "tools-big-item.item");
    let kept = w.q.tools.join("state/items/tools-big-item.part-1.refused");
    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    let note = parked_why(&w);
    w.said.borrow_mut().clear();

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");

    assert_eq!(
        *w.said.borrow(),
        ["  could not mark Big item done: no queued item has that title"]
    );
    assert_eq!(queueworld::files(&w.q, "parked/tools"), ["big.json"]);
    assert_eq!(parked_why(&w), note);
    assert_eq!(fs::read_to_string(&kept).unwrap(), REFUSED_PART);
}

#[test]
fn a_refused_part_whose_park_is_not_pushed_says_so_and_counts_as_parked() {
    let (RefusedPart { w, why, _tmp: tmp }, clone) =
        a_refused_part_in("mark-part-park-not-pushed", "tools-big-item.item");
    let nowhere = tmp.join("nowhere.git");
    queueworld::git(
        &clone,
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");

    assert_eq!(queueworld::files(&w.q, "parked/tools"), ["big.json"]);
    let note = parked_why(&w);
    assert_eq!(
        *w.said.borrow(),
        [
            format!("  {why}"),
            "  queuedir: committed here, not on origin: queue.log says why".to_string(),
            format!("  parked \"Big item\": {note} (dev/queue/parked; the queue goes on)"),
        ]
    );
}

#[test]
fn a_refused_part_whose_park_the_queue_refuses_says_why_and_keeps_its_words() {
    let RefusedPart { w, why, _tmp } =
        a_refused_part("mark-part-park-refused", "tools-big-item.item");
    queueworld::put(
        &w.q,
        "parked",
        "tools",
        "big",
        "Big item.",
        json!({}),
        false,
    );
    let not = queuedir::run_on(&w.q, &["park", "tools", "big", "a try"].map(String::from));
    let Err(Error::Refused(not)) = not else {
        panic!("the queue takes the park: {not:?}");
    };

    assert_eq!(
        w.queue_done("tools", "Big item", queueworld::LANDED),
        "the queue folder refused the part's new words (see queue.log)"
    );

    assert_eq!(*w.said.borrow(), [format!("  {why}"), format!("  {not}")]);
    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"]);
    let items = w.q.tools.join("state/items");
    assert_eq!(
        fs::read_to_string(items.join("tools-big-item.item")).unwrap(),
        REFUSED_PART
    );
    assert!(!items.join("tools-big-item.part-1.refused").exists());
}

#[test]
fn a_part_whose_words_are_in_but_not_pushed_uses_its_file_once() {
    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q,
    } = a_queued_part_item("mark-part-not-pushed");
    let part = q.tools.join("state/items/tools-big-item.item");
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(
        &part,
        "**Big item.** *(S · bug)* Words.\nBuilt in 2 parts.\nPart 1 built.\n",
    )
    .unwrap();
    let nowhere = tmp.join("nowhere.git");
    queueworld::git(
        &clone,
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );
    let w = Real::on(q, Lane::of("tools", "", "", ""));

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert_eq!(
        *w.said.borrow(),
        ["  queuedir: committed here, not on origin: queue.log says why"]
    );
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/big.md")).unwrap(),
        "Words.\nBuilt in 2 parts.\nPart 1 built.\n"
    );
    assert!(
        !part.exists(),
        "the words are in the item: the part text is used once"
    );
    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"]);
}

#[test]
fn a_finished_item_marked_here_but_not_pushed_is_done() {
    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q,
    } = queueworld::ready("mark-done-not-pushed");
    queueworld::put(&q, "queued", "tools", "big", "Big item.", json!({}), true);
    queueworld::git(&clone, &["update-ref", "refs/parked/big-item", "HEAD"]);
    let nowhere = tmp.join("nowhere.git");
    queueworld::git(
        &clone,
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );
    let w = Real::on(q, Lane::of("tools", "", "", ""));

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");

    assert_eq!(queueworld::files(&w.q, "tools"), Vec::<String>::new());
    assert_eq!(queueworld::files(&w.q, "done/tools"), ["big.json"]);
    assert_eq!(
        *w.said.borrow(),
        ["  queuedir: committed here, not on origin: queue.log says why"]
    );
    assert_eq!(
        queueworld::git(&clone, &["for-each-ref", "refs/parked"]),
        ""
    );
}

#[test]
fn a_session_that_built_two_parts_of_three_updates_the_queue_from_part_file() {
    let queueworld::World {
        tmp: _tmp,
        origin: _origin,
        clone: _clone,
        q,
    } = queueworld::ready("mark-two-of-three");
    queueworld::put(&q, "queued", "tools", "big", "Big item.", json!({}), false);
    fs::write(
        q.pairs.root.join("items/big.md"),
        "Words.\nBuilt in 3 parts.\n",
    )
    .unwrap();
    assert!(q.branch.save("added"));
    let part = q.tools.join("state/items/tools-big-item.part-1.item");
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(
        &part,
        "**Big item.** *(S · bug)* Words.\nBuilt in 3 parts.\nPart 1 built.\nPart 2 built.\n",
    )
    .unwrap();
    let w = Real::on(q, Lane::of("tools", "", "", ""));

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    let words = fs::read_to_string(w.q.pairs.root.join("items/big.md")).unwrap();
    assert_eq!(Parts::hand(&words), 3);
    assert_eq!(queueworld::files(&w.q, "tools"), ["big.json"]);
    assert!(!part.exists());
}

#[test]
fn a_part_file_with_all_parts_built_and_a_new_title_marks_the_item_done() {
    let queueworld::World {
        tmp,
        origin: _origin,
        clone,
        q,
    } = a_queued_part_item("mark-part-renamed");
    queueworld::git(&clone, &["update-ref", "refs/parked/big-item", "HEAD"]);
    let part = q.tools.join("state/items/tools-big-item.part-1.item");
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    fs::write(
        &part,
        "**Renamed item.** *(S · bug)* Words.\nBuilt in 2 parts.\nPart 1 built.\nPart 2 built.\n",
    )
    .unwrap();
    let nowhere = tmp.join("nowhere.git");
    queueworld::git(
        &clone,
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );
    let w = Real::on(q, Lane::of("tools", "", "", ""));

    assert_eq!(w.queue_done("tools", "Big item", queueworld::LANDED), "");
    assert_eq!(queueworld::files(&w.q, "tools"), Vec::<String>::new());
    assert_eq!(queueworld::files(&w.q, "done/tools"), ["big.json"]);
    assert_eq!(
        queueworld::git(&clone, &["for-each-ref", "refs/parked"]),
        ""
    );
}
