use super::*;

#[test]
fn a_review_is_told_its_folder_is_no_checkout_and_which_repo_to_name() {
    let words = first_words(
        ("api", "ghe.acme.test/acme/api"),
        "7",
        "abcdef0123",
        (false, &[]),
    );
    assert!(words.contains("not a git repo"));
    assert!(words.contains("-R ghe.acme.test/acme/api"));
    assert!(words.contains("prw read pr api 7 file <path>"));
    assert!(!words.contains("{repo}"));
}
