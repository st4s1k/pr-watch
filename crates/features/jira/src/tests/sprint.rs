use mockall::predicate::eq;
use prw_action::wire::Args;
use prw_core::jira::ticket::Sprint;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;

use super::*;

fn tk(raw: &str) -> TicketKey {
    raw.parse().unwrap()
}

fn sprint(id: i64, name: &str, state: &str) -> Sprint {
    Sprint {
        id: Some(id),
        name: name.into(),
        state: state.into(),
        ..Sprint::default()
    }
}

fn run_sprint(board: &MockTicketBoard, key: &str, target: &str) -> Reply {
    let dir = StateDir::from(std::path::PathBuf::from("/tmp/unused"));
    let args = Args::parse(&[]).unwrap();
    let word = Word::new(&dir, &args, board, None, None);
    SprintMove {
        key,
        sprint: target,
    }
    .run(&word)
}

#[test]
fn sprint_by_id_sets_sprint_without_listing_project_sprints() {
    let mut board = MockTicketBoard::new();
    board.expect_check_login().returning(|| Ok(()));
    board.expect_project_sprints().times(0);
    board
        .expect_set_sprint()
        .with(eq(tk("PRJ-12")), eq(42))
        .times(1)
        .returning(|_, _| Ok(()));

    let out = run_sprint(&board, "PRJ-12", "42").unwrap();

    assert_eq!(out, "PRJ-12 sprint: 42\n");
}

#[test]
fn sprint_active_resolves_the_projects_active_sprint() {
    let mut board = MockTicketBoard::new();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_project_sprints()
        .with(eq("PRJ"))
        .returning(|_| {
            Ok(vec![
                sprint(42, "Sprint 42", "active"),
                sprint(43, "Sprint 43", "future"),
            ])
        });
    board
        .expect_set_sprint()
        .with(eq(tk("PRJ-12")), eq(42))
        .times(1)
        .returning(|_, _| Ok(()));

    let out = run_sprint(&board, "PRJ-12", "active").unwrap();

    assert_eq!(out, "PRJ-12 sprint: Sprint 42\n");
}

#[test]
fn sprint_by_name_matches_case_insensitively() {
    let mut board = MockTicketBoard::new();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_project_sprints()
        .with(eq("PRJ"))
        .returning(|_| {
            Ok(vec![
                sprint(42, "Sprint 42", "active"),
                sprint(43, "Sprint 43", "future"),
            ])
        });
    board
        .expect_set_sprint()
        .with(eq(tk("PRJ-12")), eq(43))
        .times(1)
        .returning(|_, _| Ok(()));

    let out = run_sprint(&board, "PRJ-12", "sprint 43").unwrap();

    assert_eq!(out, "PRJ-12 sprint: Sprint 43\n");
}

#[test]
fn sprint_unknown_or_ambiguous_lists_options_and_sends_nothing() {
    let mut board = MockTicketBoard::new();
    board.expect_check_login().returning(|| Ok(()));
    board
        .expect_project_sprints()
        .with(eq("PRJ"))
        .returning(|_| {
            Ok(vec![
                sprint(42, "Sprint 42", "active"),
                sprint(44, "Sprint 44", "active"),
            ])
        });
    board.expect_set_sprint().times(0);

    let ambiguous = run_sprint(&board, "PRJ-12", "active").unwrap_err();
    let unknown = run_sprint(&board, "PRJ-12", "Sprint 99").unwrap_err();

    assert_eq!(ambiguous.code, 1);
    assert!(
        ambiguous.line.contains("Sprint 42 (42)") && ambiguous.line.contains("Sprint 44 (44)"),
        "{}",
        ambiguous.line
    );
    assert_eq!(unknown.code, 1);
    assert!(
        unknown.line.contains("Sprint 99") && unknown.line.contains("Sprint 42 (42)"),
        "{}",
        unknown.line
    );
}
