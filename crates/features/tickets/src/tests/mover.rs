use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::MockTicketBoard;
use serde_json::json;

use super::Qa;
use crate::rules::firstcomment::FirstComment;
use crate::rules::storyfacts::StoryFacts;

#[test]
fn the_apps_first_comment_reads_as_qa_empty() {
    let facts = StoryFacts::default();
    let nodes = FirstComment { facts: &facts }.nodes();
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| "https://j.test".into());
    board.expect_comments().returning(move |_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "5",
            "body": {"type": "doc", "version": 1, "content": nodes},
        }))])
    });
    let read = Qa::read(&board, "ABC-12").unwrap();
    assert!(
        matches!(&read, Qa::Empty(link) if link == "https://j.test/browse/ABC-12?focusedCommentId=5")
    );
}
