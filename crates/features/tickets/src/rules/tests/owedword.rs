use prw_sessions::wait::Wait;

use super::*;

#[test]
fn a_word_that_was_typed_is_cleared_and_one_that_waits_is_kept() {
    for (word, about) in [
        (OwedWord::Finish, "finishing"),
        (OwedWord::YoursAgain, "yours again"),
        (OwedWord::PlanAgain, "yours again"),
    ] {
        assert_eq!(
            word.on_heard("PRJ-2", &Heard::Typed("s1".into())),
            OwedOutcome::Clear(format!("PRJ-2: {about}: session s1 told"))
        );
        assert_eq!(
            word.on_heard("PRJ-2", &Heard::Waits("s1".into(), Wait::Approval)),
            OwedOutcome::Keep(format!(
                "PRJ-2: {about}: session s1 waits for your approval in its window, told after"
            ))
        );
    }
    assert_eq!(
        OwedOutcome::not_told("PRJ-2", "boom"),
        OwedOutcome::NotTold("PRJ-2: the session was not told: boom".into())
    );
}

#[test]
fn only_the_words_that_say_yours_again_ask_whose_the_ticket_is() {
    assert!(!OwedWord::Finish.only_while_yours());
    assert!(OwedWord::YoursAgain.only_while_yours());
    assert!(OwedWord::PlanAgain.only_while_yours());
}

#[test]
fn each_word_is_owed_at_its_own_step() {
    assert_eq!(OwedWord::Finish.owed_at(), Step::Finishing);
    assert_eq!(OwedWord::YoursAgain.owed_at(), Step::Pr);
    assert_eq!(OwedWord::PlanAgain.owed_at(), Step::Plan);
}
