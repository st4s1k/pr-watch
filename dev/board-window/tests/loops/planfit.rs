use prw_dev::loops::pick::Pick;
use prw_dev::loops::planfit::PlanFit;
use std::fmt::Write as _;

const LIST: &str = "**Parts.** *(M · bug)* Built in 3 parts: 1 a; 2 b; 3 c.";
const PLAN: &str = "shared `dev/x/all.rs`\n## Part 1: a\nA1 `dev/x/one.rs:12`\n## Part 2: b\nB2 `dev/x/two.rs`\n## Part 3: c\nC3";

fn part(n: u32) -> PlanFit {
    let mut text = LIST.to_string();
    (1..n).for_each(|k| {
        let _ = write!(text, "\nPart {k} built 2026-11-26: x.");
    });
    PlanFit::of(&Pick {
        title: "Parts: the plan".into(),
        text,
        size: "M".into(),
        ..Pick::default()
    })
}

fn kept() -> String {
    PlanFit::kept("abcdef123", LIST, "a.txt")
}

fn misfit(fit: &PlanFit, plan: &str, beside: &str, said: Option<Vec<&str>>) -> String {
    let said: Option<Vec<String>> = said.map(|s| s.iter().map(ToString::to_string).collect());
    fit.misfit(plan, beside, &mut |sha, paths| {
        assert_eq!(sha, "abcdef123");
        assert_eq!(paths, ["dev/x/all.rs", "dev/x/two.rs"]);
        said.clone()
    })
}

#[test]
fn a_plan_fits_when_nothing_under_its_part_changed() {
    let own = vec!["Parts, part 1: a", "Parts, part 2: b"];
    assert_eq!(misfit(&part(2), PLAN, &kept(), Some(own)), "");
    assert_eq!(PlanFit::answer(&kept()), "a.txt");
    assert_eq!(
        PlanFit::beside("/t/plans/x-parts.md"),
        "/t/plans/x-parts.base"
    );
}

#[test]
fn a_plan_without_the_parts_section_does_not_fit() {
    assert_eq!(
        misfit(&part(2), "one plan, no parts", &kept(), Some(vec![])),
        "the plan has no section for part 2"
    );
}

#[test]
fn a_changed_part_list_does_not_fit() {
    let beside = PlanFit::kept("abcdef123", "Built in 2 parts: 1 a; 2 b.", "a.txt");
    assert_eq!(
        misfit(&part(2), PLAN, &beside, Some(vec![])),
        "the item's part list changed since the plan"
    );
    assert_eq!(
        misfit(&part(2), PLAN, "", Some(vec![])),
        "no commit is kept beside the plan"
    );
}

#[test]
fn a_named_file_changed_by_another_item_does_not_fit() {
    let said = vec!["Parts, part 1: a", "Another item: its fix"];
    assert_eq!(
        misfit(&part(2), PLAN, &kept(), Some(said)),
        "dev/x/all.rs, dev/x/two.rs changed since the plan, in \"Another item: its fix\""
    );
}

#[test]
fn a_lost_commit_does_not_fit() {
    assert_eq!(
        misfit(&part(2), PLAN, &kept(), None),
        "the plan's commit abcdef1 is not in this repo"
    );
}

#[test]
fn the_files_checked_are_the_shared_notes_and_the_parts_not_yet_built() {
    let mut asked = vec![];
    let said = Some(vec![]);
    for n in [1, 3] {
        part(n).misfit(PLAN, &kept(), &mut |_, paths| {
            asked.push(paths.to_vec());
            said.clone()
        });
    }
    assert_eq!(
        asked,
        [
            vec!["dev/x/all.rs", "dev/x/one.rs", "dev/x/two.rs"],
            vec!["dev/x/all.rs"]
        ]
    );
}

#[test]
fn parts_built_but_not_shipped_set_the_part_to_build_next() {
    let mut fit = part(1);
    let said: Vec<String> = [
        "Parts, part 2: b",
        "Parts, part 1: a",
        "Other, part 5: z",
        "x",
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    fit.after_built(&said);
    assert_eq!(fit.n, 3);
    let mut none = part(2);
    none.after_built(&[]);
    assert_eq!(none.n, 2);
}

#[test]
fn a_plan_fits_when_part_one_moves_to_done() {
    let built_mark = PlanFit::of(&Pick {
        title: "Parts: the plan".into(),
        text: "**Parts.** *(M · bug)* Built in 3 parts: 1 a (built); 2 b; 3 c.\nPart 1 built 2026-11-26: x.".into(),
        size: "M".into(),
        ..Pick::default()
    });
    assert_eq!(misfit(&built_mark, PLAN, &kept(), Some(vec![])), "");

    let dropped_first = PlanFit::of(&Pick {
        title: "Parts: the plan".into(),
        text: "**Parts.** *(M · bug)* Built in 3 parts: 2 b; 3 c.\nPart 1 built 2026-11-26: x."
            .into(),
        size: "M".into(),
        ..Pick::default()
    });
    assert_eq!(misfit(&dropped_first, PLAN, &kept(), Some(vec![])), "");

    let changed_remaining = PlanFit::of(&Pick {
        title: "Parts: the plan".into(),
        text: "**Parts.** *(M · bug)* Built in 3 parts: 1 a (built); 2 b; 3 d.\nPart 1 built 2026-11-26: x.".into(),
        size: "M".into(),
        ..Pick::default()
    });
    assert_eq!(
        misfit(&changed_remaining, PLAN, &kept(), Some(vec![])),
        "the item's part list changed since the plan"
    );

    let changed_total = PlanFit::of(&Pick {
        title: "Parts: the plan".into(),
        text: "**Parts.** *(M · bug)* Built in 4 parts: 1 a (built); 2 b; 3 c; 4 d.\nPart 1 built 2026-11-26: x.".into(),
        size: "M".into(),
        ..Pick::default()
    });
    assert_eq!(
        misfit(&changed_total, PLAN, &kept(), Some(vec![])),
        "the item's part list changed since the plan"
    );
}
