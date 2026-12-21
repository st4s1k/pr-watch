use std::sync::{Arc, Mutex};

use prw_core::jira::ticket::Comment;
use prw_core::ticketboard::MockTicketBoard;
use serde_json::json;

use super::*;
use crate::docs::{as_me, doc, heading, memory, state, words};

const PR_207: &str = "https://github.com/acme/orders/pull/207";

fn cell(kind: &str, content: &Value) -> Value {
    json!({"type": kind, "content": [{"type": "paragraph", "content": content}]})
}

fn row_of(pr: &Value, state: &str) -> Value {
    json!({"type": "tableRow", "content": [
        cell("tableCell", &words("PRJ-1")),
        cell("tableCell", &words("the change")),
        cell("tableCell", pr),
        cell("tableCell", &words(state)),
    ]})
}

fn table(third: &Value) -> Vec<Value> {
    let header = json!({"type": "tableRow", "content": [
        cell("tableHeader", &words("Subtask")), cell("tableHeader", &words("What")),
        cell("tableHeader", &words("Pull request")), cell("tableHeader", &words("State")),
    ]});
    vec![
        header,
        row_of(&words("billing #12"), "Open"),
        row_of(third, "Open"),
        row_of(&words("orders #2070"), "Open"),
    ]
}

fn smart_link(url: &str) -> Value {
    json!([{"type": "inlineCard", "attrs": {"url": url}}])
}

fn linked(url: &str) -> Value {
    json!([{"type": "text", "text": "#207", "marks": [{"type": "link", "attrs": {"href": url}}]}])
}

type Sent = Arc<Mutex<Vec<Value>>>;

fn board(rows: &[Value]) -> (MockTicketBoard, Sent) {
    let body = doc(&[
        heading("Status"),
        heading("Pull requests"),
        json!({"type": "table", "attrs": {"layout": "default"}, "content": rows}),
    ]);
    let mut board = MockTicketBoard::new();
    as_me(&mut board);
    board.expect_comments().returning(move |_| {
        Ok(vec![Comment::from_rest(&json!({
            "id": "63",
            "author": {"accountId": "me-id"},
            "body": body.clone(),
        }))])
    });
    board.expect_site().returning(|| "https://jira.test".into());
    let sent = Sent::default();
    let seen = Arc::clone(&sent);
    board.expect_edit_comment().returning(move |_, _, body| {
        let table = body["content"][2]["content"].as_array();
        *seen.lock().unwrap() = table.cloned().unwrap_or_default();
        Ok(Comment::default())
    });
    (board, sent)
}

fn edited(board: &MockTicketBoard, pr: &str, line: Option<&str>) -> Reply {
    let conn = memory();
    let dir = state();
    let row = Row {
        board,
        conn: &conn,
        state_dir: &dir,
        key: "PRJ-1",
        pr,
        pull: pr
            .rsplit_once('#')
            .map(|(name, number)| (format!("acme/{name}"), number.parse().unwrap())),
        dry_run: false,
    };
    match line {
        Some(line) => row.put(line),
        None => row.take_off(),
    }
}

fn after(rows: &[Value], pr: &str, line: Option<&str>) -> Vec<Value> {
    let (board, sent) = board(rows);
    edited(&board, pr, line).unwrap();
    let sent = sent.lock().unwrap().clone();
    sent
}

const MERGED: &str = "| PRJ-1 | the change | orders #207 | Merged (abc1234) |\n";

#[test]
fn the_prs_row_changes_and_the_other_rows_and_the_smart_link_stay() {
    let rows = table(&smart_link("https://jira.example/browse/PRJ-9"));
    let mut named = rows.clone();
    named[2] = row_of(&words("orders #207"), "Open");
    let sent = after(&named, "orders#207", Some(MERGED));
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[..2], named[..2]);
    assert_eq!(sent[3], named[3], "orders #2070 is another PR");
    assert!(sent[2].to_string().contains("Merged (abc1234)"));
    assert_eq!(sent[2]["content"][3]["type"], "tableCell");
}

#[test]
fn a_pr_with_no_row_gets_one_at_the_end() {
    let rows = table(&words("orders #207"));
    let sent = after(&rows, "web#5", Some("| PRJ-2 | more | web #5 | Open |\n"));
    assert_eq!(sent.len(), 5);
    assert!(sent[4].to_string().contains("web #5"));
    assert_eq!(sent[..4], rows[..]);
}

#[test]
fn a_cell_or_a_smart_link_to_the_pr_is_its_row_whatever_its_text() {
    for third in [linked(PR_207), smart_link(PR_207)] {
        let sent = after(&table(&third), "orders#207", Some(MERGED));
        assert_eq!(sent.len(), 4, "no second row");
        assert!(sent[2].to_string().contains("Merged (abc1234)"));
    }
}

#[test]
fn a_link_to_another_repo_or_to_a_longer_number_is_not_the_row() {
    for url in [
        "https://github.com/acme/billing/pull/207",
        "https://github.com/acme/orders/pull/2070",
    ] {
        let rows = table(&linked(url));
        let sent = after(
            &rows,
            "orders#207",
            Some("| PRJ-1 | x | orders #207 | Open |\n"),
        );
        assert_eq!(sent.len(), 5, "a new row for {url}");
        assert_eq!(sent[..4], rows[..]);
    }
}

#[test]
fn remove_takes_off_the_row_that_names_or_links_the_pr() {
    for third in [words("orders #207"), linked(PR_207)] {
        let rows = table(&third);
        let mut want = rows.clone();
        want.remove(2);
        assert_eq!(after(&rows, "orders#207", None), want);
    }
}

#[test]
fn remove_of_a_pr_with_no_row_refuses_and_sends_nothing() {
    let (board, sent) = board(&table(&words("orders #207")));
    let refused = edited(&board, "web#5", None).unwrap_err();
    assert!(refused.line.contains("web#5"), "{}", refused.line);
    assert!(sent.lock().unwrap().is_empty());
}

#[test]
fn a_file_that_is_not_one_table_row_is_refused() {
    let (board, sent) = board(&table(&words("orders #207")));
    let refused = edited(&board, "orders#207", Some("a line\n")).unwrap_err();
    assert!(
        refused.line.contains("one markdown table row"),
        "{}",
        refused.line
    );
    assert!(sent.lock().unwrap().is_empty());
}
