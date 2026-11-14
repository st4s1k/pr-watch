use super::*;

#[test]
fn a_move_question_names_its_repo() {
    assert_eq!(
        Answer::move_target("Move to orders?"),
        Some("orders".into())
    );
    assert_eq!(Answer::move_target("Which repo?"), None);
}
