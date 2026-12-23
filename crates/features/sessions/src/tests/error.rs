use super::*;
use crate::{InstructionsError, MessengerError};

#[test]
fn the_sessions_errors_keep_their_words() {
    fn said(error: &dyn ToString) -> String {
        error.to_string()
    }
    assert_eq!(
        said(&Error::from(prw_store::store::SqlError::InvalidQuery)),
        format!("pr-watch.db: {}", prw_store::store::SqlError::InvalidQuery)
    );
    assert_eq!(
        said(&Error::Io {
            step: "the prw program is not found",
            why: std::io::Error::other("gone")
        }),
        "the prw program is not found: gone"
    );
    assert_eq!(
        said(&Error::NotMade {
            folder: "/some/folder".into(),
            why: std::io::Error::other("no room"),
        }),
        "/some/folder cannot be made: no room"
    );
    assert_eq!(
        said(&Error::from(prw_types::failure::refused("kept"))),
        "kept"
    );
    assert_eq!(
        said(&Error::Start(prw_core::session::StartError::Io {
            step: "the host is not copied",
            why: std::io::Error::other("it said")
        })),
        "the host is not copied: it said"
    );
    assert_eq!(
        said(&Error::NotAnEvent("nap".into())),
        "nap is not an event: stop, approval, idle, end, tool, status, prompt, start, ask"
    );
    assert_eq!(said(&Error::SayFirst), crate::now::SAY);
    assert_eq!(
        said(&Error::NoSession("s1".into())),
        "no session s1 is kept"
    );
    assert_eq!(said(&Error::NotKept("s1".into())), "s1 is not kept");
    assert_eq!(
        said(&Error::NotLive("s1".into())),
        "s1 is not a live session"
    );
    assert_eq!(said(&Error::MineIsNoKind), "mine is no kind of session");
    assert_eq!(
        said(&Error::StillRunning("s1".into())),
        "session s1 is still running"
    );
    assert_eq!(
        said(&Error::RunsAlready("s1".into())),
        "session s1 runs already"
    );
    assert_eq!(
        said(&Error::CheckoutTaken {
            by: "conflict-9".parse().unwrap(),
            folder: "/w".into(),
            resumed: "fix-1".parse().unwrap(),
        }),
        "conflict-9 works in /w: fix-1 is not resumed there"
    );
    assert_eq!(said(&Error::MineRuns), "your session on it runs already");
    assert_eq!(said(&Error::Held("limit".into())), "limit");
    assert_eq!(
        said(&Error::NotNow("fix-1".into(), crate::wait::Wait::Ended)),
        "fix-1 has ended; nothing was sent"
    );
    assert_eq!(
        said(&MessengerError::NoMessages("s1".into())),
        "s1 takes no session messages"
    );
    assert_eq!(
        said(&MessengerError::TimedOut(90)),
        "the send took more than 90 s"
    );
    assert_eq!(said(&MessengerError::Said("it said".into())), "it said");
    assert_eq!(
        said(&MessengerError::NoVerdict),
        "the messenger said neither SENT nor FAILED"
    );
    assert_eq!(
        String::from(Error::MineRuns),
        "your session on it runs already"
    );
}

#[test]
fn a_fault_of_the_whole_mac_is_told_from_a_fault_of_one_start() {
    use prw_core::session::EnvError;
    use prw_pr::unreadinstructions::UnreadInstructions;

    let unread = UnreadInstructions {
        path: "/s/instructions/list.json".into(),
        why: "EOF".into(),
    };
    for error in [
        Error::from(prw_store::store::SqlError::InvalidQuery),
        Error::DbFailure("pr-watch.db: busy".into()),
        Error::Env(EnvError::NoClaude),
        Error::Env(EnvError::NoAgy),
        Error::Instructions(InstructionsError::UnreadAtStart(unread)),
    ] {
        assert!(error.whole_mac(), "{error}");
    }
    for error in [
        Error::Env(EnvError::NoUserHome),
        Error::Instructions(InstructionsError::Gone("text be-brief".into())),
        Error::Stored("no".into()),
        Error::SayFirst,
    ] {
        assert!(!error.whole_mac(), "{error}");
    }
}

#[test]
fn a_busy_db_error_is_a_store_failure_while_a_damaged_column_or_not_kept_or_held_is_not() {
    use prw_store::store::SqlError;
    use prw_types::failure::Failure;

    let busy = Error::Db(SqlError::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
        None,
    ));
    let busy_text = busy.to_string();
    assert!(busy.is_store());
    let busy_failure = Failure::from(busy);
    assert!(busy_failure.store);
    assert_eq!(busy_failure.line, busy_text);

    let db_failure = Error::DbFailure("pr-watch.db: database is locked".into());
    assert!(db_failure.is_store());
    let failure = Failure::from(db_failure);
    assert!(failure.store);
    assert_eq!(failure.line, "pr-watch.db: database is locked");

    for error in [
        Error::Db(SqlError::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::other("bad")),
        )),
        Error::Db(SqlError::InvalidColumnType(
            0,
            "kind".into(),
            rusqlite::types::Type::Null,
        )),
        Error::Db(SqlError::IntegralValueOutOfRange(0, -1)),
        Error::NotKept("s1".into()),
        Error::Held("limit".into()),
    ] {
        let text = error.to_string();
        assert!(!error.is_store(), "{text}");
        let failure = Failure::from(error);
        assert!(!failure.store, "{text}");
        assert_eq!(failure.line, text);
    }

    let unread_busy = crate::owner::Owner::unread(Error::DbFailure("locked".into()));
    assert!(unread_busy.store);
    assert_eq!(
        unread_busy.line,
        "PR Watch cannot read its sessions right now: locked"
    );
}
