use prw_types::failure::refused;

use super::*;

#[test]
fn the_rebase_errors_keep_their_words() {
    assert_eq!(Error::Git("git said".into()).to_string(), "git said");
    assert_eq!(
        Error::Sessions(prw_sessions::Error::NotKept("s1".into())).to_string(),
        "s1 is not kept"
    );
    assert_eq!(
        Error::Held("api#1 is yours".into()).to_string(),
        "api#1 is yours"
    );
    assert_eq!(Error::from(refused("kept")).to_string(), "kept");
    let held = Error::HeldBy {
        id: "fix-1".into(),
        key: "api#1".into(),
    };
    assert_eq!(held.to_string(), "fix-1 holds api#1");
    assert_eq!(Error::NotFetched.to_string(), "its head is not fetched");
    assert_eq!(Error::NotEnded.to_string(), "the rebase did not end");
    let pushed = Error::from(prw_push::Error::Refused("rejected".into()));
    assert_eq!(pushed.to_string(), "rejected");
    let none = Error::NoConflictSession {
        nice: "api#1".into(),
        why: Box::new(Error::NotEnded),
    };
    assert_eq!(
        none.to_string(),
        "api#1 conflicts with main, and its conflict session did not start: the rebase did not end"
    );
    let unpushed = Error::OfPr {
        key: "api#1".into(),
        why: Box::new(Error::NotPushed("no network".into())),
    };
    assert_eq!(
        unpushed.to_string(),
        "api#1: its solved conflict is not pushed yet: no network"
    );
    let none = Error::NoSession {
        key: "api#1".into(),
        why: Box::new(Error::NotEnded),
    };
    assert_eq!(
        none.to_string(),
        "api#1: no conflict session: the rebase did not end"
    );
}
