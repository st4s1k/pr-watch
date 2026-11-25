use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(String::from).collect()
}

#[test]
fn every_form_parses_and_any_other_is_a_wrong_call() {
    assert_eq!(
        Call::parse(&words("probe /work/acme-invoices")).expect("a probe"),
        Call::Probe("/work/acme-invoices".into())
    );
    let ask = r#"{"key":""}"#.to_string();
    let jira = |word: &str| vec![word.to_string(), "/work".to_string(), ask.clone()];
    assert_eq!(
        Call::parse(&jira("jira")).expect("a card"),
        Call::Jira {
            folder: "/work".into(),
            ask: ask.clone()
        }
    );
    assert_eq!(
        Call::parse(&jira("jira-probe")).expect("a change probe"),
        Call::JiraProbe {
            folder: "/work".into(),
            ask: ask.clone()
        }
    );
    assert_eq!(
        Call::parse(&jira("board")).expect("a board"),
        Call::Board {
            folder: "/work".into(),
            ask: ask.clone()
        }
    );
    assert_eq!(
        Call::parse(&jira("moves")).expect("the Jira news"),
        Call::Moves { ask: ask.clone() }
    );
    assert_eq!(
        Call::parse(&jira("pace")).expect("the pace"),
        Call::Pace { ask: ask.clone() }
    );
    assert_eq!(
        Call::parse(&jira("name")).expect("the name"),
        Call::Name { ask: ask.clone() }
    );
    assert_eq!(
        Call::parse(&jira("peer")).expect("the peer"),
        Call::Peer { ask: ask.clone() }
    );
    for wrong in [
        "",
        "moves .",
        "moves a b c",
        "pace .",
        "pace a b c",
        "name .",
        "name a b c",
        "peer .",
        "peer a b c",
        "probe",
        "probe a b",
        "jira a",
        "jira a b c",
        "jira-probe a",
        "board a",
        "board a b c",
        "prw",
    ] {
        assert!(
            matches!(Call::parse(&words(wrong)), Err(Error::WrongCall)),
            "{wrong:?}"
        );
    }
}
