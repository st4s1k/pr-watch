use crate::{ChatError, CheckoutsError, StoreError};

#[test]
fn the_store_errors_keep_their_words() {
    let failed = std::io::Error::other("it failed");
    assert_eq!(
        ChatError::from(rusqlite::Error::InvalidQuery).to_string(),
        format!("pr-watch.db: {}", rusqlite::Error::InvalidQuery)
    );
    assert_eq!(
        ChatError::ChatId(getrandom::Error::UNSUPPORTED).to_string(),
        getrandom::Error::UNSUPPORTED.to_string()
    );
    assert_eq!(
        StoreError::NotMade {
            folder: "/x".into(),
            why: failed,
        }
        .to_string(),
        "cannot make /x: it failed"
    );
    let query = rusqlite::Error::InvalidQuery;
    let words = query.to_string();
    let (opened, read) = (
        StoreError::NotOpened {
            path: "/db".into(),
            why: rusqlite::Error::InvalidQuery,
        },
        StoreError::NotRead {
            path: "/db".into(),
            why: query,
        },
    );
    assert_eq!(opened.to_string(), format!("/db cannot be opened: {words}"));
    assert_eq!(read.to_string(), format!("/db cannot be read: {words}"));
    assert_eq!(
        CheckoutsError::Unsaved("/w".into()).to_string(),
        "Unsaved changes left from an earlier session: /w"
    );
    let io = || std::io::Error::other("it is gone");
    let said: Vec<(Box<dyn std::error::Error>, String)> = vec![
        (
            ChatError::ChatNotKept.into(),
            "the chat was not kept".into(),
        ),
        (
            CheckoutsError::OwnerWorking("/w".into()).into(),
            "/w has changes: its owner is working there".into(),
        ),
        (
            CheckoutsError::NoCheckout("o/r#1".into()).into(),
            "o/r#1: there is no checkout to move".into(),
        ),
        (
            CheckoutsError::NothingToKeep("o/r#1".into()).into(),
            "o/r#1: there is nothing left to keep".into(),
        ),
        (
            CheckoutsError::Clash("o/r#1".into()).into(),
            "o/r#1: your changes clash with the PR's new head; they are left as they were".into(),
        ),
        (
            CheckoutsError::NotRemoved {
                at: "/w".into(),
                why: io(),
            }
            .into(),
            "cannot remove /w: it is gone".into(),
        ),
    ];
    for (error, words) in said {
        assert_eq!(error.to_string(), words);
    }
}
