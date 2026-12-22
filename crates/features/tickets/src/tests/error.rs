use crate::{AsksError, Error, FirstPrError, InstructionsError, WorkError, STALE};

#[test]
fn the_tickets_errors_keep_their_words() {
    let said = |error: Error| error.to_string();
    assert_eq!(
        said(Error::from(prw_store::store::SqlError::InvalidQuery)),
        format!("pr-watch.db: {}", prw_store::store::SqlError::InvalidQuery)
    );
    assert_eq!(
        said(Error::Io {
            step: "the prw program is not found",
            why: std::io::Error::other("gone")
        }),
        "the prw program is not found: gone"
    );
    let broken_json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    assert_eq!(
        said(Error::Json {
            step: "the list is not read",
            why: broken_json
        }),
        format!(
            "the list is not read: {}",
            serde_json::from_str::<serde_json::Value>("{").unwrap_err()
        )
    );
    assert_eq!(
        said(Error::from(prw_core::HostError::NoProgram)),
        "GitHub is not configured"
    );
    assert_eq!(
        said(Error::from(prw_types::failure::refused("kept"))),
        "kept"
    );
    assert_eq!(
        said(Error::from(FirstPrError::from(
            prw_core::git::Failed::Said("git said".into())
        ))),
        "git said"
    );
    assert_eq!(
        said(Error::from(FirstPrError::Git("clone said".into()))),
        "clone said"
    );
    assert_eq!(
        said(Error::from(FirstPrError::TryAgain(
            prw_core::HostError::NoProgram
        ))),
        "GitHub is not configured: say the word again"
    );
    assert_eq!(
        said(Error::from(
            "nope".parse::<prw_types::prkey::PrKey>().unwrap_err()
        )),
        "nope is not a PR (repo#number)"
    );
    assert_eq!(
        said(Error::Github(prw_core::HostError::Said(
            "the core said".into()
        ))),
        "the core said"
    );
    assert_eq!(said(Error::Stale), STALE);
    assert_eq!(said(Error::NoJiraKey("x".into())), "x is no Jira key");
    assert_eq!(
        said(Error::from(InstructionsError::NotYourRepo("r".into()))),
        "r is not one of your repos"
    );
    assert_eq!(
        said(Error::from(InstructionsError::NoSkill("s".into()))),
        "No installed skill named s"
    );
    assert_eq!(
        said(Error::from(InstructionsError::NotWritten {
            path: "/some/file".into(),
            why: std::io::Error::other("no room"),
        })),
        "/some/file cannot be written: no room"
    );
    assert_eq!(
        said(Error::from(WorkError::NotMade {
            folder: "/some/folder".into(),
            why: std::io::Error::other("no room"),
        })),
        "/some/folder cannot be made: no room"
    );
    assert_eq!(
        said(Error::NotAmongYours("ABC-1".into())),
        "ABC-1 is not among your tickets: the check reads Jira"
    );
    assert_eq!(
        said(Error::NoSessionWorks("ABC-1".into())),
        "no session of PR Watch works on ABC-1"
    );
    assert_eq!(
        said(Error::NoQuestion {
            key: "ABC-1".into(),
            id: "q1".into()
        }),
        "ABC-1 has no question q1"
    );
    assert_eq!(
        said(Error::AnswerLength),
        "An answer is 1 to 20000 characters"
    );
    assert_eq!(AsksError::NoAsk("a1".into()).to_string(), "no ask a1 waits");
    assert_eq!(said(Error::Usage("usage: prw ask")), "usage: prw ask");
    assert_eq!(said(Error::Refused("a sentence".into())), "a sentence");
    assert_eq!(String::from(Error::Stale), STALE);
}

#[test]
fn only_an_error_of_the_whole_mac_stops_a_pass_over_the_tickets() {
    use prw_core::session::EnvError;
    use prw_sessions::Error as Sessions;

    let whole = [
        Error::Db(prw_store::store::SqlError::InvalidQuery),
        Error::Sessions(Sessions::Db(prw_store::store::SqlError::InvalidQuery)),
        Error::Sessions(Sessions::Env(EnvError::NoClaude)),
        Error::Sessions(Sessions::Env(EnvError::NoAgy)),
        Error::Work(WorkError::Sessions(Sessions::Env(EnvError::NoClaude))),
        Error::Work(WorkError::Sessions(Sessions::Db(
            prw_store::store::SqlError::InvalidQuery,
        ))),
    ];
    for error in whole {
        assert!(error.whole_mac(), "{error}");
    }
    let one_ticket = [
        Error::Refused("someone is on it".into()),
        Error::NotAmongYours("PRJ-1".into()),
        Error::Sessions(Sessions::Env(EnvError::NoUserHome)),
        Error::Work(WorkError::Git("no clone".into())),
        Error::Work(WorkError::Sessions(Sessions::SayFirst)),
    ];
    for error in one_ticket {
        assert!(!error.whole_mac(), "{error}");
    }
}

#[test]
fn a_database_error_that_came_as_a_failure_is_of_the_whole_mac_and_a_refusal_is_not() {
    use prw_sessions::Error as Sessions;
    use prw_types::failure::{refused, Failure};

    fn every_way(failure: impl Fn() -> Failure) -> [Error; 4] {
        [
            Error::from(failure()),
            Error::Work(WorkError::from(failure())),
            Error::Sessions(Sessions::from(failure())),
            Error::Work(WorkError::Sessions(Sessions::from(failure()))),
        ]
    }

    let broken = || Failure::from(prw_store::store::SqlError::InvalidQuery);
    for error in every_way(broken) {
        assert!(error.whole_mac(), "{error:?}");
        assert_eq!(error.to_string(), broken().line);
    }
    for error in every_way(|| refused("someone is on it")) {
        assert!(!error.whole_mac(), "{error:?}");
        assert_eq!(error.to_string(), "someone is on it");
    }
}

#[test]
fn only_a_usage_limit_that_resets_is_a_usage_hold() {
    use prw_sessions::Error as Sessions;

    let held = || Sessions::Held("Claude reached its usage limit".into());
    assert!(Error::Sessions(held()).usage_hold());
    assert!(Error::Work(WorkError::Sessions(held())).usage_hold());
    assert!(!Error::Sessions(Sessions::SayFirst).usage_hold());
    assert!(!Error::Work(WorkError::Git("no clone".into())).usage_hold());
}
