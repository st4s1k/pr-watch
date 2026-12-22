use prw_core::githost::MockGitHost;

use super::*;

fn passes(name: &str, text: &str) {
    let (lines, faults) = prw_writing::Check { path: name, text }.report();
    assert!(
        !faults.any(),
        "{name} fails the writing check:\n{}",
        lines.join("\n")
    );
}

#[test]
fn every_word_prw_writes_in_jira_passes_the_writing_check() {
    passes("the For QA heading", crate::qa::HEADING);
    for (name, text) in [("open", OPEN), ("closed", CLOSED), ("unknown", UNKNOWN)] {
        passes(name, text);
    }
    passes("merged", &StatusTable::merged("1a2b3c4d5e6f"));
    assert_eq!(StatusTable::merged("1a2b3c4d5e6f"), "Merged (`1a2b3c4`)");
    passes("merged with no commit", MERGED);
}

#[test]
fn each_state_cell_is_read_from_github_and_says_unknown_with_no_gh() {
    let table = "| Pull request | State |\n|---|---|\n| [p #3](https://github.com/acme/p/pull/3) | Open |\n";
    let mut reads = MockGitHost::new();
    reads.expect_state().returning(|_, _| PrState::Merged {
        sha: "abcdef12".into(),
    });
    let filled = StatusTable::of(table, Some(&reads)).filled();
    assert!(filled.contains("| Merged (`abcdef1`) |"), "{filled}");
    let blind = StatusTable::of(table, None).filled();
    assert!(blind.contains("| Unknown |"), "{blind}");
}
