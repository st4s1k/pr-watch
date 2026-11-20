use super::*;

#[test]
fn a_review_is_told_its_folder_is_no_checkout_and_which_repo_to_name() {
    let words = Start::first_words(
        "api",
        "ghe.acme.test/acme/api",
        "7",
        "abcdef0123",
        false,
        &[],
    );
    assert!(words.contains("not a git repo"));
    assert!(words.contains("-R ghe.acme.test/acme/api"));
    assert!(words.contains("prw read pr api 7 file <path>"));
    assert!(!words.contains("{repo}"));
}

#[test]
fn a_pass_is_reported_after_ten_minutes_once() {
    assert!(!Start::fault_due(0, FAULT_WAIT - 60, None), "9 minutes");
    assert!(Start::fault_due(0, FAULT_WAIT + 60, None), "11 minutes");
    assert!(
        !Start::fault_due(0, FAULT_WAIT + 180, Some(0)),
        "reported already"
    );
    assert!(
        Start::fault_due(1000, 1000 + FAULT_WAIT + 60, Some(0)),
        "a newer pass"
    );
}
