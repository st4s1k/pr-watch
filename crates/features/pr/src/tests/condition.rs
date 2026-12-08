use super::*;

const WHAT: &str = "Hold until the bootstrap job has run on dev and staging.
- Bootstrap job ran on dev | gh run list --workflow bootstrap --env dev -L 1
- Bootstrap job ran on staging | https://example.invalid/runs/43
- Fix for the job failure merged | | app#197
- Columns filled | select count(*) from cols where filled is null";

#[test]
fn every_line_after_the_first_is_a_condition_with_its_check_and_its_pr() {
    let all = Condition::all_in(WHAT);
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].text, "Bootstrap job ran on dev");
    assert_eq!(
        all[0].check,
        "gh run list --workflow bootstrap --env dev -L 1"
    );
    assert!(!all[0].is_link(), "a command");
    assert!(all[1].is_link(), "a link");
    assert_eq!(
        (all[2].check.as_str(), all[2].pr.as_deref()),
        ("", Some("app#197"))
    );
    assert_eq!(all[3].pr, None);
}

#[test]
fn a_what_with_no_condition_line_gives_none() {
    assert_eq!(Condition::all_in("which markets count as void?"), []);
    assert_eq!(Condition::all_in("- a first line is never a condition"), []);
}

#[test]
fn a_third_field_that_is_no_pr_names_none_and_the_text_names_each_pr() {
    let one = Condition::parse("- Fix in app#197, then web#12. | | soon").unwrap();
    assert_eq!(one.pr, None);
    assert_eq!(one.named(), ["app#197", "web#12"]);
}

#[test]
fn a_piped_check_is_kept_whole() {
    let piped = Condition::parse("- Job ran | gh run list | head -1").unwrap();
    assert_eq!(
        (piped.check.as_str(), piped.pr),
        ("gh run list | head -1", None)
    );
    let with_pr = Condition::parse("- Job ran | gh run list | head -1 | app#197").unwrap();
    assert_eq!(
        (with_pr.check.as_str(), with_pr.pr.as_deref()),
        ("gh run list | head -1", Some("app#197"))
    );
}
