use prw_core::jira::adf;
use prw_jira::Given;

use super::{QaSeen, WordsOwed};

fn missing() -> WordsOwed<'static> {
    WordsOwed {
        key: "ABC-13",
        finishes: true,
        last_merge: true,
        qa: Some(QaSeen::Empty),
        given: &Given::Missing,
    }
}

#[test]
fn only_a_last_merge_with_an_unwritten_note_owes_words() {
    let owed = missing().at_done().unwrap_err().to_string();
    assert!(
        owed.contains("step ABC-13 done --words <file>") && owed.contains("--words none"),
        "{owed}"
    );
    for (what, fine) in [
        (
            "written already",
            WordsOwed {
                qa: Some(QaSeen::Written),
                ..missing()
            },
        ),
        (
            "Jira did not answer",
            WordsOwed {
                qa: None,
                ..missing()
            },
        ),
        (
            "another part is open",
            WordsOwed {
                last_merge: false,
                ..missing()
            },
        ),
        (
            "Finish in Jira is off",
            WordsOwed {
                finishes: false,
                ..missing()
            },
        ),
        (
            "said none",
            WordsOwed {
                given: &Given::Nothing,
                ..missing()
            },
        ),
    ] {
        assert!(fine.at_done().is_ok(), "{what}");
    }
}

#[test]
fn a_note_at_an_earlier_merge_is_refused() {
    let given = Given::Said(prw_jira::Words::default());
    let early = WordsOwed {
        last_merge: false,
        given: &given,
        ..missing()
    };
    let refused = early.at_done().unwrap_err().to_string();
    assert!(refused.contains("not yours"), "{refused}");
    let last = WordsOwed {
        given: &given,
        ..missing()
    };
    assert!(last.at_done().is_ok());
}

#[test]
fn for_qa_is_empty_only_while_nothing_but_not_yet_is_under_it() {
    let empty = |text: &str| {
        let doc = adf::to_adf(text);
        WordsOwed::qa_empty(doc["content"].as_array().unwrap())
    };
    for text in [
        "#### Status\n\n#### For QA\nNo: not yet",
        "#### For QA\n\n#### Waiting on\nAna.",
        "#### For QA\nNo: not yet\n\nBy hand: open the cart",
    ] {
        assert!(empty(text), "{text}");
    }
    for text in [
        "#### For QA\nNo: tests only",
        "#### For QA\n1. Open the cart.",
        "#### Status\nNo: not yet",
    ] {
        assert!(!empty(text), "{text}");
    }
}
