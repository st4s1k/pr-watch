use super::*;
use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::MockTicketBoard;
use prw_sessions::lane::Direct;
use prw_store::keep::Keep;
use prw_store::store::{self, Db};
use prw_types::claim::{Claim, Holder};
use prw_types::statedir::StateDir;
use serde_json::json;
use std::cell::RefCell;
use std::sync::Arc;

type Change = Box<dyn FnOnce(&mut Db)>;

struct Meanwhile<'a> {
    conn: RefCell<&'a mut Db>,
    change: RefCell<Option<Change>>,
}

impl Lane for Meanwhile<'_> {
    fn read<T>(&self, job: impl FnOnce(&Db) -> T) -> Result<T, prw_sessions::Error> {
        Ok(job(&self.conn.borrow()))
    }

    fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Db) -> T + Send + 'static,
    ) -> Result<T, prw_sessions::Error> {
        let mut conn = self.conn.borrow_mut();
        if let Some(change) = self.change.borrow_mut().take() {
            change(&mut conn);
        }
        Ok(job(&mut conn))
    }
}

const KEY: &str = "PRJ-7";

fn claimed(conn: &Db, by: &str) {
    let claim = Claim {
        holder: Holder::Tool(by.into()),
        at: "2026-12-18T10:00:00Z".into(),
    };
    Keep::on(conn)
        .note_put(prw_store::claimed::NOTE, KEY, &claim.note().to_string())
        .unwrap();
}

fn changed(name: &str, button: TicketButton, change: Change) -> (Result<String, Error>, Db) {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-press-{name}-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(dir.join(""));
    std::fs::create_dir_all(dir.join("")).unwrap();
    std::fs::write(dir.config(), "{}").unwrap();
    let work = dir.ticket_work(&KEY.parse().unwrap());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        work.join("plan.md"),
        "## Steps\n\n- Agent: Build the cap\n- You: Check the cap on staging\n",
    )
    .unwrap();
    let mut conn = store::open(&dir.db()).unwrap();
    claimed(&conn, "the board");
    let reg = Arc::new(Registry::default());
    let (sessions, programs) = (MockSessions::new(), MockPrograms::new());
    let (claude, notifier) = (MockProvider::new(), MockNotifier::new());
    let mut board = MockTicketBoard::new();
    board.expect_signed_in().returning(|| false);
    let said = Press {
        run: &crate::ticketrun::TicketRun {
            state_dir: &dir,
            sessions: &sessions,
            programs: &programs,
            claude: &claude,
            sorting: &crate::runparts::RunParts::sorting(),
            notifier: &notifier,
            jira: None,
            git: None,
            branches: None,
            reads: None,
        },
        reg: &reg,
        now: 1,
    }
    .run_in(
        &Meanwhile {
            conn: RefCell::new(&mut conn),
            change: RefCell::new(Some(change)),
        },
        &board,
        button,
        None,
    );
    (said, conn)
}

#[test]
fn an_unclaim_of_a_claim_changed_meanwhile_is_stale_and_writes_nothing() {
    let (said, conn) = changed(
        "unclaim-stale",
        TicketButton::Unclaim(KEY),
        Box::new(|conn| claimed(conn, "another tool")),
    );

    assert!(matches!(said, Err(Error::Stale)), "{said:?}");
    let kept = prw_store::claimed::Claims(&conn).kept(&KEY.parse().unwrap());
    assert_eq!(
        kept.map(|claim| claim.holder),
        Some(Holder::Tool("another tool".into()))
    );
}

#[test]
fn a_give_of_a_step_given_meanwhile_is_stale_and_writes_nothing() {
    let (said, conn) = changed(
        "give-stale",
        TicketButton::Steps {
            key: KEY,
            does: "give",
            step: "Build the cap",
        },
        Box::new(|conn| {
            Keep::on(conn)
                .note_put(
                    "ticket-steps",
                    KEY,
                    &json!({"owners": {"Build the cap": "you"}}).to_string(),
                )
                .unwrap();
        }),
    );

    assert!(matches!(said, Err(Error::Stale)), "{said:?}");
    let note = Keep::on(&conn).note_get("ticket-steps", KEY).unwrap();
    assert_eq!(
        note.as_deref(),
        Some(
            json!({"owners": {"Build the cap": "you"}})
                .to_string()
                .as_str()
        )
    );
}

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
            sorting: &crate::runparts::RunParts::sorting(),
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
        press
            .run_in(&Direct::on(&mut conn), &board, button, None)
            .map_err(|why| why.to_string())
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
            asked: serde_json::Value::Null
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
