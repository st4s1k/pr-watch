use prw_cli::help::Help;

use super::*;

#[test]
fn help_knows_a_listed_word_and_a_switch_and_leaves_out_the_old_and_the_checkout_presses() {
    for word in ["version", "report", "writing", "auto-fix-on"] {
        assert!(
            Help {
                list: &OwnWords::LIST,
                words: &[word]
            }
            .answer()
            .is_ok(),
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
        assert!(
            Help {
                list: &OwnWords::LIST,
                words: &[word]
            }
            .answer()
            .is_err(),
            "{word} has help"
        );
    }
    let line = Help {
        list: &OwnWords::LIST,
        words: &["nope"],
    }
    .unknown();
    assert!(
        line.starts_with("nope is not a word of ticket-workflow: version, db, paths, "),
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
        list: &OwnWords::LIST,
        words: &["resolve"],
    }
    .answer_for(Some("review"))
    .unwrap();
    assert!(
        line.contains("`ticket-workflow guard words review`"),
        "{line}"
    );
    assert!(!line.contains("<kind>"), "{line}");
    let line = Help {
        list: &OwnWords::LIST,
        words: &["version"],
    }
    .answer_for(None)
    .unwrap();
    assert!(
        line.contains("`ticket-workflow guard words <kind>`"),
        "{line}"
    );
}

#[test]
fn bare_help_names_the_words_of_the_session_s_own_kind() {
    for words in [&[][..], &["help"][..], &["-h"][..]] {
        let said = Help {
            list: &OwnWords::LIST,
            words,
        }
        .answer_for(Some("build"))
        .unwrap();
        assert!(
            said.starts_with("Your words:\n- `ticket-workflow step"),
            "{said}"
        );
    }
    let said = Help {
        list: &OwnWords::LIST,
        words: &["help"],
    }
    .answer_for(None)
    .unwrap();
    assert!(
        said.contains("is not a word of ticket-workflow") || said.contains("version, db"),
        "{said}"
    );
}

#[test]
fn a_chat_s_help_says_what_its_words_do_and_names_no_word_list() {
    for word in ["ticket-draft", "ticket-reopen", "ticket-start", "sessions"] {
        let said = Help {
            list: &OwnWords::LIST,
            words: &[word],
        }
        .answer_for(Some("chat"))
        .unwrap();
        assert!(
            !said.contains("ticket-workflow guard words"),
            "a chat has no list of words: {said}"
        );
        assert!(
            !said.contains("a word of ticket-workflow."),
            "{word} says what it does: {said}"
        );
    }
    let said = Help {
        list: &OwnWords::LIST,
        words: &["version"],
    }
    .answer_for(Some("mine"))
    .unwrap();
    assert!(!said.contains("ticket-workflow guard words"), "{said}");
}

#[test]
fn a_bare_sessions_start_prints_its_form_as_a_usage_failure() {
    let failure = Help {
        list: &OwnWords::LIST,
        words: &["sessions", "start"],
    }
    .refused();
    assert_eq!(failure.code, 2, "{}", failure.line);
    assert!(
        failure.line.contains("sessions start <kind>"),
        "{}",
        failure.line
    );
    assert!(
        !failure.line.contains("is not a word of ticket-workflow"),
        "{}",
        failure.line
    );
}

#[test]
fn a_bare_sessions_restart_prints_its_form() {
    let failure = Help {
        list: &OwnWords::LIST,
        words: &["sessions", "restart"],
    }
    .refused();
    assert!(failure.line.contains("<id> <text>"), "{}", failure.line);
}

#[test]
fn every_listed_word_run_bare_without_its_arguments_prints_its_form() {
    let args = prw_action::wire::Args::parse(&[]).expect("no flags");
    for word in Word::ALL.iter().filter(|word| word.listed()) {
        let words = [word.as_str()];
        if prw_action::action::Action::parse(&words, &args).is_some() {
            continue;
        }
        let failure = Help {
            list: &OwnWords::LIST,
            words: &words,
        }
        .refused();
        assert!(
            !failure.line.contains("is not a word of ticket-workflow"),
            "ticket-workflow {word} has no form: {}",
            failure.line
        );
        assert!(
            failure.line.contains(&format!("`ticket-workflow {word} ")),
            "ticket-workflow {word} has no form: {}",
            failure.line
        );
    }
}

#[test]
fn a_word_that_does_not_exist_is_still_not_a_word_of_prw() {
    let failure = Help {
        list: &OwnWords::LIST,
        words: &["nope", "start"],
    }
    .refused();
    assert_eq!(failure.code, 2);
    assert!(
        failure
            .line
            .starts_with("nope start is not a word of ticket-workflow: "),
        "{}",
        failure.line
    );
}
