use crate::queueworld;
use prw_dev::cmds::queueadd;
use prw_dev::cmds::queuepropose::{propose, ProposeWorld};
use prw_dev::cmds::strings::Strings;
use prw_dev::cmds::unpark::Unpark;
use prw_dev::queue::checks::Checks;
use prw_dev::queue::scrub::Scrub;
use prw_dev::reader::items::Priority;
use queueworld::*;
use serde_json::json;
use std::fs;
use std::path::Path;

const HOME: &str = "/Users/zorblax";
const WORDS: &str = "# made-up words\nquuxcorp\n(^|[^0-9])777([^0-9]|$)\n";
const TESTS_ITEM: &str = "**tests.test_a.A.test_one fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3. Touches dev/work.md.\n";
const OTHER: &str = "**tests.test_b.B.test_two fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3. Touches dev/work.md.\n";

fn item(title: &str, size: &str, kind: &str, extra: &str) -> String {
    format!("**{title}** *({size} · {kind})* Words of {title}. Touches dev/work.md.\n{extra}")
}

fn decided(w: &World) -> String {
    fs::write(
        w.clone.join("DECISIONS.md"),
        "- **[Rule one (2026-11-09).](decisions/rule-one.md)** — 2026-11-09\n",
    )
    .unwrap();
    git(&w.clone, &["add", "-A"]);
    git(&w.clone, &["commit", "-q", "-m", "decide"]);
    git(&w.clone, &["rev-parse", "--short", "HEAD"])
}

fn bug(title: &str) -> String {
    item(title, "S", "bug", "")
}

fn add(w: &World, text: &str, flags: &[&str]) -> (i32, String, String) {
    add_words(
        w,
        "item.txt",
        text,
        flags,
        &Strings::at(Path::new("/no/such/words")),
    )
}

fn add_words(
    w: &World,
    file_name: &str,
    text: &str,
    flags: &[&str],
    strings: &Strings,
) -> (i32, String, String) {
    let file = w.tmp.join(file_name);
    fs::write(&file, text).unwrap();
    let mut args = vec![file.display().to_string()];
    args.extend(flags.iter().map(std::string::ToString::to_string));
    let said = queueadd::add_with(&w.q, &args, strings);
    (said.code, said.out, said.err)
}

#[test]
fn a_tools_item_is_a_pair_on_origin_at_the_rules_place() {
    let w = ready("add-tools");
    decided(&w);
    let main = git(&w.origin, &["rev-parse", "main"]);
    let big = item(
        "A big one.",
        "L",
        "feature",
        "Confirmed: the maintainer, 2026-10-22: \"yes\".\nFollows: DECISIONS Rule one\n",
    );
    let (code, out, err) = add(&w, &big, &["--lane", "tools"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "tools place 1 of 1: after '(top)', before '(end)'\nwrote ~/.pr-watch-dev/queue/tools/a-big-one.json\n");
    let json = json_of(&w.q, "tools/a-big-one.json");
    assert!(
        json["queued"]
            .as_str()
            .is_some_and(|q| q.len() == 16 && q.as_bytes()[10] == b' '),
        "{json}"
    );
    assert!(json.get("content").is_none(), "{json}");
    assert_eq!(
        (&json["title"], &json["size"], &json["kind"]),
        (&json!("A big one."), &json!("L"), &json!("feature"))
    );
    assert_eq!(
        json["confirmed"],
        json!(["the maintainer, 2026-10-22: \"yes\"."])
    );
    let small = add(&w, &bug("A small one."), &["--lane", "tools"]).1;
    assert!(
        small.starts_with("tools place 1 of 2: after '(top)', before 'A big one.'"),
        "{small}"
    );
    assert_eq!(
        on_origin(&w),
        [
            "items/a-big-one.md",
            "items/a-small-one.md",
            "tools/a-big-one.json",
            "tools/a-small-one.json"
        ]
    );
    let dry = add(&w, &bug("Dry."), &["--lane", "tools", "--dry-run"]);
    assert!(
        dry.1
            .starts_with("tools place 2 of 3: after 'A small one.'"),
        "{}",
        dry.1
    );
    assert_eq!(files(&w.q, "tools"), ["a-big-one.json", "a-small-one.json"]);
    let dashed = add(
        &w,
        &format!("- {}", bug("Dashed one.")),
        &["--lane", "tools"],
    );
    assert_eq!(dashed.0, 0, "{}", dashed.2);
    assert_eq!(
        json_of(&w.q, "tools/dashed-one.json")["title"],
        "Dashed one."
    );
    let again = add(&w, &bug("Dashed one."), &["--lane", "bugs"]);
    assert_eq!(again.0, 0, "{}", again.2);
    assert!(files(&w.q, "bugs").contains(&"dashed-one-2.json".to_string()));
    assert!(w.q.pairs.root.join("items/dashed-one-2.md").exists());
    let file = w.tmp.join("extra.txt");
    fs::write(&file, bug("Extra.")).unwrap();
    let named = queueadd::add_with(
        &w.q,
        &["extra".to_string(), file.display().to_string()],
        &Strings::at(Path::new("/no/such/words")),
    );
    assert_eq!(named.code, 1);
    assert!(
        named
            .err
            .starts_with("usage: prw-dev run queue-add <item file>"),
        "{}",
        named.err
    );
    assert_eq!(git(&w.origin, &["rev-parse", "main"]), main);
}

#[test]
fn a_bug_goes_to_bugs_and_a_tests_item_to_tests() {
    let w = ready("add-lanes");
    decided(&w);
    let first = add(&w, TESTS_ITEM, &["--lane", "tests"]);
    assert_eq!(
        (first.0, first.1.as_str()),
        (0, "tests place 1 of 1: after '(top)', before '(end)'\nwrote ~/.pr-watch-dev/queue/tests/tests-test-a-a-test-one-fails-on-v1-2-3.json\n"),
        "{}",
        first.2
    );
    assert!(add(&w, OTHER, &["--force", "--lane", "tests"])
        .1
        .starts_with("tests place 2 of 2"));
    assert_eq!(
        files(&w.q, "tests"),
        [
            "tests-test-a-a-test-one-fails-on-v1-2-3.json",
            "tests-test-b-b-test-two-fails-on-v1-2-3.json"
        ]
    );
    let plain = add(&w, TESTS_ITEM, &[]);
    assert_eq!(plain.0, 0, "{}", plain.2);
    assert_eq!(
        files(&w.q, "bugs"),
        ["tests-test-a-a-test-one-fails-on-v1-2-3-2.json"]
    );
    let app = add(
        &w,
        &item(
            "An app feature.",
            "S",
            "feature",
            "Confirmed: the maintainer, 2026-10-26: \"yes\".\nFollows: DECISIONS Rule one\n",
        ),
        &[],
    );
    assert!(
        app.1
            .starts_with("place 1 of 1: after '(top)', before '(end)'\n"),
        "{}",
        app.1
    );
    assert_eq!(files(&w.q, "app"), ["an-app-feature.json"]);
    assert!(
        on_origin(&w).contains(&"tests/tests-test-b-b-test-two-fails-on-v1-2-3.json".to_string())
    );
    let last = add(&w, &item("Placed last.", "S", "bug", "Placed: last\n"), &[]);
    assert_eq!(last.0, 0, "{}", last.2);
    assert!(
        last.1
            .contains("wrote ~/.pr-watch-dev/queue/bugs/placed-last.json"),
        "{}",
        last.1
    );
    assert_eq!(files(&w.q, "later/bugs"), ["placed-last.json"]);
}

#[test]
fn a_byte_order_mark_before_the_title_is_no_reason_to_refuse() {
    let w = ready("add-bom");
    let (code, _, err) = add(&w, &format!("{}{}", '\u{feff}', bug("With a mark.")), &[]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn a_refused_item_writes_nothing() {
    let w = ready("add-refused");
    let numbered = add(&w, "1. **A numbered one.** *(S · bug)* Text.\n", &[]);
    assert_eq!(numbered.0, 1);
    assert!(
        numbered.2.starts_with(
            "not queued: its first line starts with a number; begin it with its bold title"
        ),
        "{}",
        numbered.2
    );
    let untagged = add(&w, "**No tag.** Words.\n", &["--force"]);
    assert_eq!(untagged.0, 1);
    assert!(
        untagged
            .2
            .starts_with("no *(size · kind)* tag in: **No tag.** Words."),
        "{}",
        untagged.2
    );
    let unconfirmed = add(&w, "**A new look.** *(S · feature)* Words.\n", &[]);
    assert_eq!(unconfirmed.0, 1);
    assert!(
        unconfirmed.2.starts_with(
            "not queued: a visible or behavioural item needs the maintainer's yes first"
        ),
        "{}",
        unconfirmed.2
    );
    let lane = add(&w, TESTS_ITEM, &["--lane", "nonsense"]);
    assert_eq!(
        (lane.0, lane.2.as_str()),
        (
            2,
            "queue-add: --lane 'nonsense' is none of app, bugs, tests, tools, refactor\n"
        )
    );
    assert_eq!(
        files(&w.q, "app").len() + files(&w.q, "bugs").len() + files(&w.q, "tests").len(),
        0
    );
    assert_eq!(add(&w, &bug("Same one."), &[]).0, 0);
    let twice = add(&w, &bug("Same one."), &[]);
    assert_eq!(twice.0, 1);
    assert!(
        twice
            .2
            .starts_with("not queued: already queued as same-one"),
        "{}",
        twice.2
    );
    assert_eq!(add(&w, "**Open.\n", &[]).0, 1);
    assert_eq!(files(&w.q, "bugs"), ["same-one.json"]);
}

#[test]
fn a_refactor_item_needs_its_kind_and_gain() {
    let w = ready("add-refactor");
    decided(&w);
    let want = "not queued: a refactor item names its gain as a number (lines deleted, ms saved, lints cleared)\n";
    for extra in ["", "Gain: a lot\n", "Why: 3 lines.\n"] {
        let none = add(
            &w,
            &item("Tidy one piece.", "S", "refactor", extra),
            &["--lane", "refactor"],
        );
        assert_eq!((none.0, none.2.as_str()), (1, want));
    }
    assert_eq!(files(&w.q, "refactor"), Vec::<String>::new());
    let kind = add(&w, &item("Tidy one piece.", "S", "behaviour", "Gain: 3 lines deleted\nConfirmed: the maintainer, 2026-11-08: \"yes\".\nFollows: DECISIONS Rule one\n"), &["--lane", "refactor"]);
    assert_eq!(kind.0, 1);
    assert!(kind.2.contains("is kind refactor"), "{}", kind.2);
    let forced = add(
        &w,
        &bug("Tidy one piece."),
        &["--lane", "refactor", "--force"],
    );
    assert_eq!(forced.0, 0, "{}", forced.2);
    let good = add(
        &w,
        &item("Tidy two.", "S", "refactor", "Gain: 12 ms saved\n"),
        &["--lane", "refactor"],
    );
    assert_eq!(good.0, 0, "{}", good.2);
    assert!(good.1.starts_with("refactor place "), "{}", good.1);
    assert_eq!(
        files(&w.q, "refactor"),
        ["tidy-one-piece.json", "tidy-two.json"]
    );
}

#[test]
fn the_strings_are_put_out_and_an_error_item_names_its_record() {
    let home = HOME;
    let repo = "quuxcorp";
    let words = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("queueadd-words-{}.txt", std::process::id()));
    fs::write(&words, WORDS).unwrap();
    let strings = Strings::at(&words);
    let pattern = strings.pattern();
    let (text, count) = Scrub::text(
        &format!("Saw {home}/Workspace/x and {repo} fail on port 777."),
        pattern.as_deref(),
    )
    .unwrap();
    assert_eq!(
        (text.as_str(), count),
        ("Saw ~/Workspace/x and team-repo fail on port ….", 3)
    );
    assert_eq!(
        Scrub::text("All plain.", pattern.as_deref()).unwrap(),
        ("All plain.".to_string(), 0)
    );
    assert_eq!(
        Scrub::text(
            &format!("{home}/x"),
            Strings::at(Path::new("/no/such/words"))
                .pattern()
                .as_deref()
        )
        .unwrap(),
        (format!("{home}/x"), 0)
    );
    assert!(Scrub::text("x", Some("(unclosed")).is_err());
    assert_eq!(
        Scrub::said(1),
        "scrubbed 1 personal or company string (the strings check)"
    );
    assert_eq!(Scrub::said(0), "");
    let text = "**A pass is refused a read.** *(S · bug)*\nWhat the record says.";
    assert_eq!(
        Checks::with_record("error-1247a2c96ec2", text),
        format!("{text}\nError record: 1247a2c96ec2.")
    );
    let named = format!("{text} Errors records 1247a2c96ec2 (2026-10-16).");
    assert_eq!(Checks::with_record("error-1247a2c96ec2", &named), named);
    assert!(
        Checks::with_record("error-1247a2c96ec2", &format!("{text} 1247a2c96ec2f."))
            .ends_with("Error record: 1247a2c96ec2.")
    );
    assert_eq!(Checks::with_record("tmux-long", text), text);
    let w = ready("add-strings");
    let (code, out, err) = add_words(
        &w,
        "error-1247a2c96ec2.item",
        &format!("- **A path {home}/Workspace/x is named.** *(S · bug)* And {repo} fails. Touches dev/work.md.\n"),
        &[],
        &strings,
    );
    assert_eq!(code, 0, "{err}");
    assert!(
        out.starts_with(
            "scrubbed 2 personal or company strings (the strings check)\nbugs place 1 of 1"
        ),
        "{out}"
    );
    assert_eq!(
        json_of(&w.q, "bugs/a-path-workspace-x-is-named.json")["title"],
        "A path ~/Workspace/x is named."
    );
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/a-path-workspace-x-is-named.md")).unwrap(),
        "And team-repo fails. Touches dev/work.md.\nError record: 1247a2c96ec2.\n"
    );
}

#[test]
fn the_place_line_quotes_titles_as_pythons_repr() {
    let titles = [
        "A \"quoted\" one.".to_string(),
        "The maintainer's.".to_string(),
    ];
    assert_eq!(
        Checks::place_line("tools ", 2, &titles),
        "tools place 2 of 3: after 'A \"quoted\" one.', before \"The maintainer's.\""
    );
    assert_eq!(
        Checks::place_line("", 1, &[]),
        "place 1 of 1: after '(top)', before '(end)'"
    );
    let odd = ["a\\b\n".to_string(), "\u{e9}\u{7}".to_string()];
    assert_eq!(
        Checks::place_line("", 3, &odd),
        "place 3 of 3: after 'é\\x07', before '(end)'"
    );
    assert_eq!(
        Checks::place_line("", 2, &odd),
        "place 2 of 3: after 'a\\\\b\\n', before 'é\\x07'"
    );
}

#[test]
fn unpark_of_an_item_file_queues_it_in_its_lane() {
    std::env::set_var("QUEUE_NO_FOLD", "1");
    let w = ready("unpark-file");
    let file = w.tmp.join("parked.item");
    let unpark = |lane: &str, title: &str, text: Option<&str>| {
        let mut args = vec![lane.to_string(), title.to_string()];
        if let Some(text) = text {
            fs::write(&file, text).unwrap();
            args.push(file.display().to_string());
        }
        Unpark::main(&w.q.tools, &args)
    };
    assert_eq!(
        unpark(
            "app",
            "Parked feature.",
            Some("**Parked feature.** *(S · behaviour)* Words of it.\n")
        ),
        0
    );
    assert_eq!(files(&w.q, "app"), ["parked-feature.json"]);
    assert_eq!(
        unpark(
            "tests",
            "tests.test_a.A.test_one fails on v1.2.3.",
            Some(TESTS_ITEM)
        ),
        0
    );
    assert_eq!(
        files(&w.q, "tests"),
        ["tests-test-a-a-test-one-fails-on-v1-2-3.json"]
    );
    assert_eq!(
        unpark("bugs", "A parked bug.", Some(&bug("A parked bug."))),
        0
    );
    assert_eq!(files(&w.q, "bugs"), ["a-parked-bug.json"]);
    assert_eq!(unpark("app", "Gone.", None), 1);
    assert_eq!(
        Unpark::main(
            &w.q.tools,
            &[
                "app".to_string(),
                "Gone.".to_string(),
                w.tmp.join("nowhere.item").display().to_string()
            ]
        ),
        1
    );
    assert_eq!(
        Unpark::main(&w.q.tools, &["nowhere".to_string(), "Gone.".to_string()]),
        1
    );
}

#[test]
fn a_parked_pair_goes_back_through_queuedir() {
    let w = ready("unpark-pair");
    put(
        &w.q,
        "parked",
        "app",
        "parked-feature",
        "Parked feature.",
        json!({"kind": "behaviour", "cut": {"at": "2026-10-24 09:12", "why": "not now"}}),
        true,
    );
    let rel = w.q.pairs.root.join("parked/app/parked-feature.json");
    let args = ["app", "Parked feature.", rel.to_str().unwrap()].map(String::from);
    assert_eq!(Unpark::main(&w.q.tools, &args), 0);
    assert!(!rel.exists());
    assert!(json_of(&w.q, "app/parked-feature.json")
        .get("cut")
        .is_none());
    assert_eq!(last(&w), "unparked: Parked feature.");
}

#[test]
fn unpark_by_title_alone_works_in_every_lane() {
    let w = ready("unpark-title");
    put(
        &w.q,
        "parked",
        "bugs",
        "parked-bug",
        "Parked bug.",
        json!({"kind": "bug", "cut": {"at": "2026-10-24 09:12", "why": "not now"}}),
        true,
    );
    let args = |t: &str| ["bugs", t].map(String::from);
    assert_eq!(Unpark::main(&w.q.tools, &args("Nothing here.")), 1);
    assert_eq!(Unpark::main(&w.q.tools, &args("Parked bug.")), 0);
    assert_eq!(files(&w.q, "bugs"), ["parked-bug.json"]);
}

const NEW: &str = "**New thing.** *(S · behaviour)* Words.";
const SAME: [&str; 2] = [
    "tools/other (Other thing.): dev/README.md",
    "tools/mid (Middle thing.): dev/README.md",
];

#[derive(Default)]
struct Asking {
    lines: Vec<String>,
    building: Vec<String>,
    answer: String,
    asked: Vec<String>,
    printed: Vec<String>,
}

impl ProposeWorld for Asking {
    fn overlap(&mut self, _: &str) -> Vec<String> {
        self.lines.clone()
    }
    fn building(&mut self, title: &str) -> bool {
        self.building.iter().any(|b| b == title)
    }
    fn session(&mut self, prompt: &str) -> String {
        self.asked.push(prompt.into());
        self.answer.clone()
    }
    fn print(&mut self, line: &str) {
        self.printed.push(line.into());
    }
}

fn asking(lines: &[&str], answer: &str, building: &[&str]) -> Asking {
    let list = |words: &[&str]| words.iter().map(std::string::ToString::to_string).collect();
    Asking {
        lines: list(lines),
        building: list(building),
        answer: answer.into(),
        ..Asking::default()
    }
}

#[test]
fn a_fold_answer_prints_the_fold_command() {
    let mut w = asking(
        &SAME,
        "I read them.\nFOLD M new other · Folded things.",
        &[],
    );
    propose(&mut w, "tools", "new", NEW);
    assert_eq!(w.asked.len(), 1);
    assert!(
        w.asked[0].contains("other (Other thing.); mid (Middle thing.)"),
        "{}",
        w.asked[0]
    );
    assert!(
        w.asked[0].contains("{DEV_HOME}/queue/tools/<id>.json and {DEV_HOME}/queue/items/<id>.md"),
        "the session's start fills the folder"
    );
    assert_eq!(w.printed, ["Fold proposed: Folded things. with New thing.; Other thing.. Ask the maintainer yes or no. On a yes, run: prw-dev run queuedir fold tools M \"Folded things.\" new other"]);

    let mut ticked = asking(&SAME, "`FOLD XL new other mid · All three.`\n", &[]);
    propose(&mut ticked, "tools", "new", NEW);
    assert!(
        ticked.printed[0]
            .ends_with("prw-dev run queuedir fold tools XL \"All three.\" new other mid"),
        "{:?}",
        ticked.printed
    );
}

#[test]
fn the_question_folds_by_feature_in_every_lane() {
    for lane in ["queue", "bugs", "refactor", "tools"] {
        let lines = [format!("{lane}/other (Other thing.): a.rs")];
        let mut w = asking(&[lines[0].as_str()], "ALONE", &[]);
        propose(&mut w, lane, "new", NEW);
        let q = &w.asked[0];
        assert!(q.contains("Fold by feature, in every lane: all the items for one feature, such as the gallery items or the New ticket chat items, become one item shipped in parts. Items linked by Needs become its parts, in the order of their Needs."), "{lane}: {q}");
        assert!(
            q.contains("A file both only name is no reason to fold"),
            "{lane}: {q}"
        );
        assert!(
            !q.contains("Items linked by Needs stay apart") && !q.contains("for the same goal"),
            "{lane}: {q}"
        );
    }
}

#[test]
fn alone_or_no_answer_prints_queued_alone() {
    for answer in [
        "ALONE",
        "",
        "FOLD M new nowhere · X.",
        "FOLD M other mid · X.",
    ] {
        let mut w = asking(&SAME, answer, &[]);
        propose(&mut w, "tools", "new", NEW);
        assert_eq!(w.printed, ["queued alone"], "{answer}");
    }
}

#[test]
fn no_overlap_or_a_building_item_runs_no_session() {
    let cases: [(&[&str], &[&str]); 4] = [
        (&[], &[]),
        (&["app/x (Other thing.): a.rs"], &[]),
        (&["tools/other (Other thing.): a.rs"], &["Other thing."]),
        (&["tools/other later (Other thing.): a.rs"], &[]),
    ];
    for (lines, building) in cases {
        let mut w = asking(lines, "ALONE", building);
        propose(&mut w, "tools", "new", NEW);
        assert!(w.asked.is_empty() && w.printed.is_empty(), "{lines:?}");
    }
}

#[test]
fn an_item_names_the_decisions_line_it_carries_out() {
    let w = ready("add-follows");
    let sha = decided(&w);
    let yes = "Confirmed: the maintainer, 2026-11-09: \"yes\".\n";
    let try_with = |title: &str, follows: &str, flags: &[&str]| {
        add(
            &w,
            &item(title, "S", "behaviour", &format!("{yes}{follows}")),
            flags,
        )
    };
    let none = try_with("Item a.", "", &[]);
    assert_eq!(none.0, 1);
    assert!(none.2.contains("name the decision this item carries out (its title in DECISIONS.md, then its decisions/<name>.md file); a new rule gets its file and line first"), "{}", none.2);
    let unknown = try_with("Item b.", "Follows: DECISIONS 1234567abcdef\n", &[]);
    assert_eq!(unknown.0, 1, "{}", unknown.2);
    let missing = try_with("Item c.", "Follows: DECISIONS Rule two\n", &[]);
    assert_eq!(missing.0, 1, "{}", missing.2);
    let by_sha = try_with("Item d.", &format!("Follows: DECISIONS {sha}\n"), &[]);
    assert_eq!(by_sha.0, 0, "{}", by_sha.2);
    let by_title = try_with("Item e.", "Follows: DECISIONS \"Rule one\"\n", &[]);
    assert_eq!(by_title.0, 0, "{}", by_title.2);
    fs::create_dir_all(w.clone.join("decisions")).unwrap();
    fs::write(w.clone.join("decisions/rule-three.md"), "# Rule three.\n").unwrap();
    git(&w.clone, &["add", "-A"]);
    git(
        &w.clone,
        &["commit", "-q", "-m", "a Then in a decision file"],
    );
    let file_sha = git(&w.clone, &["rev-parse", "--short", "HEAD"]);
    let by_file = try_with("Item h.", &format!("Follows: DECISIONS {file_sha}\n"), &[]);
    assert_eq!(by_file.0, 0, "a commit of decisions/ counts: {}", by_file.2);
    let forced = try_with("Item f.", "", &["--force"]);
    assert_eq!(forced.0, 0, "{}", forced.2);
    let fix = add(&w, &bug("A fix."), &[]);
    assert_eq!(fix.0, 0, "{}", fix.2);
}

#[test]
fn a_bug_item_with_a_false_follows_line_is_refused() {
    let w = ready("add-bug-follows-bad");
    let _ = decided(&w);
    let bad = add(
        &w,
        &item(
            "Bug with false follows.",
            "S",
            "bug",
            "Follows: DECISIONS \"No such rule\"\n",
        ),
        &[],
    );
    assert_eq!(bad.0, 1, "{}", bad.2);
    assert!(
        bad.2.contains("a bug item takes no Follows line"),
        "{}",
        bad.2
    );
    assert!(
        !w.q.pairs
            .root
            .join("bugs/bug-with-false-follows.json")
            .exists(),
        "refused bug item was queued"
    );
}

#[test]
fn a_bug_item_with_no_follows_line_is_queued() {
    let w = ready("add-bug-follows-none");
    let _ = decided(&w);
    let ok = add(&w, &item("Bug without follows.", "S", "bug", ""), &[]);
    assert_eq!(ok.0, 0, "{}", ok.2);
}

#[test]
fn a_bug_item_with_a_real_follows_line_is_refused() {
    let w = ready("add-bug-follows-good");
    let _ = decided(&w);
    let bad = add(
        &w,
        &item(
            "Bug with real follows.",
            "S",
            "bug",
            "Follows: DECISIONS \"Rule one\"\n",
        ),
        &[],
    );
    assert_eq!(bad.0, 1, "{}", bad.2);
    assert!(
        bad.2.contains("a bug item takes no Follows line"),
        "{}",
        bad.2
    );
    assert!(
        !w.q.pairs
            .root
            .join("bugs/bug-with-real-follows.json")
            .exists(),
        "refused bug item was queued"
    );
}

#[test]
fn an_app_item_with_a_valid_follows_line_is_still_queued() {
    let w = ready("add-app-follows-good");
    let _ = decided(&w);
    let ok = add(
        &w,
        &item(
            "App item with valid follows.",
            "S",
            "behaviour",
            "Follows: DECISIONS \"Rule one\"\nConfirmed: \"yes\"\n",
        ),
        &[],
    );
    assert_eq!(ok.0, 0, "{}", ok.2);
}

#[test]
fn a_confirmed_time_later_than_the_clock_is_refused() {
    use prw_dev::queue::checks::Checks;
    let text = |t: &str| {
        format!("**Told.** *(S · behaviour)* Words.\nConfirmed: \"yes\", the maintainer, {t}\n")
    };
    let line = "Confirmed says 17:22, and it is 17:18. Run date first and write that time.";
    assert_eq!(
        Checks::confirmed_ahead(&text("2026-11-12 17:22"), "2026-11-12 17:18").as_deref(),
        Some(line)
    );
    assert_eq!(
        Checks::confirmed_ahead(&text("2026-11-12 17:18"), "2026-11-12 17:18"),
        None
    );
    assert_eq!(
        Checks::confirmed_ahead(
            "**Told.** *(S · behaviour)* Confirmed: yes\n",
            "2026-11-12 17:18"
        ),
        None
    );
    let w = ready("ahead");
    let (code, _, err) = add(&w, &text("2999-01-01 00:00"), &["--force", "--dry-run"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("Confirmed says 2999-01-01 00:00"), "{err}");
}

fn topic(w: &World, name: &str, state: &str) {
    let folder = w.q.tools.join("topics");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join(format!("{name}.md")),
        format!("# {name}\n\nA line. State: {state}. Opened: 2026-11-19\n"),
    )
    .unwrap();
}

#[test]
fn an_item_takes_its_topics_priority_urgent_as_high() {
    let w = ready("add-high-topic");
    topic(&w, "a", "asking, urgent (a lane cannot build)");
    topic(&w, "b", "open, high (a red main)");
    let one = item("First fix.", "S", "bug", "Topic: dev/topics/a.md\n");
    let two = item("Second fix.", "S", "bug", "Topic: `dev/topics/b.md`\n");
    let first = add(&w, &one, &["--lane", "tools"]);
    assert_eq!(first.0, 0, "{first:?}");
    assert_eq!(add(&w, &two, &["--lane", "tools"]).0, 0);
    for id in ["first-fix", "second-fix"] {
        let read = w.q.pairs.read(&format!("tools/{id}.json")).unwrap();
        assert_eq!(
            (read.priority, read.priority_by.as_deref()),
            (Some(Priority::High), Some("queue-add")),
            "{id}"
        );
    }
    assert!(log(&w.q).contains("priority high: First fix. (by topic a)"));
}

#[test]
fn an_item_of_a_plain_or_missing_topic_is_medium() {
    let w = ready("add-plain-topic");
    topic(&w, "p", "open");
    let plain = item("Plain fix.", "S", "bug", "Topic: dev/topics/p.md\n");
    let gone = item("Lost fix.", "S", "bug", "Topic: dev/topics/none.md\n");
    let (code, out, _) = add(&w, &plain, &["--lane", "tools"]);
    assert_eq!(code, 0);
    assert!(!out.contains("priority"), "{out}");
    let (code, out, _) = add(&w, &gone, &["--lane", "tools"]);
    assert_eq!(code, 0);
    assert_eq!(out.matches("priority medium").count(), 1, "{out}");
    let read = w.q.pairs.read("tools/lost-fix.json").unwrap();
    assert_eq!(read.priority, Some(Priority::Medium));
}

#[test]
fn a_dev_tools_bug_goes_to_the_tools_lane_and_app_bugs_refuses_it() {
    let w = ready("add-dev-bug");
    let dev = item(
        "A board bug.",
        "S",
        "bug",
        "Files.\n- `dev/board-window/src/lane.rs`, `.claude/agents/item.md`.\n- `docs/development/dev-tools.md`.\n",
    );
    let (code, _, err) = add(&w, &dev, &["--lane", "bugs", "--force"]);
    assert_eq!(code, 1);
    assert!(err.contains("--lane tools"), "{err}");
    let (_, out, err) = add(&w, &dev, &["--dry-run"]);
    assert!(out.starts_with("tools place"), "{out}{err}");
    let mixed = item(
        "An app bug.",
        "S",
        "bug",
        "Files: `crates/prw/src/app.rs`, `dev/board-window/src/lane.rs`.\n",
    );
    for app in [mixed, bug("No files named.")] {
        let (_, out, err) = add(&w, &app, &["--dry-run"]);
        assert!(out.starts_with("bugs place"), "{out}{err}");
    }
}

#[test]
fn a_note_after_the_follows_title_or_commit_is_allowed() {
    let w = ready("add-follows-note");
    let sha = decided(&w);
    let yes = "Confirmed: the maintainer, 2026-11-09: \"yes\".\n";
    let try_with = |n: &str, follows: &str| {
        add(
            &w,
            &item(
                &format!("Item {n}."),
                "S",
                "behaviour",
                &format!("{yes}{follows}\n"),
            ),
            &[],
        )
    };
    for (n, follows) in [
        (
            "a",
            "Follows: DECISIONS \"Rule one (2026-11-09).\" Its Then holds this rule.".to_string(),
        ),
        (
            "b",
            "Follows: DECISIONS \"Rule one (2026-11-09)\". Its Then holds this rule.".to_string(),
        ),
        (
            "c",
            format!("Follows: DECISIONS {sha}, the Then of today under \"Rule one\"."),
        ),
        ("d", format!("Follows: DECISIONS {sha}; a note.")),
    ] {
        let got = try_with(n, &follows);
        assert_eq!(got.0, 0, "{follows}: {}", got.2);
    }
    for (n, follows) in [
        (
            "e",
            "Follows: DECISIONS \"Rule two\". Its Then holds this rule.".to_string(),
        ),
        ("f", "Follows: DECISIONS 1234567abcdef, a note.".to_string()),
    ] {
        let got = try_with(n, &follows);
        assert_eq!(got.0, 1, "{follows}: {}", got.2);
    }
}

#[test]
fn a_needs_line_it_cannot_read_is_refused() {
    let w = ready("add-needs");
    let with = |title: &str, line: &str| item(title, "S", "bug", line);
    for flags in [
        &["--lane", "tools"][..],
        &["--lane", "tools", "--force"][..],
    ] {
        let bad = add(&w, &with("Needy.", "Needs: some-id\n"), flags);
        assert_eq!(bad.0, 1, "{}", bad.2);
        assert!(bad.2.contains("Needs: item <id> done"), "{}", bad.2);
        assert!(bad.2.contains("Not read: Needs: some-id"), "{}", bad.2);
    }
    let dotted = add(
        &w,
        &with("Needy.", "- Needs: item some-id done\n"),
        &["--lane", "tools"],
    );
    assert_eq!(
        dotted.0, 1,
        "the reader takes no bulleted need: {}",
        dotted.2
    );
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    let needed = add(&w, &bug("Some id."), &["--lane", "tools"]);
    assert_eq!(needed.0, 0, "{}", needed.2);
    let good = add(
        &w,
        &with("Needy.", "Needs: item some-id done\n"),
        &["--lane", "tools"],
    );
    assert_eq!(good.0, 0, "{}", good.2);
    assert_eq!(
        json_of(&w.q, "tools/needy.json")["needs"],
        json!(["some-id"])
    );
    let waits = add(
        &w,
        &with("Waiting one.", "Waits: the maintainer's word\n"),
        &["--lane", "tools"],
    );
    assert_eq!(waits.0, 0, "{}", waits.2);
}

fn track(w: &World, paths: &[&str]) {
    for path in paths {
        let file = w.clone.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "words\n").unwrap();
    }
    git(&w.clone, &["add", "-A"]);
    git(&w.clone, &["commit", "-q", "-m", "track"]);
}

fn naming(words: &str) -> String {
    format!("**Named.** *(S · bug)* {words}\n")
}

#[test]
fn an_item_of_short_paths_is_refused_with_their_full_paths() {
    let w = ready("add-short-paths");
    track(
        &w,
        &[
            "dev/board-window/src/reader/queue.rs",
            "dev/board-window/src/queuecard.rs",
            "dev/board-window/src/loops/lanequeue.rs",
        ],
    );
    let text = naming("See `reader/queue.rs`, `queuecard.rs` and `loops/lanequeue.rs`.");
    let (code, _, err) = add(&w, &text, &["--lane", "tools"]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    for line in [
        "reader/queue.rs -> dev/board-window/src/reader/queue.rs",
        "queuecard.rs -> dev/board-window/src/queuecard.rs",
        "loops/lanequeue.rs -> dev/board-window/src/loops/lanequeue.rs",
    ] {
        assert!(err.lines().any(|l| l == line), "{line}: {err}");
    }
}

#[test]
fn an_item_with_no_path_is_refused_and_force_queues_it() {
    let w = ready("add-no-path");
    let text = naming("Words only.");
    let (code, _, err) = add(&w, &text, &["--lane", "tools"]);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.contains("Write each path in full from the repo root"),
        "{err}"
    );
    assert_eq!(files(&w.q, "tools"), Vec::<String>::new());
    let forced = add(&w, &text, &["--lane", "tools", "--force"]);
    assert_eq!(forced.0, 0, "{}", forced.2);
}

#[test]
fn an_item_with_a_full_path_is_queued() {
    let w = ready("add-full-path");
    track(&w, &["dev/board-window/src/reader/queue.rs"]);
    let text = naming("See `dev/board-window/src/reader/queue.rs`.");
    let (code, _, err) = add(&w, &text, &["--lane", "tools"]);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn a_short_path_of_two_files_lists_both() {
    let w = ready("add-two-files");
    track(&w, &["dev/a/x.rs", "dev/b/x.rs"]);
    let (code, _, err) = add(&w, &naming("See x.rs."), &["--lane", "tools"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("x.rs -> dev/a/x.rs, dev/b/x.rs"), "{err}");
}
