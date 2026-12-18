use std::sync::Arc;

use prw_action::action::TicketWord;
use prw_core::cli::Cli;
use prw_core::jira::Fail;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::ticketboard::MockTicketBoard;
use prw_sessions::record::Record;
use prw_store::keep::Keep;
use prw_tickets::event::StepEvent;
use prw_tickets::ticket::Ticket;
use prw_tickets::{Asked, Words};
use serde_json::{json, Value};

use super::TicketRoutes;
use crate::chatroutes::tests as chatroutes;
use crate::runtime::tests::{Lean, TestParts};

const KEY: &str = "PRJ-7199";
const SESSION: &str = "PRJ-7199-plan";

async fn read_row(lean: &Lean) {
    lean.runtime
        .write(|db| {
            prw_store::claimed::Claims(db)
                .keep_read(
                    &json!({"rows": [{"key": KEY, "mine": true, "title": "Add the flag",
                    "category": "new", "status": "To Do"}]}),
                )
                .unwrap();
        })
        .await
        .unwrap();
}

async fn plan_session(lean: &Lean, cli: Cli) {
    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .write(move |db| {
            let sid: prw_types::SessionId = SESSION.parse().unwrap();
            let record = Record {
                kind: Kind::Plan,
                key: prw_sessions::SessionKey::parse(KEY),
                host: Some(sid.clone()),
                cli,
                ..Record::new(sid)
            };
            Record::claim(db, &record, false).unwrap();
            Ticket::of(db, KEY)
                .move_as(db, &reg, StepEvent::Read, Who::You, None, 100)
                .unwrap();
        })
        .await
        .unwrap();
}

async fn asking(lean: &Lean, text: &'static str, questions: Vec<Value>) {
    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .write(move |db| {
            Words {
                session: SESSION,
                key: KEY,
            }
            .ask(&reg, db, text, &questions, 100)
            .unwrap();
        })
        .await
        .unwrap();
}

fn press(
    word: TicketWord,
    request: Value,
) -> impl FnOnce(&Arc<crate::runtime::AppRuntime>) -> (u16, Value) + Send + 'static {
    move |rt| TicketRoutes::press(rt, word, &request)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_moves_list_does_not_block_writer_while_jira_answers() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.board = MockTicketBoard::new();
    parts.board.expect_site().returning(String::new);
    parts.board.expect_signed_in().returning(|| true);
    parts.board.expect_project_statuses().returning(move |_| {
        hold();
        Err(Fail::NoLogin("no login".into()))
    });
    let lean = Lean::start("tickets-moves", parts).await;
    read_row(&lean).await;

    let (free, answer) = chatroutes::call(&lean, &gate, |rt| TicketRoutes::moves(rt, true)).await;

    lean.end().await;
    assert!(free, "a write waited behind Jira");
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert!(
        answer.1["error"].as_str().unwrap().contains("failed"),
        "{}",
        answer.1
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_jira_move_press_does_not_block_writer_while_jira_answers() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.board = MockTicketBoard::new();
    parts.board.expect_site().returning(String::new);
    parts.board.expect_signed_in().returning(|| true);
    parts.board.expect_check_login().returning(move || {
        hold();
        Err(Fail::NoLogin("no login".into()))
    });
    let lean = Lean::start("tickets-jiramove", parts).await;
    lean.runtime
        .write(|db| {
            Keep::on(db)
                .note_put(
                    "jira-move",
                    KEY,
                    &json!({"state": "asked", "point": "merge", "issue": KEY, "target": "Closed",
                        "column": "merged", "step": "done"})
                    .to_string(),
                )
                .unwrap();
        })
        .await
        .unwrap();

    let (free, answer) = chatroutes::call(
        &lean,
        &gate,
        press(
            TicketWord::JiraMove,
            json!({"key": KEY, "point": "merge", "yes": true}),
        ),
    )
    .await;

    lean.end().await;
    assert!(free, "a write waited behind Jira");
    assert_eq!(answer.0, 400, "{}", answer.1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_press_does_not_block_writer_while_the_session_is_told() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-answer", parts).await;
    plan_session(&lean, Cli::Claude).await;
    asking(&lean, "Which flag?", Vec::new()).await;

    let (free, answer) = chatroutes::call(
        &lean,
        &gate,
        press(
            TicketWord::Answer,
            json!({"key": KEY, "text": "the nullable one"}),
        ),
    )
    .await;

    let open = lean
        .runtime
        .write(|db| prw_tickets::question::Question::asked(db, KEY))
        .await
        .unwrap();
    lean.end().await;
    assert!(free, "a write waited behind the session");
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(open, None, "the answer closes the question");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_mark_press_does_not_block_writer_while_the_session_is_told() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-mark", parts).await;
    plan_session(&lean, Cli::Claude).await;
    let (text, questions) = prw_tickets::round_lines(&[Asked {
        question: "Which flag?".into(),
        ..Asked::default()
    }])
    .unwrap();
    asking(&lean, Box::leak(text.into_boxed_str()), questions).await;

    let (free, answer) = chatroutes::call(
        &lean,
        &gate,
        press(
            TicketWord::Mark,
            json!({"key": KEY, "marks": [{"n": 0, "text": "the nullable one"}]}),
        ),
    )
    .await;

    lean.end().await;
    assert!(free, "a write waited behind the session");
    assert_eq!(answer.0, 200, "{}", answer.1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_choose_press_does_not_block_writer_while_the_window_takes_the_keys() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-choose", parts).await;
    plan_session(&lean, Cli::Agy).await;
    lean.runtime
        .write(|db| {
            Keep::on(db)
                .note_put(
                    prw_sessions::event::ASKING,
                    SESSION,
                    &json!({"id": "call-1", "args": {"questions": [{"question": "Which?",
                        "options": [{"label": "A"}, {"label": "B"}]}]}})
                    .to_string(),
                )
                .unwrap();
        })
        .await
        .unwrap();

    let (free, answer) = chatroutes::call(
        &lean,
        &gate,
        press(
            TicketWord::Choose,
            json!({"key": KEY, "id": "call-1", "question": 0, "choice": 1}),
        ),
    )
    .await;

    lean.end().await;
    assert!(free, "a write waited behind the window");
    assert_eq!(answer.0, 200, "{}", answer.1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_press_does_not_block_writer_while_the_session_ends() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-stop", parts).await;
    plan_session(&lean, Cli::Claude).await;

    let (free, answer) =
        chatroutes::call(&lean, &gate, press(TicketWord::Stop, json!({"key": KEY}))).await;

    let step = lean
        .runtime
        .write(|db| Ticket::of(db, KEY).step_word())
        .await
        .unwrap();
    lean.end().await;
    assert!(free, "a write waited behind the host");
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(step.as_deref(), Some("stopped"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_press_on_a_changed_ticket_answers_409_and_ends_nothing() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-stale", parts).await;
    plan_session(&lean, Cli::Claude).await;

    let rt = Arc::clone(&lean.runtime);
    let answer = tokio::task::spawn_blocking(move || {
        TicketRoutes::press(&rt, TicketWord::Stop, &json!({"key": KEY, "version": 9999}))
    })
    .await
    .unwrap();
    gate.let_go();

    let step = lean
        .runtime
        .write(|db| Ticket::of(db, KEY).step_word())
        .await
        .unwrap();
    lean.end().await;
    assert_eq!(answer.0, 409, "{}", answer.1);
    assert_eq!(step.as_deref(), Some("read"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_start_press_does_not_block_writer_while_the_session_starts() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-start", parts).await;
    chatroutes::claude_installed();
    let skill = lean
        .state_dir
        .session_skills()
        .join("skills/prw-pr-implement");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    read_row(&lean).await;

    let (free, answer) =
        chatroutes::call(&lean, &gate, press(TicketWord::Start, json!({"key": KEY}))).await;

    lean.end().await;
    assert!(free, "a write waited behind the host");
    assert_ne!(answer.0, 500, "{}", answer.1);
}
