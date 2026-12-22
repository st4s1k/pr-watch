use prw_core::session::EnvError;
use prw_types::failure::{refused, Failure};

use super::*;

#[test]
fn the_fix_errors_keep_their_words() {
    assert_eq!(Error::NoPr.to_string(), "which PR?");
    assert_eq!(
        Error::NotYours("api#1".into()).to_string(),
        "api#1 is not one of your open PRs"
    );
    assert_eq!(
        Error::Unreadable("api#1".into()).to_string(),
        "api#1: PR Watch cannot read what it stored about this PR; the next check reads it again"
    );
    assert_eq!(
        Error::Sessions(prw_sessions::Error::NotKept("s1".into())).to_string(),
        "s1 is not kept"
    );
    assert_eq!(Error::from(refused("kept")).to_string(), "kept");
    let bad = "nonsense".parse::<prw_types::prkey::PrKey>().unwrap_err();
    let said = bad.to_string();
    assert_eq!(Error::from(bad).to_string(), said);
}

#[test]
fn only_a_failure_of_the_whole_mac_is_no_fault_of_one_pr() {
    let database = Failure::from(prw_store::store::SqlError::InvalidQuery);
    let line = database.line.clone();
    let error = Error::from(database);
    assert!(error.whole_mac());
    assert_eq!(error.to_string(), line);
    assert!(Error::Sessions(EnvError::NoClaude.into()).whole_mac());
    assert!(!Error::from(refused("1 unsaved file")).whole_mac());
    assert!(!Error::Sessions(prw_sessions::Error::SayFirst).whole_mac());
}

#[test]
fn only_missing_or_foreign_pr_errors_mean_the_pr_is_gone() {
    let bad = "nonsense".parse::<prw_types::prkey::PrKey>().unwrap_err();
    assert!(Error::NoPr.pr_gone());
    assert!(Error::NotYours("api#1".into()).pr_gone());
    assert!(Error::from(bad).pr_gone());
    assert!(!Error::Unreadable("api#1".into()).pr_gone());
    assert!(!Error::from(Failure::from(prw_store::store::SqlError::InvalidQuery)).pr_gone());
    assert!(!Error::from(refused("kept")).pr_gone());
    assert!(!Error::Sessions(prw_sessions::Error::SayFirst).pr_gone());
}
