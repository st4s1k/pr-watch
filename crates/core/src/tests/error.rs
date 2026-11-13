use super::Error;
use crate::process::Failed;

#[test]
fn errors_keep_their_words() {
    assert_eq!(
        Error::NoGh.to_string(),
        "gh is not installed: PR Watch reads GitHub through it"
    );
    assert_eq!(Error::GhTimedOut.to_string(), "gh did not answer in time");
    let json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let words = json.to_string();
    let garbled = Error::Garbled {
        what: "GitHub's reviews".into(),
        why: json,
    };
    assert_eq!(garbled.to_string(), format!("GitHub's reviews: {words}"));
    assert_eq!(Error::NotJson.to_string(), "GitHub's answer is not JSON");
}

#[test]
fn gh_answers_are_sorted() {
    let sorted = |line: &str| Error::from_gh(Failed::Said(line.into()));
    assert!(matches!(
        Error::from_gh(Failed::TimedOut),
        Error::GhTimedOut
    ));
    assert!(matches!(sorted("HTTP 404: Not Found"), Error::Gone(_)));
    let line = "GraphQL: Could not resolve to a node with the global id of 'x'";
    assert!(matches!(sorted(line), Error::NoNode(_)));
    assert_eq!(sorted(line).to_string(), line);
    assert!(matches!(sorted("gh: HTTP 304"), Error::NotModified(_)));
    assert!(matches!(sorted("HTTP 500"), Error::Gh(_)));
    assert_eq!(sorted("HTTP 500").to_string(), "HTTP 500");
}
