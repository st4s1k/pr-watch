use super::*;
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::MockTicketBoard;
use prw_sessions::lane::Direct;
use prw_store::store;
use prw_types::statedir::StateDir;
use std::sync::Arc;

#[test]
fn each_press_calls_its_own_owner() {
    let dir = StateDir::new(std::env::temp_dir().join(format!("prw-press-{}", std::process::id())));
    let mut conn = store::open(&dir.join("pr-watch.db")).unwrap();
    let reg = Arc::new(Registry::default());
    let sessions = MockSessions::new();
    let programs = MockPrograms::new();
    let claude = MockProvider::new();
    let notifier = MockNotifier::new();
    let press = Press {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        now: 1,
    };
    let mut board = MockTicketBoard::new();
    board.expect_signed_in().returning(|| false);
    let mut said = |button| {
        let whole = Press::whole(&conn, &button);
        let done = if whole {
            press.run_whole(&mut conn, &board, &button)
        } else {
            press.run_in(&Direct::on(&mut conn), &board, button, &Value::Null)
        };
        done.map_err(|why| why.to_string())
    };
    let key = "PRJ-1";

    assert_eq!(
        said(TicketButton::Start { key, full: None }),
        Err("PRJ-1 is not among your tickets: the check reads Jira".into())
    );
    assert_eq!(
        said(TicketButton::Build(key)),
        Err("PRJ-1 is not started: Build it takes a plan that is ready".into())
    );
    assert_eq!(
        said(TicketButton::Mine(key)),
        Err("Pick your skill first: Settings › Tickets › Start in my session".into())
    );
    assert_eq!(
        said(TicketButton::Auto { key, on: true }),
        Err("no session of PR Watch's is on PRJ-1".into())
    );
    assert_eq!(
        said(TicketButton::Mark {
            key,
            marks: Vec::new()
        }),
        Err("It asks you nothing now".into())
    );
    assert_eq!(
        said(TicketButton::Choose {
            key,
            asked: Value::Null
        }),
        Err("PR Watch's session is not asking in PRJ-1's window".into())
    );
    assert_eq!(
        said(TicketButton::JiraMove {
            key,
            point: "merged",
            yes: true
        }),
        Err("There is nothing to move.".into())
    );
    assert_eq!(
        said(TicketButton::Answer { key, text: "" }),
        Err("Write your answer".into())
    );
    assert_eq!(
        said(TicketButton::Decision {
            key,
            text: "",
            link: ""
        }),
        Err("An answer is 1 to 20000 characters".into())
    );
    assert!(said(TicketButton::QuestionDismiss { key, id: "q1" })
        .unwrap_err()
        .contains("q1"));
}
