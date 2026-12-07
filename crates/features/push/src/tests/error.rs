use prw_core::GithubError;
use prw_types::failure::refused;

use super::*;

#[test]
fn the_push_errors_keep_their_words() {
    assert_eq!(Error::Git("git said".into()).to_string(), "git said");
    assert_eq!(Error::Refused("rejected".into()).to_string(), "rejected");
    assert_eq!(
        Error::Unsaved("Unsaved changes left from an earlier session: /x".into()).to_string(),
        "Unsaved changes left from an earlier session: /x"
    );
    assert_eq!(Error::from(refused("kept")).to_string(), "kept");
    let why = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let said = why.to_string();
    let unread = GithubError::Json {
        step: "no JSON",
        why,
    };
    assert_eq!(Error::from(unread).to_string(), format!("no JSON: {said}"));
}
