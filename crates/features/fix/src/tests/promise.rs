use super::*;

#[test]
fn each_word_of_a_later_action_is_a_promise() {
    for text in [
        "Fixed in the next push.",
        "It will be done.",
        "It will reword the subject.",
        "Done before merge.",
        "I will do it later.",
        "I'll rename it.",
        "I\u{2019}ll rename it.",
        "The message gets reworded.",
        "THE MESSAGE GETS REWORDED!",
    ] {
        assert!(Promise::of(text), "{text}");
    }
}

#[test]
fn a_reply_that_says_what_is_done_is_no_promise() {
    for text in [
        "Moved the enum to its own file.",
        "Reworded the commit message.",
        "The latest push has it.",
        "Renamed it in the next file.",
    ] {
        assert!(!Promise::of(text), "{text}");
    }
}

#[test]
fn a_promise_with_nothing_staged_is_refused_and_staged_work_keeps_it() {
    let said = Some("Fixed in the next push.");
    let refused = Promise::kept_to(said, || Ok(false)).unwrap_err();
    assert!(refused.line.contains("--message-file"), "{}", refused.line);
    assert!(Promise::kept_to(said, || Ok(true)).is_ok());
    assert!(Promise::kept_to(Some("Moved it."), || unreachable!()).is_ok());
    assert!(Promise::kept_to(None, || unreachable!()).is_ok());
}
