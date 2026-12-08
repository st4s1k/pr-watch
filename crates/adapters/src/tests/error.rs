use crate::session::{AttachError, HostError};

#[test]
fn the_session_host_errors_keep_their_words() {
    let gone = || std::io::Error::other("it is gone");
    assert_eq!(
        AttachError::Io {
            step: "the screen watcher did not start",
            why: gone()
        }
        .to_string(),
        "the screen watcher did not start: it is gone"
    );
    let said: Vec<(Box<dyn std::error::Error>, String)> = vec![
        (
            AttachError::NoTerminal.into(),
            "prw attach needs a terminal".into(),
        ),
        (
            HostError::NoPty("why".into()).into(),
            "no terminal: why".into(),
        ),
        (
            HostError::CannotRun {
                command: "claude".into(),
                why: "why".into(),
            }
            .into(),
            "cannot run claude: why".into(),
        ),
        (
            HostError::NoReader("why".into()).into(),
            "no reader: why".into(),
        ),
        (
            HostError::NoWriter("why".into()).into(),
            "no writer: why".into(),
        ),
    ];
    for (error, words) in said {
        assert_eq!(error.to_string(), words);
    }
}
