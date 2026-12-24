use std::path::PathBuf;
use std::sync::Arc;

use prw_action::action::TicketWord;
use prw_answers::ticketpictures::PictureSize;
use prw_core::cli::Cli;
use prw_core::jira::Fail;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::MockTicketBoard;
use prw_sessions::record::Record;
use prw_store::keep::Keep;
use prw_tickets::event::StepEvent;
use prw_tickets::ticket::Ticket;
use prw_tickets::{Asked, Words};
use prw_types::claim::{Claim, Holder};
use serde_json::{json, Value};

use super::TicketRoutes;
use crate::chatroutes::tests as chatroutes;
use crate::runtime::tests::{Jobs, Lean, TestParts};

const KEY: &str = "PRJ-7199";
const SESSION: &str = "PRJ-7199-plan";

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap())
}

async fn read_row(lean: &Lean) {
    lean.runtime
        .job(|db| {
            prw_store::claimed::Claims(db)
                .keep_read(Arc::new(
                    json!({"rows": [{"key": KEY, "mine": true, "title": "Add the flag",
                    "category": "new", "status": "To Do"}]}),
                ))
                .unwrap();
        })
        .await
        .unwrap();
}

async fn plan_session(lean: &Lean, cli: Cli) {
    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .job(move |db| {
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
        .job(move |db| {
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
    move |rt| {
        let button = prw_action::action::TicketButton::parse(word, &request);
        let version = prw_types::StateVersion::deserialize_opt(&request["version"])
            .ok()
            .flatten();
        match TicketRoutes::press_typed(rt, button, version) {
            Ok(outcome) => (200, json!({"ok": true, "message": outcome.message})),
            Err(err) => (
                err.refusal.kind.code(),
                json!({"ok": false, "message": err.refusal.words}),
            ),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_moves_list_does_not_block_writer_while_jira_answers() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.board = MockTicketBoard::new();
    parts.board.expect_site().returning(String::new);
    parts.board.expect_sign_in().returning(|| Ok(()));
    parts.board.expect_project_statuses().returning(move |_| {
        hold();
        Err(Fail::NoLogin("no login".into()))
    });
    let lean = Lean::start("tickets-moves", parts).await;
    read_row(&lean).await;

    let (free, answer) = chatroutes::call(&lean, &gate, |rt| {
        prw_answers::refusal::Refusal::json_result(TicketRoutes::moves_typed(rt, true))
    })
    .await;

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
    parts.board.expect_sign_in().returning(|| Ok(()));
    parts.board.expect_check_login().returning(move || {
        hold();
        Err(Fail::NoLogin("no login".into()))
    });
    let lean = Lean::start("tickets-jiramove", parts).await;
    lean.runtime
        .job(|db| {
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
async fn a_carried_jira_move_press_does_not_block_writer_while_jira_answers() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.board = MockTicketBoard::new();
    parts.board.expect_site().returning(String::new);
    parts.board.expect_sign_in().returning(|| Ok(()));
    parts.board.expect_check_login().returning(move || {
        hold();
        Err(Fail::NoLogin("no login".into()))
    });
    let lean = Lean::start("tickets-carry", parts).await;
    lean.runtime
        .job(|db| {
            Keep::on(db)
                .note_put(
                    "jira-move",
                    KEY,
                    &json!({"state": "asked", "point": "hand", "issue": KEY, "target": "Closed",
                        "column": "merged", "step": "done", "carry": true})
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
            json!({"key": KEY, "point": "hand", "yes": true}),
        ),
    )
    .await;

    lean.end().await;
    assert!(free, "a write waited behind Jira");
    assert_eq!(answer.0, 400, "{}", answer.1);
}

async fn claimed_by(lean: &Lean, holder: Holder) {
    lean.runtime
        .job(move |db| {
            let claim = Claim {
                holder,
                at: "2026-12-18T10:00:00Z".into(),
            };
            Keep::on(db)
                .note_put(prw_store::claimed::NOTE, KEY, &claim.note().to_string())
                .unwrap();
        })
        .await
        .unwrap();
}

fn running(name: &str) {
    let claude = home().join("claude");
    std::fs::create_dir_all(claude.join("sessions")).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);
    std::fs::write(
        claude.join("sessions/holder.json"),
        json!({"pid": std::process::id(), "sessionId": "s-holder", "cwd": "/work/orders",
            "name": name, "status": "idle",
            "messagingSocketPath": home().join("holder.sock").display().to_string(),
            "startedAt": 1_000, "updatedAt": 2_000})
        .to_string(),
    )
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unclaim_press_does_not_block_writer_while_the_holder_is_told() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.claude.expect_message().returning(move |_, _, _| {
        hold();
        Ok("SENT".into())
    });
    let lean = Lean::start("tickets-unclaim", parts).await;
    read_row(&lean).await;
    running("PRJ-7199-orders");
    claimed_by(&lean, Holder::Session("PRJ-7199-orders".into())).await;

    let (free, answer) = chatroutes::call(
        &lean,
        &gate,
        press(TicketWord::Unclaim, json!({"key": KEY})),
    )
    .await;

    let held = lean
        .runtime
        .job(|db| prw_tickets::Claims::held(db, KEY))
        .await
        .unwrap();
    lean.end().await;
    assert!(free, "a write waited behind the session");
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(held, None, "the claim is given back");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_give_press_does_not_block_writer_while_the_session_ends() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-give", parts).await;
    read_row(&lean).await;
    plan_session(&lean, Cli::Claude).await;
    let work = lean.state_dir.ticket_work(&KEY.parse().unwrap());
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        work.join("plan.md"),
        "## Steps\n\n- Agent: Build the cap\n- You: Check the cap on staging\n",
    )
    .unwrap();

    let (free, answer) = chatroutes::call(
        &lean,
        &gate,
        press(
            TicketWord::Steps,
            json!({"key": KEY, "does": "give", "step": "Build the cap"}),
        ),
    )
    .await;

    let own = lean
        .runtime
        .job(|db| prw_tickets::Claims::own_task(db, KEY))
        .await
        .unwrap();
    lean.end().await;
    assert!(free, "a write waited behind the host");
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert!(own.is_some(), "the ticket is your own task");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_mine_press_does_not_block_writer_while_your_session_opens() {
    let (gate, hold) = chatroutes::holding();
    let mut parts = TestParts::new();
    parts.sessions = chatroutes::hosts(&hold);
    parts.programs = chatroutes::pruning();
    let lean = Lean::start("tickets-mine", parts).await;
    chatroutes::claude_installed();
    let skill = home().join(".claude/skills/my-skill");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "---\nname: my-skill\n---\n").unwrap();
    let instructions = lean.state_dir.join("instructions");
    std::fs::create_dir_all(&instructions).unwrap();
    std::fs::write(
        instructions.join("mine.json"),
        json!({"skill": "my-skill"}).to_string(),
    )
    .unwrap();
    let repo = home().join("Workspace/orders");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(
        lean.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders", "path": repo}]}).to_string(),
    )
    .unwrap();
    read_row(&lean).await;

    let (free, answer) =
        chatroutes::call(&lean, &gate, press(TicketWord::Mine, json!({"key": KEY}))).await;

    let held = lean
        .runtime
        .job(|db| prw_tickets::Claims::held(db, KEY))
        .await
        .unwrap();
    lean.end().await;
    assert!(free, "a write waited behind the host");
    assert_eq!(answer.0, 400, "{}", answer.1);
    assert_eq!(held, None, "a failed open gives the claim back");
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
        .job(|db| prw_tickets::question::Question::asked(db, KEY))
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
        .job(|db| {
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
        .job(|db| Ticket::of(db, KEY).step_word())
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
        TicketRoutes::press_typed(
            &rt,
            prw_action::action::TicketButton::Stop(KEY),
            Some(prw_types::StateVersion::new(9999)),
        )
    })
    .await
    .unwrap();
    gate.let_go();

    let step = lean
        .runtime
        .job(|db| Ticket::of(db, KEY).step_word())
        .await
        .unwrap();
    lean.end().await;
    let err = answer.unwrap_err();
    assert_eq!(err.refusal.kind.code(), 409, "{}", err.refusal.words);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_ticket_refresh_finishing_after_shutdown_logs_no_save_error() {
    let mut parts = TestParts::signed_in();
    parts.board.expect_check_login().returning(|| Ok(()));
    parts.board.expect_all_statuses().returning(|| Ok(vec![]));
    parts
        .board
        .expect_me()
        .returning(|| Err(Fail::NoLogin("no login".into())));
    let lean = Lean::start("tickets-shutdown", parts).await;
    lean.runtime.shutdown("update swap").await;

    let rt = Arc::clone(&lean.runtime);
    let _ = tokio::task::spawn_blocking(move || TicketRoutes::tab_read_typed(&rt, true))
        .await
        .unwrap();

    let actions =
        std::fs::read_to_string(lean.state_dir.log(prw_core::log::ACTIONS)).unwrap_or_default();
    lean.end().await;
    assert!(
        !actions.contains("save failed (apply fetched tickets)"),
        "{actions}"
    );
}

const KEYCHAIN: &str = "the keychain did not give the Jira login: the keychain is locked";

fn signed_out_once(out: SignedOut) -> TestParts {
    let mut parts = TestParts::new();
    parts.board.checkpoint();
    parts
        .board
        .expect_sign_in()
        .times(1)
        .return_once(move || Err(out));
    parts
}

fn locked_once() -> TestParts {
    signed_out_once(SignedOut::Unread(Fail::Failed {
        status: None,
        line: KEYCHAIN.into(),
    }))
}

#[test]
fn a_tickets_comments_and_pictures_say_why_the_jira_login_is_not_there_from_one_ask() {
    let folder = std::env::temp_dir().join(format!("prw-login-reason-{}", std::process::id()));
    let state_dir = prw_types::statedir::StateDir::new(folder.clone());
    prw_store::store::Store::open_app(&state_dir).unwrap();
    let comments = |parts: TestParts| {
        TicketRoutes::comments_typed(&state_dir, &parts, KEY)
            .unwrap()
            .message
    };
    let pictures = |parts: TestParts| {
        TicketRoutes::pictures_typed(&parts, KEY)
            .unwrap_err()
            .to_string()
    };
    let picture = |parts: TestParts| {
        TicketRoutes::picture_typed(&parts, "5", PictureSize::Full)
            .unwrap_err()
            .to_string()
    };

    assert_eq!(
        comments(locked_once()),
        format!("Can't read Jira comments: {KEYCHAIN}")
    );
    for said in [pictures(locked_once()), picture(locked_once())] {
        assert_eq!(said, format!("Can't read Jira pictures: {KEYCHAIN}"));
    }

    let nothing_saved = || signed_out_once(SignedOut::NothingSaved);
    assert_eq!(
        comments(nothing_saved()),
        "Can't read Jira comments: no Jira login"
    );
    for said in [pictures(nothing_saved()), picture(nothing_saved())] {
        assert_eq!(said, "Can't read Jira pictures: no Jira login");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn press_ui_typed_mark_accepts_round_and_sends_it() {
    let mut parts = TestParts::new();
    parts.programs = chatroutes::pruning();
    parts.sessions.expect_send().times(1).returning(|_, text| {
        assert!(text.contains("Accepted your recommended answer: Keep the fee."));
        Ok(())
    });
    let lean = Lean::start("tickets-mark-ui", parts).await;
    read_row(&lean).await;
    plan_session(&lean, Cli::Claude).await;
    let (text, questions) = prw_tickets::round_lines(&[Asked {
        question: "Keep the fee?".into(),
        recommended: "Keep the fee.".into(),
        ..Asked::default()
    }])
    .unwrap();
    asking(&lean, Box::leak(text.into_boxed_str()), questions).await;

    let rt = Arc::clone(&lean.runtime);
    let press = prw_answers::tickets::TicketPress::Mark {
        marks: vec![json!({"n": 0, "accept": true})],
    };
    let res =
        tokio::task::spawn_blocking(move || TicketRoutes::press_ui_typed(&rt, KEY, None, &press))
            .await
            .unwrap();
    assert!(res.is_ok(), "{res:?}");

    let open = lean
        .runtime
        .job(|db| prw_tickets::question::Question::asked(db, KEY))
        .await
        .unwrap();
    lean.end().await;
    assert!(open.is_none(), "round answered and closed");
}
