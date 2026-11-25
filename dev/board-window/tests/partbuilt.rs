// part-built (src/cmds/partbuilt.rs): a fold's build says it finished part N, one queue.log line in the lane's style. A made-up
// clone in a temp folder, nothing of this Mac's. They were runner/ts/tests/partbuilt.test.mjs.
#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::cmds::partbuilt::PartBuilt;
use prw_dev::cmds::told::Told;
use queueworld::*;
use serde_json::json;
use std::fs;

fn start() -> Vec<String> {
    vec!["2026-11-05 10:00 start: Push words (while the item before is tested)".to_string()]
}

#[test]
fn a_part_built_is_one_line_and_a_wrong_call_says_why() {
    let parts = |title: &str| if title == "Push words" { 3 } else { 0 };
    let said = |lines: &[String], parts: &dyn Fn(&str) -> usize, n: &str, words: &str| {
        PartBuilt::part_built(lines, parts, n, words).map_err(|e| e.to_string())
    };
    assert_eq!(
        said(&start(), &parts, "2", " the notes "),
        Ok("  part 2 of 3 built: the notes".to_string())
    );
    let no = |why: &str| Err(format!("part-built: {why}"));
    assert_eq!(said(&start(), &parts, "4", "x"), no("part 4 is not 1..3"));
    assert_eq!(said(&start(), &parts, "x", "x"), no("part x is not 1..3"));
    assert_eq!(said(&start(), &parts, "1", " "), no("no words"));
    assert_eq!(
        said(&start(), &|_| 1, "1", "x"),
        no("Push words is no fold")
    );
    assert_eq!(said(&[], &parts, "1", "x"), no("this lane started no item"));
}

// The command over a made-up clone: the lane's start: line is in yesterday's archived log, not in today's
#[test]
fn a_fold_started_in_yesterdays_archive_says_part_3_of_3() {
    let w = world("partbuilt-fold");
    let parts = ["items/p1.md", "items/p2.md", "items/p3.md"];
    put(
        &w.q,
        "queued",
        "tools",
        "fold",
        "Fold title.",
        json!({"size": "L", "content": parts}),
        false,
    );
    for part in parts {
        fs::write(w.q.pairs.root.join(part), "Words.\n").unwrap();
    }
    fs::create_dir_all(w.q.tools.join("state/archive")).unwrap();
    fs::write(
        w.q.tools.join("state/archive/queue-2026-11-05.log"),
        "2026-11-05 22:00 [tools] start: Fold title.\n",
    )
    .unwrap();
    let words = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let told = PartBuilt::run_on(&w.q, "tools", "", &words(&["3", "x", "y"]), "2026-11-06");
    assert_eq!(
        told,
        Told {
            code: 0,
            out: String::new(),
            err: String::new()
        }
    );
    assert!(
        log(&w.q).ends_with(" [tools]   part 3 of 3 built: x y\n"),
        "{}",
        log(&w.q)
    );
    let other = PartBuilt::run_on(&w.q, "bugs", "", &words(&["3", "x"]), "2026-11-06"); // another lane started nothing
    assert_eq!(
        (other.code, other.err.as_str()),
        (1, "part-built: this lane started no item\n")
    );
    let short = PartBuilt::run_on(&w.q, "tools", "", &words(&["3"]), "2026-11-06");
    assert_eq!(
        (short.code, short.err.as_str()),
        (2, "usage: prw-dev run part-built <N> <words>\n")
    );
    assert_eq!(log(&w.q).lines().count(), 1);
}

// Each runner's own start: line, queue folder and tag: the feature runner (LANE ""), the tests runner and the Refactor lane's two
// builders, whose lines never mix (builder 2's fold alone has a third part)
#[test]
fn each_lane_says_its_own_fold_with_its_own_tag() {
    let w = world("partbuilt-lanes");
    let parts = ["items/p1.md", "items/p2.md", "items/p3.md"];
    for (folder, id, title, count) in [
        ("app", "a", "App fold.", 2),
        ("tests", "t", "Tests fold.", 2),
        ("refactor", "r1", "First fold.", 2),
        ("refactor", "r2", "Second fold.", 3),
        ("bugs", "b2", "Bug fold.", 3),
    ] {
        put(
            &w.q,
            "queued",
            folder,
            id,
            title,
            json!({"content": parts[..count]}),
            false,
        );
    }
    let starts = [
        "start: App fold.",
        "[testfix] start: Tests fold.",
        "[refactor] start: First fold.",
        "[refactor 2] start: Second fold. (while the item before is tested)",
        "[bugs 2] start: Bug fold.",
    ];
    fs::write(
        w.q.tools.join("state/queue.log"),
        starts.map(|s| format!("2026-11-06 09:00 {s}\n")).concat(),
    )
    .unwrap();
    for (lane, builder, n) in [
        ("", "", "2"),
        ("testfix", "1", "2"),
        ("refactor", "1", "2"),
        ("refactor", "2", "3"),
        ("bugs", "2", "3"),
    ] {
        let told = PartBuilt::run_on(
            &w.q,
            lane,
            builder,
            &[n.to_string(), "x".to_string()],
            "2026-11-06",
        );
        assert_eq!(
            told,
            Told {
                code: 0,
                out: String::new(),
                err: String::new()
            },
            "{lane} {builder}"
        );
    }
    let said: Vec<String> = log(&w.q)
        .lines()
        .skip(5)
        .map(|l| l[17..].to_string())
        .collect();
    assert_eq!(
        said,
        [
            "  part 2 of 2 built: x",
            "[testfix]   part 2 of 2 built: x",
            "[refactor]   part 2 of 2 built: x",
            "[refactor 2]   part 3 of 3 built: x",
            "[bugs 2]   part 3 of 3 built: x"
        ]
    );
    let third = PartBuilt::run_on(
        &w.q,
        "refactor",
        "1",
        &["3".to_string(), "x".to_string()],
        "2026-11-06",
    ); // builder 1's fold has two parts
    assert_eq!(
        (third.code, third.err.as_str()),
        (1, "part-built: part 3 is not 1..2\n")
    );
}
