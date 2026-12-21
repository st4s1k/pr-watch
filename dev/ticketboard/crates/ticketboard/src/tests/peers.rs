use serde_json::{json, Value};

use super::*;

fn sessions() -> Vec<Value> {
    vec![
        json!({"name": "ABC-103 tests", "sessionId": "s-tests"}),
        json!({"name": "platform-chat", "sessionId": "s-platform", "socket": "/run/s/102.sock"}),
        json!({"name": "tools", "sessionId": "s-tools", "socket": "/run/s/103.sock"}),
    ]
}

fn talk(key: &str, last: &str) -> Value {
    json!({"key": key, "last": last})
}

fn said(key: &str, name: &str, notice: Option<&str>, text: &str) -> Said {
    Said {
        key: key.into(),
        name: name.into(),
        notice: notice.map(String::from),
        text: text.into(),
    }
}

fn heard(kind: &str, text: &str) -> Said {
    received(&sessions(), &[], kind, text)
}

fn message(from: &str, name: &str) -> String {
    format!(
        "<cross-session-message from=\"{from}\" from-name=\"{name}\" from-mode=\"prompting\">\non it\n</cross-session-message>"
    )
}

#[test]
fn a_message_is_its_senders_by_address_then_by_name() {
    assert_eq!(
        heard("peer", &message("uds:/run/s/102.sock", "platform-chat")),
        said("s-platform", "platform-chat", None, "on it")
    );
    assert_eq!(
        heard("peer-send-message", &message("uds:/run/s/102.sock", "x")),
        said("s-platform", "x", None, "on it")
    );
    assert_eq!(
        heard("peer", &message("uds:/run/s/999.sock", "someone")),
        said("uds:/run/s/999.sock", "someone", None, "on it")
    );
    assert_eq!(
        heard("peer", &message("uds:/run/s/999.sock", "tools")),
        said("s-tools", "tools", None, "on it")
    );
    assert_eq!(
        heard("peer", &message("", "someone")),
        said("someone", "someone", None, "on it")
    );
    assert_eq!(
        heard("peer", &message("s-tests", "")),
        said("s-tests", "", None, "on it")
    );
    assert_eq!(
        heard("unclassified", &message("uds:/run/s/102.sock", "tools")),
        Said::default()
    );
    assert_eq!(heard("peer", "just words"), Said::default());
    assert_eq!(
        heard("peer", "<cross-session-messages>a</cross-session-message>"),
        Said::default()
    );
    assert_eq!(
        heard("peer", "<cross-session-message from=\"a\">no end"),
        Said::default()
    );
}

#[test]
fn an_envelope_is_read_by_its_tag() {
    let (from, name, body) = envelope(
        "hi <cross-session-message x-from=\"no\" from=\"a\" from-name=\"b\">\n  one\ntwo \n</cross-session-message> after",
    )
    .expect("an envelope");
    assert_eq!(
        (from.as_str(), name.as_str(), body.as_str()),
        ("no", "b", "one\ntwo")
    );
    let (from, name, _) =
        envelope("<cross-session-message>x</cross-session-message>").expect("one");
    assert_eq!((from.as_str(), name.as_str()), ("", ""));
    let (from, _, body) =
        envelope("<cross-session-message from=\"open>x</cross-session-message>").expect("one");
    assert_eq!((from.as_str(), body.as_str()), ("", "x"));
}

#[test]
fn a_notice_is_the_named_sessions_else_the_last_written_to() {
    assert_eq!(
        heard(
            "unclassified",
            "[Cross-session delivery notice] Your message to tools is held for approval. It may expire."
        ),
        said("s-tools", "", Some("Your message to tools is held for approval."), "")
    );
    let talks = [talk("s-platform", "out"), talk("s-tools", "in")];
    assert_eq!(
        received(
            &sessions(),
            &talks,
            "unclassified",
            "[cross-session DELIVERY notice] held for approval"
        ),
        said("s-platform", "", Some("held for approval"), "")
    );
    assert_eq!(
        heard("peer", "[Cross-session delivery notice] held for approval"),
        said("", "", Some("held for approval"), "")
    );
    assert_eq!(
        notice_line("  [Cross-session delivery notice]\n  Held.\nMore"),
        "Held."
    );
    assert_eq!(notice_line("Sent.\r\nLater"), "Sent.");
    assert_eq!(notice_line("a.b is c. d"), "a.b is c.");
    assert!(is_notice("x [CROSS-SESSION delivery NOTICE] y"));
    assert!(!is_notice("a delivery notice"));
    let last = [
        talk("s-a", "out"),
        talk("s-b", "out"),
        talk("s-c", "in"),
        talk("s-d", ""),
    ];
    assert_eq!(notice_key(&[], &last, "nothing named"), "s-b");
    assert_eq!(notice_key(&[], &[], "nothing named"), "");
}

#[test]
fn a_notice_is_the_session_with_the_longest_name_it_holds() {
    let both = [
        json!({"name": "tools", "sessionId": "s-tools"}),
        json!({"name": "acme-tools", "sessionId": "s-acme-tools"}),
    ];
    assert_eq!(
        notice_key(
            &both,
            &[],
            "Your message to acme-tools is held for approval."
        ),
        "s-acme-tools"
    );
    assert_eq!(
        notice_key(&both, &[], "Your message to tools is held for approval."),
        "s-tools"
    );
}

#[test]
fn a_send_is_the_named_sessions() {
    let to = |to: &str| sent(&sessions(), to);
    assert_eq!(to("tools"), said("s-tools", "tools", None, ""));
    assert_eq!(
        to("uds:/run/s/102.sock"),
        said("s-platform", "platform-chat", None, "")
    );
    assert_eq!(to("s-tests"), said("s-tests", "ABC-103 tests", None, ""));
    assert_eq!(to("ghost"), said("ghost", "ghost", None, ""));
    assert_eq!(to(""), said("", "", None, ""));
}

#[test]
fn the_word_answers_one_json_line() {
    let ask = json!({
        "sessions": [{"name": "platform-chat", "sessionId": "s-platform", "socket": "/run/s/102.sock"}],
        "talks": [{"key": "s-platform", "last": "out"}],
        "received": {"kind": "peer", "text": message("uds:/run/s/102.sock", "platform-chat")},
        "sent": null
    });
    assert_eq!(
        word(&ask.to_string()).expect("an answer"),
        "{\"key\":\"s-platform\",\"name\":\"platform-chat\",\"notice\":null,\"text\":\"on it\"}\n"
    );
    let none = r#"{"sessions":[],"talks":[],"received":null,"sent":null}"#;
    assert_eq!(
        word(none).expect("an answer"),
        "{\"key\":\"\",\"name\":\"\",\"notice\":null,\"text\":\"\"}\n"
    );
    let to = json!({"sessions": sessions(), "talks": [], "received": null, "sent": "tools"});
    assert_eq!(
        word(&to.to_string()).expect("an answer"),
        "{\"key\":\"s-tools\",\"name\":\"tools\",\"notice\":null,\"text\":\"\"}\n"
    );
    assert!(matches!(word("not json"), Err(Error::WrongCall)));
}
