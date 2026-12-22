use super::HistoryTries;

#[test]
fn each_source_is_asked_once_in_a_round_and_again_in_the_next() {
    let tries = HistoryTries::default();

    assert!(tries.github.first_in(0));
    assert!(!tries.github.first_in(0));
    assert!(tries.github.first_in(1_763_300_000));
    assert!(!tries.github.first_in(1_763_300_000));

    assert!(tries.jira.first_in(1_763_300_000));
    assert!(!tries.jira.first_in(1_763_300_000));
}
