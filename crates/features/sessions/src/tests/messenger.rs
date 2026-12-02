use super::*;
use mockall::predicate::{always, eq, function};
use prw_core::claudelink::MockClaudeLink;
use std::path::Path;

fn to(socket: &str) -> Listed {
    Listed {
        pid: 7,
        session: "c-1".into(),
        name: "orders".into(),
        folder: "/work/orders".into(),
        busy: false,
        waiting: false,
        socket: socket.into(),
        started: 0,
        updated: 0,
    }
}

fn answers(said: &'static str) -> MockClaudeLink {
    let mut link = MockClaudeLink::new();
    link.expect_message()
        .returning(move |_, _, _| Ok(said.to_string()));
    link
}

#[test]
fn a_message_goes_through_claude_once_from_the_state_folder_with_its_address_and_name() {
    let state = StateDir::new("/state");
    let mut link = MockClaudeLink::new();
    link.expect_message()
        .with(
            eq(Path::new("/state")),
            function(|prompt: &str| {
                prompt.contains("SendMessage to \"uds:/s/1.sock\"")
                    && prompt.ends_with("-----\nhello\n-----")
            }),
            eq("PR Watch · to orders"),
        )
        .times(1)
        .returning(|_, _, _| Ok("SENT\n".into()));

    Messenger::of(&state, &link)
        .send(&to("/s/1.sock"), "hello")
        .unwrap();
}

#[test]
fn a_session_with_no_socket_takes_no_message_and_claude_is_not_started() {
    let state = StateDir::new("/state");
    let mut link = MockClaudeLink::new();
    link.expect_message()
        .with(always(), always(), always())
        .never();

    let sent = Messenger::of(&state, &link).send(&to(""), "hello");

    assert!(matches!(sent, Err(MessengerError::NoMessages(name)) if name == "orders"));
}

#[test]
fn held_counts_as_sent_and_failed_gives_its_why() {
    let state = StateDir::new("/state");

    let held =
        Messenger::of(&state, &answers("**HELD** waits for an approval")).send(&to("/s"), "hi");
    let failed = Messenger::of(&state, &answers("FAILED: no such session")).send(&to("/s"), "hi");
    let silent = Messenger::of(&state, &answers("done")).send(&to("/s"), "hi");

    assert!(held.is_ok());
    assert_eq!(failed.unwrap_err().to_string(), "no such session");
    assert!(matches!(silent, Err(MessengerError::NoVerdict)));
}

#[test]
fn a_send_past_its_limit_names_the_limit() {
    let state = StateDir::new("/state");
    let mut link = MockClaudeLink::new();
    link.expect_message()
        .returning(|_, _, _| Err(Failed::TimedOut));

    let sent = Messenger::of(&state, &link).send(&to("/s"), "hi");

    assert_eq!(
        sent.unwrap_err().to_string(),
        "the send took more than 120 s"
    );
}
