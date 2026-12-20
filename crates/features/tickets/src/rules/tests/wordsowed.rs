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
    let owed = missing().at_done().unwrap_err();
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
        assert_eq!(fine.at_done(), Ok(()), "{what}");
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
    let refused = early.at_done().unwrap_err();
    assert!(refused.contains("not yours"), "{refused}");
    let last = WordsOwed {
        given: &given,
        ..missing()
    };
    assert_eq!(last.at_done(), Ok(()));
}
