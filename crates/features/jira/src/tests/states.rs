use super::*;

/// A text the check flags is a failure; a sentence over 25 words or an AI tell is one.
fn passes(name: &str, text: &str) {
    let (lines, flagged) = prw_writing::Check { path: name, text }.report();
    assert!(
        !flagged,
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
