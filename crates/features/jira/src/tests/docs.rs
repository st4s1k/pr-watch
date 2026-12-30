use prw_core::jira::ticket::{Comment, Person};
use prw_core::jira::Fail;
use prw_core::ticketboard::MockTicketBoard;
use prw_store::store::{self, Db};
use serde_json::{json, Value};

pub(crate) fn words(said: &str) -> Value {
    json!([{"type": "text", "text": said}])
}

pub(crate) fn paragraph(said: &str) -> Value {
    json!({"type": "paragraph", "content": words(said)})
}

pub(crate) fn heading(said: &str) -> Value {
    json!({"type": "heading", "attrs": {"level": 4}, "content": words(said)})
}

pub(crate) fn doc(nodes: &[Value]) -> Value {
    json!({"type": "doc", "version": 1, "content": nodes})
}

pub(crate) fn as_me(board: &mut MockTicketBoard) {
    board.expect_me().returning(|| {
        Ok(Person {
            account_id: "me-id".parse().ok(),
            ..Person::default()
        })
    });
}

pub(crate) fn board() -> MockTicketBoard {
    MockTicketBoard::new()
}

pub(crate) fn board_with(comments: Vec<Comment>) -> MockTicketBoard {
    board_reading(Ok(comments))
}

pub(crate) fn board_reading(comments: Result<Vec<Comment>, Fail>) -> MockTicketBoard {
    let mut board = board();
    as_me(&mut board);
    board.expect_site().return_const("https://j.test");
    board.expect_comments().returning(move |_| comments.clone());
    board
}

pub(crate) fn memory() -> Db {
    store::open(std::path::Path::new(":memory:")).expect("a store")
}

pub(crate) fn kept(conn: &Db) -> Vec<String> {
    prw_store::keep::Keep::on(conn)
        .notes(crate::OWN)
        .expect("the notes")
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}

pub(crate) fn state() -> prw_types::statedir::StateDir {
    static RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "prw-jira-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("a folder");
    prw_types::statedir::StateDir::new(dir)
}
