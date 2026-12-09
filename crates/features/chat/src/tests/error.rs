use super::*;

#[test]
fn the_chat_errors_keep_their_words() {
    let said = |error: Error| error.to_string();
    assert_eq!(
        said(Error::from(prw_store::store::SqlError::InvalidQuery)),
        format!("pr-watch.db: {}", prw_store::store::SqlError::InvalidQuery)
    );
    assert_eq!(
        said(Error::from(prw_sessions::Error::NotKept("s1".into()))),
        "s1 is not kept"
    );
    assert_eq!(
        said(Error::Client(prw_core::session::ClientError::NotRunning(
            "s1".into()
        ))),
        "no session s1 is running"
    );
    assert_eq!(said(Error::Gone), "the chat is gone");
    assert_eq!(said(Error::NotStarted), "its session did not start");
    assert_eq!(String::from(Error::Gone), "the chat is gone");
}
