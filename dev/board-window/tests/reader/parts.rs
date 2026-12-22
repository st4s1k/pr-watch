use prw_dev::reader::parts::*;
use prw_dev::reader::priorityneeds::lifted_of;
use serde_json::Value;
use std::collections::HashMap;

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

fn texts(v: &Value) -> HashMap<String, String> {
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, t)| (k.clone(), t.as_str().unwrap().to_string()))
        .collect()
}

#[test]
fn the_shared_need_cases() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/needs-on-parts.json");
    let all: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for c in all["unmet"].as_array().unwrap() {
        let (done, texts) = (strings(&c["done"]), texts(&c["texts"]));
        let got = unmet(
            &strings(&c["needs"]),
            |id| done.iter().any(|d| d == id),
            |id| texts.get(id).cloned(),
        );
        assert_eq!(got, strings(&c["unmet"]), "{}", c["name"]);
    }
    for c in all["lifted"].as_array().unwrap() {
        let items = texts(&c["texts"]).into_iter().map(|(id, md)| {
            let needs = md
                .lines()
                .filter_map(|l| l.strip_prefix("Needs: item ")?.strip_suffix(" done"))
                .map(String::from)
                .collect();
            (id, (needs, md))
        });
        assert_eq!(
            lifted_of(
                &strings(&c["marked"]),
                &items.collect::<std::collections::HashMap<_, _>>()
            ),
            strings(&c["lifted"]),
            "{}",
            c["name"]
        );
    }
}

#[test]
fn the_part_in_hand_follows_the_highest_built_part() {
    let md = "Built in 8 parts: (1) the oak; (2) the elm.\nPart 1 built 2026-10-27: the oak.\nPart 2 built 2026-10-28: the elm.\n\
        Part 4, first slice built 2026-10-30. c.\n";
    let p = parts_of(md).unwrap();
    assert_eq!(
        (p.total, p.built, p.next.as_ref().map(|n| n.n)),
        (Some(8), 2, Some(3))
    );
    assert_eq!(
        in_flight("The tools move: all of them", md, None),
        "The tools move, part 3 of 8"
    );
    assert_eq!(parts_of(&format!("{md}{md}")), parts_of(md));
    let p = parts_of(&format!("{md}Next, part 2: the ash.\n")).unwrap();
    assert_eq!(
        p.next,
        Some(Part {
            n: 3,
            words: String::new()
        })
    );
    assert_eq!(
        parts_of("Tests: an item \"Built in 3 parts\" with two lines is done."),
        None
    );
    assert_eq!(parts_left("Built in five parts.\nPart 1 built.\n"), 4);
}

#[test]
fn a_need_reads_as_an_id_and_a_part() {
    assert_eq!(need_of("x#5"), ("x", Some(5)));
    assert_eq!(need_of("x"), ("x", None));
    assert!(
        is_need("x#5")
            && is_need("x-1")
            && !is_need("x#05")
            && !is_need("x#0")
            && !is_need("x#")
            && !is_need("#5")
    );
}

#[test]
fn the_lines_read_done_hand_and_to_come() {
    let md = "Built in 3 parts: (1) the oak; (2) the elm; (3) the ash.\n\
        Part 1 built 2026-10-27: the oak legs.\n\
        Part 4, first slice built 2026-10-30: ignored.\n";
    assert_eq!(
        lines_of(md),
        vec![
            PartLine {
                n: 1,
                mark: PartMark::Done,
                when: "10-27".into(),
                commit: String::new(),
                words: "the oak legs".into(),
                size: String::new(),
                at: 0,
            },
            PartLine {
                n: 2,
                mark: PartMark::Hand,
                when: String::new(),
                commit: String::new(),
                words: "the elm".into(),
                size: String::new(),
                at: 0,
            },
            PartLine {
                n: 3,
                mark: PartMark::ToCome,
                when: String::new(),
                commit: String::new(),
                words: "the ash".into(),
                size: String::new(),
                at: 0,
            },
        ]
    );
    assert_eq!(lines_of("Why: a plain item with no parts.\n"), []);
}

#[test]
fn a_part_with_no_title_has_empty_words() {
    let md =
        "Built in 4 parts:\n(1) the oak; (2) the elm.\nWhy: the rest has no numbered titles.\n";
    assert_eq!(
        lines_of(md),
        vec![
            PartLine {
                n: 1,
                mark: PartMark::Hand,
                when: String::new(),
                commit: String::new(),
                words: "the oak".into(),
                size: String::new(),
                at: 0,
            },
            PartLine {
                n: 2,
                mark: PartMark::ToCome,
                when: String::new(),
                commit: String::new(),
                words: "the elm".into(),
                size: String::new(),
                at: 0,
            },
            PartLine {
                n: 3,
                mark: PartMark::ToCome,
                when: String::new(),
                commit: String::new(),
                words: String::new(),
                size: String::new(),
                at: 0,
            },
            PartLine {
                n: 4,
                mark: PartMark::ToCome,
                when: String::new(),
                commit: String::new(),
                words: String::new(),
                size: String::new(),
                at: 0,
            },
        ]
    );
}

#[test]
fn a_title_reads_from_a_plain_number_list_or_a_part_line() {
    let words = |md: &str| {
        lines_of(md)
            .into_iter()
            .map(|l| l.words)
            .collect::<Vec<_>>()
    };
    let md = "Built in 4 parts: 1 the oak (leaves, bark); 2 the elm; 3 the ash; 4 the fir. Why: 2 more reasons.\n\
        Part 1 built 2026-10-27.\nPart 2 built 2026-10-28: the elm legs.\n";
    assert_eq!(
        words(md),
        [
            "the oak (leaves, bark)",
            "the elm legs",
            "the ash",
            "the fir"
        ]
    );
    let md = "Built in 3 parts.\nPart 1 built 2026-10-27.\nPart 2: the elm\nPart 3: the ash.\n";
    assert_eq!(words(md), ["", "the elm", "the ash"]);
}

#[test]
fn the_part_in_hand_is_the_one_after_the_last_built() {
    assert_eq!(Parts::hand("Plain words, no parts."), 1);
    assert_eq!(
        Parts::hand("Built in 3 parts: (1) one; (2) two; (3) three."),
        1
    );
    assert_eq!(Parts::hand("Built in 3 parts: (1) one; (2) two; (3) three.\nPart 1 built 2026-11-24: one.\nPart 2 built 2026-11-24: two."), 3);
}

#[test]
fn two_built_notes_on_one_line_each_keep_their_words() {
    let md = "Built in 3 parts.\nPart 1 built 2026-11-25 (abc1234): the oak. Part 2 built 2026-11-26: the elm. Next, part 3: the ash.\n";
    assert_eq!(built_words(md, 1).as_deref(), Some("the oak"));
    assert_eq!(built_words(md, 2).as_deref(), Some("the elm"));
}

#[test]
fn the_names_come_only_from_the_built_in_line() {
    let md = include_str!("../../fixtures/parts-list-2026-11-26.md");
    let words: Vec<String> = lines_of(md).into_iter().map(|l| l.words).collect();
    assert_eq!(words, ["the cleanup", "the check"]);
    let words: Vec<String> = lines_of("Built in 3 parts: (1) a; (2) b; (3) c.\nThen; (4) d.\n")
        .into_iter()
        .map(|l| l.words)
        .collect();
    assert_eq!(words, ["a", "b", "c"]);
}

#[test]
fn the_list_holds_no_more_names_than_the_total() {
    assert_eq!(
        lines_of("Built in 2 parts: (1) a; (2) b; (3) c.\n").len(),
        2
    );
}

#[test]
fn a_plan_names_the_size_of_each_part_in_its_heading() {
    let plan = "shared\n## Part 1 (S): a\nA\n### Part 2 (XL): b\n## Part 3: c\n## Part 4 (huge): d";
    let sizes: Vec<(u32, String)> = plan_parts(plan)
        .into_iter()
        .map(|p| (p.n, p.size))
        .collect();
    assert_eq!(
        sizes,
        vec![
            (1, "S".to_string()),
            (2, "XL".to_string()),
            (3, String::new()),
            (4, String::new()),
        ]
    );
}

#[test]
fn a_running_build_s_title_names_no_part() {
    let md = |built: u32| {
        let next = built + 1;
        format!("Built in 13 parts.\nPart {built} built 2026-10-27.\nNext, part {next}: the top.\n")
    };
    let title = "The oak table is sanded";
    assert_eq!(running(title, &md(5)), title);
    assert_eq!(
        running(title, &md(12)),
        "The oak table is sanded, part 13 of 13: the top"
    );
}

fn marks(md: &str) -> Vec<PartMark> {
    lines_of(md).into_iter().map(|l| l.mark).collect()
}

fn built_and_hand(md: &str) -> (u32, u32) {
    let p = parts_of(md).unwrap();
    (p.built, p.hand_n())
}

#[test]
fn the_repos_item_reads_built_4_next_5() {
    use PartMark::{Done, Hand, ToCome};
    let md = "Built in 6 parts: 1 mockup of the frame (built); 2 IntelliJ frame with no tabs (built); 3 standalone windows and Mac menus (built); 4 drag tool buttons (built); 5 The Repos button is the first button of the right icon bar by default; 6 Review queue ux-check, user docs and window pictures.\n\
        Next, part 5: The Repos button is the first button of the right icon bar by default.\n";
    assert_eq!(built_and_hand(md), (4, 5));
    assert_eq!(Parts::hand(md), 5);
    assert_eq!(parts_left(md), 2);
    assert_eq!(marks(md), [Done, Done, Done, Done, Hand, ToCome]);
    assert_eq!(lines_of(md)[0].words, "mockup of the frame");
}

#[test]
fn built_marks_with_no_next_line() {
    let md = "Built in 4 parts: 1 the oak (built); 2 the elm (built); 3 the ash; 4 the fir.\n";
    assert_eq!(built_and_hand(md), (2, 3));
    assert_eq!(marks(md)[2], PartMark::Hand);
}

#[test]
fn both_mark_kinds_mixed() {
    let md = "Built in 3 parts: 1 the oak (built); 2 the elm (built); 3 the ash.\n\
        Part 1 built 2026-11-20: legs.\n";
    assert_eq!(built_and_hand(md), (2, 3));
    let first = &lines_of(md)[0];
    assert_eq!(
        (first.words.as_str(), first.when.as_str()),
        ("legs", "11-20")
    );
}

#[test]
fn a_next_line_not_above_built_is_ignored() {
    let md = "Built in 5 parts.\nPart 3 built 2026-11-20: x.\nNext, part 2: x\n";
    assert_eq!(built_and_hand(md), (3, 4));
}

#[test]
fn quoted_marks_do_not_count() {
    let md = "Built in 2 parts.\nIt read \"Part 3 built 2026-11-20: x\" there, \u{201c}Next, part 2: y\u{201d} and `Part 2 built`.\n> Part 2 built 2026-11-20: x\n```\nPart 3 built 2026-11-20: x\n```\n";
    assert_eq!(built_and_hand(md), (0, 1));
}

#[test]
fn a_built_line_keeps_its_code_names() {
    let md = "Built in 2 parts.\nPart 1 built 2026-11-20: the `Clock` seam.\n";
    assert_eq!(built_words(md, 1).as_deref(), Some("the `Clock` seam"));
}

#[test]
fn no_list_and_no_mark_gives_no_parts() {
    let md = "Why: a plain item.\n";
    assert_eq!(parts_of(md), None);
    assert_eq!(lines_of(md), []);
}

#[test]
fn a_total_in_backticks_is_not_the_total() {
    let md = "Part 1 reads `Built in 5 parts: 1 legs; 2 top.` as an example.\n\
        Built in 4 parts: (1) legs; (2) top; (3) drawer; (4) doors.\n";
    assert_eq!(parts_of(md).unwrap().total, Some(4));
    assert_eq!(titles_of(md), ["legs", "top", "drawer", "doors"]);
    assert_eq!(
        list_line(md),
        "Built in 4 parts: (1) legs; (2) top; (3) drawer; (4) doors."
    );
}

#[test]
fn split_and_join_parts_use_standalone_part_markers() {
    let parts = vec![
        "Part 1\nBody one.\n```\nPart 2\n```\n".to_string(),
        "Body two.\n".to_string(),
        "Body three.\n".to_string(),
    ];
    let joined = join_parts(&parts);
    assert_eq!(
        joined,
        "Part 1\nBody one.\n```\nPart 2\n```\n\nPart 2\n\nBody two.\n\nPart 3\n\nBody three.\n"
    );
    assert_eq!(split_parts(&joined), parts);
    assert_eq!(
        total_of_item("Built in 3 parts: (1) a; (2) b; (3) c.\n"),
        Some(3)
    );
    assert_eq!(total_of_item("Plain words.\n"), None);
}
