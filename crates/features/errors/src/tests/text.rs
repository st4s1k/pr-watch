use super::*;

#[test]
fn two_occurrences_of_one_error_share_a_key() {
    let one = Message("push of orders #167 failed: HTTP 403 at 2026-11-02T10:00:00Z")
        .key("pushes", Some("orders"));
    let two = Message("push of orders #168 failed: HTTP 403 at 2026-11-03T11:30:00Z")
        .key("pushes", Some("orders"));
    assert_eq!(one, two);
    assert_ne!(
        one,
        Message("push of orders #168 failed: HTTP 500").key("pushes", Some("orders"))
    );
    assert_ne!(
        one,
        Message("push of orders #167 failed: HTTP 403").key("pushes", Some("billing"))
    );
}

#[test]
fn a_kept_message_is_one_line_without_its_secret() {
    assert_eq!(
        Message("Rotate the\n  token: runbook").kept(),
        "Rotate the token: <secret>"
    );
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::Message;

    proptest! {
        #[test]
        fn a_message_is_keyed_and_folded_without_stopping(
            text in Texts::new()
                .pieces(&["HTTP", "2026-12-17", "12:30:45", "deadbeef01", "\u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}", "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{5b57}"])
                .samples(&[
                    "push of orders #167 failed: HTTP 403 at 2026-11-02T10:00:00Z",
                    "\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{5b57}\u{5217} 2026-12-17 \u{2014} done",
                ])
                .strategy()
        ) {
            let message = Message(&text);
            let _ = message.key("source", Some("acme/orders"));
            prop_assert!(!message.one_line().contains('\n'));
        }
    }
}

#[test]
fn a_long_word_of_letters_of_three_bytes_is_keyed() {
    let key = Message("\u{65e5}\u{672c}\u{8a9e}\u{306e}").key("gh", None);
    assert_eq!(key, "gh|\u{65e5}\u{672c}\u{8a9e}\u{306e}");
}
