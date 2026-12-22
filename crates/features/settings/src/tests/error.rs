use std::io;
use std::path::PathBuf;

use super::{ConfigReadError, Error};

#[test]
fn the_settings_errors_keep_their_words() {
    let parse = serde_json::from_str::<serde_json::Value>("{\n oops").unwrap_err();
    let line = parse.line();
    let words = format!("config.json does not parse: line {line}: {parse}");
    assert_eq!(
        Error::from(ConfigReadError::Parse(parse)).to_string(),
        words
    );
    assert_eq!(
        Error::NoConfig.to_string(),
        "no config.json yet: run the setup first"
    );
    assert_eq!(
        Error::NoConfigAt(PathBuf::from("/x/config.json")).to_string(),
        "no config at /x/config.json"
    );
    let why = io::Error::other("disk full");
    assert_eq!(
        Error::NotSaved {
            path: PathBuf::from("/x/config.json"),
            why
        }
        .to_string(),
        "/x/config.json is not saved: disk full"
    );
    assert_eq!(
        Error::UnknownRepo("web".into()).to_string(),
        "unknown repo web"
    );
    let known = |known: &str| {
        Error::NoRefRepo {
            key: "docs".into(),
            known: known.into(),
        }
        .to_string()
    };
    assert_eq!(known("a, b"), "no reference repo docs; known: a, b");
    assert_eq!(
        known("none (Settings › Repos & rules › Reference repos)"),
        "no reference repo docs; known: none (Settings › Repos & rules › Reference repos)"
    );
}
