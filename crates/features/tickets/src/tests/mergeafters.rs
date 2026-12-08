use super::*;
use prw_core::jira::ticket::{Ticket, TicketStatus};
use prw_core::jira::Fail;
use prw_core::ticketboard::{BatchItem, MockTicketBoard};
use prw_store::store;

const PR: &str = "orders#219";

fn read(key: &str, name: &str, category: &str) -> BatchItem<Ticket> {
    let key: TicketKey = key.parse().unwrap();
    let mut ticket = Ticket::stub(key.clone());
    ticket.status = TicketStatus {
        name: name.into(),
        category: category.into(),
    };
    BatchItem {
        key,
        result: Ok(Some(ticket)),
    }
}

#[test]
fn a_deployed_or_done_ticket_leaves_and_a_testing_or_unread_one_stays() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    for key in ["PRJ-7", "PRJ-8", "PRJ-9", "PRJ-10"] {
        MergeAfter::add(&mut conn, PR, key).unwrap();
    }
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    board.expect_read_tickets().times(1).returning(|_, _| {
        vec![
            read("PRJ-7", "Testing", "indeterminate"),
            read("PRJ-8", "Deployed on DEV", "indeterminate"),
            read("PRJ-9", "Closed", "done"),
            BatchItem {
                key: "PRJ-10".parse().unwrap(),
                result: Err(Fail::Failed {
                    status: Some(500),
                    line: "Jira is down".into(),
                }),
            },
        ]
    });
    MergeAfters { board: &board }.follow(&mut conn);
    assert_eq!(
        MergeAfter::of(&conn, PR),
        [
            json!({"key": "PRJ-10", "status": "", "url": ""}),
            json!({"key": "PRJ-7", "status": "Testing", "url": "https://j.test/browse/PRJ-7"}),
        ]
    );
}

#[test]
fn nothing_kept_reads_nothing() {
    let mut conn = store::open(std::path::Path::new(":memory:")).unwrap();
    let mut board = MockTicketBoard::new();
    board.expect_read_tickets().never();
    MergeAfters { board: &board }.follow(&mut conn);
}

#[test]
fn a_key_said_while_jira_reads_is_kept_and_a_cleared_pr_stays_clear() {
    const OTHER: &str = "orders#220";
    let path = std::env::temp_dir().join(format!("prw-mergeafters-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut conn = store::open(&path).unwrap();
    MergeAfter::add(&mut conn, PR, "PRJ-7").unwrap();
    MergeAfter::add(&mut conn, OTHER, "PRJ-7").unwrap();
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .return_const("https://j.test".to_string());
    let meanwhile = path.clone();
    board.expect_read_tickets().times(1).returning(move |_, _| {
        let mut word = store::open(&meanwhile).unwrap();
        MergeAfter::add(&mut word, PR, "PRJ-11").unwrap();
        MergeAfter::clear(&mut word, OTHER).unwrap();
        vec![read("PRJ-7", "Testing", "indeterminate")]
    });
    MergeAfters { board: &board }.follow(&mut conn);
    let keys = |pr: &str| -> Vec<Value> {
        MergeAfter::of(&conn, pr)
            .iter()
            .map(|one| one["key"].clone())
            .collect()
    };
    assert_eq!(keys(PR), [json!("PRJ-11"), json!("PRJ-7")]);
    assert_eq!(keys(OTHER), Vec::<Value>::new());
    let _ = std::fs::remove_file(&path);
}
