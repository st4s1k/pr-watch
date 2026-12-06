use crate::Error;

#[test]
fn the_guards_errors_keep_their_words() {
    assert_eq!(Error::Refused("a line".into()).to_string(), "a line");
    assert_eq!(Error::KeptOff("kept off".into()).to_string(), "kept off");
    assert_eq!(
        Error::Expands.to_string(),
        "a $ or backtick inside double quotes is expanded by the shell: use single quotes"
    );
    let unread = Error::from(std::io::Error::other("closed"));
    assert_eq!(unread.to_string(), "it could not read this call (closed)");
    let bad = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
    let said = bad.to_string();
    assert_eq!(
        Error::Call(bad).to_string(),
        format!("it could not read this call ({said})")
    );
    let bad = serde_json::from_str::<serde_json::Value>("[").unwrap_err();
    let said = bad.to_string();
    assert_eq!(
        Error::Limits(bad).to_string(),
        format!("its limits cannot be read ({said})")
    );
    let none = Error::NoKind {
        kind: "odd".into(),
        names: "a, b".into(),
    };
    assert_eq!(none.to_string(), "odd is no kind of session (a, b)");
}
