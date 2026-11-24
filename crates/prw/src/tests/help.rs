use super::*;

#[test]
fn help_knows_a_listed_word_and_a_switch_and_leaves_out_the_old_and_the_checkout_presses() {
    for word in ["version", "report", "writing", "auto-fix-on"] {
        assert!(
            Help { words: &[word] }.answer().is_ok(),
            "{word} has no help"
        );
    }
    for word in [
        "nope",
        "not-mine",
        "comment",
        "change-done",
        "checkout-keep",
        "checkout-throw",
    ] {
        assert!(Help { words: &[word] }.answer().is_err(), "{word} has help");
    }
    let line = Help { words: &["nope"] }.unknown();
    assert!(
        line.starts_with("nope is not a word of prw: version, db, paths, "),
        "{line}"
    );
    assert!(
        line.ends_with(", watch, update, writing, and the switches `<id>-on` and `<id>-off`"),
        "{line}"
    );
}

#[test]
fn a_session_s_help_names_its_own_kind_in_the_words_line() {
    let line = Help {
        words: &["resolve"],
    }
    .answer_for(Some("review"))
    .unwrap();
    assert!(line.contains("`prw guard words review`"), "{line}");
    assert!(!line.contains("<kind>"), "{line}");
    let line = Help {
        words: &["version"],
    }
    .answer_for(None)
    .unwrap();
    assert!(line.contains("`prw guard words <kind>`"), "{line}");
}

#[test]
fn bare_help_names_the_words_of_the_session_s_own_kind() {
    for words in [&[][..], &["help"][..], &["-h"][..]] {
        let said = Help { words }.answer_for(Some("build")).unwrap();
        assert!(said.starts_with("Your words:\n- `prw step"), "{said}");
    }
    let said = Help { words: &["help"] }.answer_for(None).unwrap();
    assert!(
        said.contains("is not a word of prw") || said.contains("version, db"),
        "{said}"
    );
}

#[test]
fn a_chat_s_help_says_what_its_words_do_and_names_no_word_list() {
    for word in ["ticket-draft", "ticket-reopen", "ticket-start", "sessions"] {
        let said = Help { words: &[word] }.answer_for(Some("chat")).unwrap();
        assert!(
            !said.contains("prw guard words"),
            "a chat has no list of words: {said}"
        );
        assert!(
            !said.contains("a word of prw."),
            "{word} says what it does: {said}"
        );
    }
    let said = Help {
        words: &["version"],
    }
    .answer_for(Some("mine"))
    .unwrap();
    assert!(!said.contains("prw guard words"), "{said}");
}
