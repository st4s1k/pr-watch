use super::*;

const LIST: &str = "**Parts.** *(M · bug)* Built in 3 parts: 1 a; 2 b; 3 c.";
const PLAN: &str = "shared `dev/x/all.rs`\n## Part 1: a\nA1 `dev/x/one.rs:12`\n## Part 2: b\nB2 `dev/x/two.rs`\n## Part 3: c\nC3";

fn part(n: u32) -> PlanFit {
    let mut text = LIST.to_string();
    (1..n).for_each(|k| text += &format!("\nPart {k} built 2026-11-26: x."));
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
    let said: Option<Vec<String>> = said.map(|s| s.iter().map(|s| s.to_string()).collect());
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
fn a_part_gets_the_shared_notes_and_its_own_section() {
    assert_eq!(
        part(2).section(PLAN),
        "shared `dev/x/all.rs`\n## Part 2: b\nB2 `dev/x/two.rs`"
    );
    assert_eq!(
        part(3).section(PLAN),
        "shared `dev/x/all.rs`\n## Part 3: c\nC3"
    );
    assert_eq!(part(1).section("one plan"), "one plan");
}

#[test]
fn a_part_takes_its_size_from_its_heading_and_else_the_items() {
    let plan = "shared\n## Part 1 (S): a\nA1\n## Part 2 (L): b\nB2\n## Part 3: c\nC3";
    assert_eq!(part(1).size_of(&part(1).section(plan), "XL"), "S");
    assert_eq!(part(2).size_of(&part(2).section(plan), "XL"), "L");
    assert_eq!(part(3).size_of(&part(3).section(plan), "XL"), "XL");
    assert_eq!(part(2).size_of("no parts here", "XL"), "XL");
}

#[test]
fn a_one_part_item_keeps_its_size() {
    let one = PlanFit::of(&Pick {
        text: "**One.** *(XL · bug)* x".into(),
        size: "XL".into(),
        ..Pick::default()
    });
    assert_eq!(one.size_of("## Part 1 (S): a", "XL"), "XL");
}
