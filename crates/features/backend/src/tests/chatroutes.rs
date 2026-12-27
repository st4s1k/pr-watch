use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use prw_chat::widget::Widget;
use prw_core::githost::MockGitHost;
use prw_core::jira::ticket::Person;
use prw_core::jira::Fail;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, StartError};
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::ticketfields::TicketFields;
use prw_core::ticketboard::MockTicketBoard;
use prw_core::HostError;
use prw_core::{PlanError, TurnError};
use prw_store::chat::Chat;
use prw_store::store::params;
use prw_types::ticketkey::TicketKey;
use serde_json::{json, Value};

use super::ChatRoutes;
use crate::runtime::tests::{a_second_write_comes_back_at_once, Gate, Jobs, Lean, TestParts};
use crate::sessions::SessionRoutes;
use prw_answers::chat::{ChatPress, ChatSend, WidgetAction};

type Route = fn(&Arc<crate::runtime::AppRuntime>, &str) -> (u16, Value);

const SESSION: &str = "chat-1";
const SURFACE: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"draft","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"Column","children":["create"]},{"id":"create","component":"Button","child":"create_label","action":{"event":{"name":"create","context":{"key":"PRJ-1"}}}},{"id":"create_label","component":"Text","text":"Create it"}],"dataModel":{}}}"#;

pub(crate) fn holding() -> (Gate, Arc<dyn Fn() + Send + Sync>) {
    let (gate, entered, go) = Gate::pair();
    let first = AtomicBool::new(true);
    let hold = move || {
        if first.swap(false, Ordering::SeqCst) {
            let _ = entered.send(());
            let _ = go.lock().unwrap().recv();
        }
    };
    (gate, Arc::new(hold))
}

fn mock_sessions() -> MockSessions {
    MockSessions::new()
}

fn mock_board() -> MockTicketBoard {
    MockTicketBoard::new()
}

pub(crate) fn hosts(hold: &Arc<dyn Fn() + Send + Sync>) -> MockSessions {
    let mut sessions = mock_sessions();
    sessions.expect_list().returning(Vec::new);
    let held = Arc::clone(hold);
    sessions.expect_info().returning(move |id| {
        held();
        Err(ClientError::NotRunning(id.to_string()))
    });
    let held = Arc::clone(hold);
    sessions.expect_end().returning(move |_| {
        held();
        Ok(())
    });
    let held = Arc::clone(hold);
    sessions.expect_send().returning(move |_, _| {
        held();
        Ok(())
    });
    let held = Arc::clone(hold);
    sessions.expect_press().returning(move |_, _| {
        held();
        Ok(())
    });
    let held = Arc::clone(hold);
    sessions.expect_start().returning(move |_, _, _, _| {
        held();
        Err(StartError::EndedAtOnce("no host".into()))
    });
    sessions
}

pub(crate) fn pruning() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    programs
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap())
}

pub(crate) fn claude_installed() {
    std::fs::create_dir_all(home().join(".local/bin")).unwrap();
    std::fs::write(home().join(".local/bin/claude"), "").unwrap();
    std::fs::create_dir_all(home().join("release/skills")).unwrap();
    std::env::set_var("PRW_RELEASE_DIR", home().join("release"));
    std::env::remove_var("CLAUDE_CONFIG_DIR");
}

async fn chat_in(lean: &Lean, session: &'static str) -> String {
    lean.runtime
        .job(move |db| {
            let chat = Chat::open_record(db, &json!({}), 100).unwrap();
            if !session.is_empty() {
                db.write(|tx| {
                    tx.exec(
                        "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, now)
                         VALUES (?1, 'chat', '', '', 'chat', ?1, '', 100, ?2, '', 100, '')",
                        params![SESSION, session],
                    )
                })
                .unwrap();
                Chat::set(db, &chat.id, Some(SESSION), "started", "").unwrap();
            }
            chat.id
        })
        .await
        .unwrap()
}

pub(crate) async fn call(
    lean: &Lean,
    gate: &Gate,
    route: impl FnOnce(&Arc<crate::runtime::AppRuntime>) -> (u16, Value) + Send + 'static,
) -> (bool, (u16, Value)) {
    let rt = Arc::clone(&lean.runtime);
    let pressed = tokio::task::spawn_blocking(move || route(&rt));
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    (free, pressed.await.unwrap())
}

async fn draft_in(lean: &Lean, chat: &str, draft: Value) {
    let (chat, data) = (chat.to_string(), draft.to_string());
    lean.runtime
        .job(move |db| {
            db.write(|tx| {
                tx.exec(
                    "INSERT OR REPLACE INTO drafts (chat, data) VALUES (?1, ?2)",
                    params![chat, data],
                )
            })
        })
        .await
        .unwrap()
        .unwrap();
}

async fn draft_of(lean: &Lean, chat: &str) -> Option<Value> {
    let chat = chat.to_string();
    lean.runtime
        .job(move |db| {
            let data: Option<String> = db
                .rx()
                .query_opt("SELECT data FROM drafts WHERE chat = ?1", [chat], |row| {
                    row.get(0)
                })
                .unwrap();
            data.and_then(|data| serde_json::from_str(&data).ok())
        })
        .await
        .unwrap()
}

fn fresh(mode: &str, version: i64) -> Value {
    json!({"version": version, "mode": mode, "key": "PRJ-9", "body": "", "before": null, "plan": null,
        "history": [], "shown": {},
        "fields": {"type": "Task", "assignee": "", "sprint": "", "project": "PRJ", "parent": "",
            "answers": "", "summary": "Add the flag", "labels": [], "priority": "", "like": "",
            "looks-like": "", "links": []}})
}

fn waiting_board(hold: &Arc<dyn Fn() + Send + Sync>) -> MockTicketBoard {
    let mut board = mock_board();
    board.expect_site().returning(String::new);
    let held = Arc::clone(hold);
    board.expect_check_login().returning(move || {
        held();
        Err(Fail::NoLogin("no login".into()))
    });
    board
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_and_draft_calls_do_not_block_writer() {
    let cases: [(&str, Route); 2] = [
        ("close", |rt, id| {
            prw_answers::refusal::Refusal::json_result(
                ChatRoutes::press_typed(rt, &ChatPress::Close { id: id.into() }).map(|o| o.raw),
            )
        }),
        ("model", |rt, id| {
            prw_answers::refusal::Refusal::json_result(
                ChatRoutes::press_typed(
                    rt,
                    &ChatPress::Model {
                        id: id.into(),
                        model: String::new(),
                        effort: "high".into(),
                    },
                )
                .map(|o| o.raw),
            )
        }),
    ];
    for (name, route) in cases {
        let (gate, hold) = holding();
        let mut parts = TestParts::new();
        parts.sessions = hosts(&hold);
        parts.programs = pruning();
        let lean = Lean::start(&format!("chat-routes-{name}"), parts).await;
        claude_installed();
        let id = chat_in(&lean, "idle").await;

        let (free, answer) = call(&lean, &gate, move |rt| route(rt, &id)).await;

        lean.end().await;
        assert!(free, "{name}: a write waited behind the host");
        assert_ne!(answer.0, 500, "{name}: {}", answer.1);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_that_starts_the_session_does_not_block_writer() {
    let (gate, hold) = holding();
    let mut parts = TestParts::new();
    parts.sessions = hosts(&hold);
    parts.programs = pruning();
    let lean = Lean::start("chat-routes-send", parts).await;
    claude_installed();
    let id = chat_in(&lean, "").await;

    let (free, answer) = call(&lean, &gate, move |rt| {
        prw_answers::refusal::Refusal::json_result(
            ChatRoutes::press_typed(
                rt,
                &ChatPress::Send {
                    id,
                    send: ChatSend {
                        text: String::new(),
                        texts: Vec::new(),
                        files: Vec::new(),
                        start: true,
                    },
                },
            )
            .map(|o| o.raw),
        )
    })
    .await;

    lean.end().await;
    assert!(free, "a write waited behind the host");
    assert_ne!(answer.0, 500, "{}", answer.1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_widget_press_does_not_block_writer_while_the_session_is_told() {
    let (gate, hold) = holding();
    let mut parts = TestParts::new();
    parts.sessions = hosts(&hold);
    parts.programs = pruning();
    let lean = Lean::start("chat-routes-widget", parts).await;
    claude_installed();
    let id = chat_in(&lean, "idle").await;
    let kept = id.clone();
    let n = lean
        .runtime
        .job(move |db| {
            let chat = Chat::get(db, &kept).unwrap();
            Widget::new(db, &chat, 200).keep(&[SURFACE]).unwrap();
            Chat::messages(db, &kept, 0)
                .iter()
                .find(|one| one["kind"] == "surface")
                .and_then(|one| one["n"].as_i64())
                .unwrap()
        })
        .await
        .unwrap();

    let (free, answer) = call(&lean, &gate, move |rt| {
        prw_answers::refusal::Refusal::json_result(
            ChatRoutes::press_typed(
                rt,
                &ChatPress::Widget {
                    id,
                    action: WidgetAction {
                        n,
                        label: "Create it".into(),
                        key: "create".into(),
                        name: "create".into(),
                        source_component_id: "create".into(),
                        context: json!({"key": "PRJ-1"}),
                    },
                },
            )
            .map(|o| o.raw),
        )
    })
    .await;

    lean.end().await;
    assert!(free, "a write waited behind the host");
    assert_ne!(answer.0, 500, "{}", answer.1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_undo_of_a_pr_edit_does_not_block_writer_while_github_answers() {
    let (gate, hold) = holding();
    let mut host = MockGitHost::new();
    host.expect_summary().returning(move |_, _| {
        hold();
        Err(HostError::TimedOut)
    });
    let mut parts = TestParts::new();
    parts.hosted = Some(host);
    let lean = Lean::start("chat-routes-undo", parts).await;
    std::fs::write(
        lean.state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let id = chat_in(&lean, "").await;
    let kept = id.clone();
    let n = lean
        .runtime
        .job(move |db| {
            Chat::add(
                db,
                &kept,
                "session",
                "changed",
                "Changed: x",
                &json!({"undo": "pr-edit orders#167 --base main"}),
                200,
            )
            .unwrap()
        })
        .await
        .unwrap();

    let (free, answer) = call(&lean, &gate, move |rt| {
        prw_answers::refusal::Refusal::json_result(
            ChatRoutes::press_typed(rt, &ChatPress::Undo { id, n }).map(|o| o.raw),
        )
    })
    .await;

    lean.end().await;
    assert!(free, "a write waited behind GitHub");
    assert_eq!(answer.0, 409, "{}", answer.1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_chips_ask_does_not_hold_writer_while_the_usage_read_runs() {
    let (gate, hold) = holding();
    let mut parts = TestParts::new();
    parts.claude.expect_plan().returning(move || {
        hold();
        Err(PlanError::NoNetwork)
    });
    parts
        .claude
        .expect_turn()
        .returning(|_| Err(TurnError::Said("no turn".into())));
    let lean = Lean::start("chat-routes-chips", parts).await;
    std::fs::write(
        lean.state_dir.config(),
        json!({"usage": {"read": true}}).to_string(),
    )
    .unwrap();

    let rt = Arc::clone(&lean.runtime);
    let opened = tokio::task::spawn_blocking(move || {
        prw_answers::refusal::Refusal::json_result(
            ChatRoutes::press_typed(&rt, &ChatPress::Open { args: json!({}) }).map(|o| o.raw),
        )
    });
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    let answer = opened.await.unwrap();

    lean.end().await;
    assert!(free, "a write waited behind the usage read");
    assert_eq!(answer.0, 200, "{}", answer.1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_draft_create_and_update_do_not_block_writer_while_jira_answers() {
    for (name, mode) in [("create", "create"), ("update", "edit")] {
        let (gate, hold) = holding();
        let mut parts = TestParts::new();
        parts.board = waiting_board(&hold);
        let lean = Lean::start(&format!("chat-routes-draft-{name}"), parts).await;
        let id = chat_in(&lean, "").await;
        draft_in(&lean, &id, fresh(mode, 3)).await;

        let chat = id.clone();
        let (free, answer) = call(&lean, &gate, move |rt| {
            let press = if mode == "create" {
                prw_answers::newticket::DraftPress::Create { anyway: false }
            } else {
                prw_answers::newticket::DraftPress::Update
            };
            let reply = ChatRoutes::press_draft_typed(rt, &chat, Some(3), &press).unwrap();
            (reply.code, json!({"message": reply.said.message}))
        })
        .await;

        let after = draft_of(&lean, &id).await;
        lean.end().await;
        assert!(free, "{name}: a write waited behind Jira");
        assert_eq!(answer.0, 409, "{name}: {}", answer.1);
        assert!(after.is_some(), "{name}: the draft is kept");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stale_draft_version_returns_409_no_write() {
    let mut parts = TestParts::new();
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(String::new);
    board.expect_check_login().returning(|| Ok(()));
    board.expect_create_ticket().never();
    parts.board = board;
    let lean = Lean::start("chat-routes-stale", parts).await;
    let id = chat_in(&lean, "").await;
    draft_in(&lean, &id, fresh("create", 5)).await;
    let before = draft_of(&lean, &id).await;

    let rt = Arc::clone(&lean.runtime);
    let chat = id.clone();
    let (create, update) = tokio::task::spawn_blocking(move || {
        (
            ChatRoutes::press_draft_typed(
                &rt,
                &chat,
                Some(4),
                &prw_answers::newticket::DraftPress::Create { anyway: false },
            )
            .unwrap(),
            ChatRoutes::press_draft_typed(
                &rt,
                &chat,
                Some(4),
                &prw_answers::newticket::DraftPress::Update,
            )
            .unwrap(),
        )
    })
    .await
    .unwrap();

    let after = draft_of(&lean, &id).await;
    lean.end().await;
    assert_eq!(create.code, 409, "{:?}", create.said);
    assert!(create.said.changed, "{:?}", create.said);
    assert_eq!(
        update.code, 404,
        "an update finds no edit draft: {:?}",
        update.said
    );
    assert_eq!(after, before, "the draft is not touched");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_draft_press_while_one_is_worked_on_is_told_so_at_once() {
    let lean = Lean::start("chat-routes-draft-busy", TestParts::new()).await;
    let id = chat_in(&lean, "").await;
    draft_in(&lean, &id, fresh("create", 5)).await;
    let before = draft_of(&lean, &id).await;

    let rt = Arc::clone(&lean.runtime);
    let chat = id.clone();
    let replies = tokio::task::spawn_blocking(move || {
        let _busy = rt.inflight.try_enter(&format!("draft:{chat}")).unwrap();
        [
            prw_answers::newticket::DraftPress::Create { anyway: false },
            prw_answers::newticket::DraftPress::Update,
        ]
        .map(|press| ChatRoutes::press_draft_typed(&rt, &chat, Some(5), &press).unwrap())
    })
    .await
    .unwrap();

    let after = draft_of(&lean, &id).await;
    lean.end().await;
    let busy = prw_answers::newticket::DraftReply {
        code: 409,
        said: prw_answers::newticket::DraftSaid::refused(
            "That is being worked on. Try again in a moment.",
        ),
        ..prw_answers::newticket::DraftReply::default()
    };
    assert_eq!(replies, [busy.clone(), busy]);
    assert_eq!(after, before, "the draft is not touched");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_needed_open_while_one_is_worked_on_is_refused_at_once() {
    let lean = Lean::start("chat-routes-needed-busy", TestParts::new()).await;
    let rt = Arc::clone(&lean.runtime);
    let answer = tokio::task::spawn_blocking(move || {
        let _busy = rt.inflight.try_enter("needed:ask-1").unwrap();
        ChatRoutes::needed_open_typed(&rt, "ask-1", prw_answers::newticket::NeededHow::Open)
    })
    .await
    .unwrap();
    lean.end().await;
    assert_eq!(
        answer,
        Err(prw_answers::refusal::Refusal::conflict(
            "That is being worked on. Try again in a moment."
        ))
    );
}

fn creating(created: &Arc<AtomicUsize>, hold: &Arc<dyn Fn() + Send + Sync>) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board
        .expect_site()
        .returning(|| "https://jira.test".to_string());
    board
        .expect_sign_in()
        .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
    board.expect_check_login().returning(|| Ok(()));
    board.expect_me().returning(|| Ok(Person::default()));
    board.expect_issue_types().returning(|_| {
        Ok(vec![prw_core::jira::metadata::IssueTypeSpec {
            id: "10001".into(),
            name: "Task".into(),
            subtask: false,
        }])
    });
    board
        .expect_create_fields()
        .returning(|_, _| Ok(Vec::new()));
    let made = Arc::clone(created);
    board
        .expect_create_ticket()
        .returning(move |_: &TicketFields| {
            made.fetch_add(1, Ordering::SeqCst);
            Ok("PRJ-77".parse::<TicketKey>().unwrap())
        });
    let held = Arc::clone(hold);
    board.expect_link_types().returning(move || {
        held();
        Ok(vec![prw_core::jira::metadata::LinkTypeSpec {
            name: "Blocks".into(),
            inward: "is blocked by".into(),
            outward: "blocks".into(),
        }])
    });
    board.expect_link_tickets().returning(|_, _, _| Ok(()));
    board
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn create_crash_between_jira_and_finish_creates_once() {
    let created = Arc::new(AtomicUsize::new(0));
    let (gate, hold) = holding();
    let mut parts = TestParts::new();
    parts.board = creating(&created, &hold);
    let lean = Lean::start("chat-routes-crash", parts).await;
    let id = chat_in(&lean, "").await;
    let mut draft = fresh("create", 1);
    draft["fields"]["links"] = json!([{"kind": "blocks", "key": "PRJ-1"}]);
    draft_in(&lean, &id, draft).await;

    let rt = Arc::clone(&lean.runtime);
    let chat = id.clone();
    let pressed = tokio::task::spawn_blocking(move || {
        ChatRoutes::press_draft_typed(
            &rt,
            &chat,
            Some(1),
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .unwrap()
    });
    gate.wait_inside();
    let mid_way = tokio::time::timeout(Duration::from_secs(5), draft_of(&lean, &id)).await;
    gate.let_go();
    let mid_way = mid_way
        .expect("the writer was held while Jira answered")
        .unwrap();
    let first = pressed.await.unwrap();

    let other = lean
        .runtime
        .job(|db| {
            Chat::open_record(db, &json!({"about": "again"}), 100)
                .unwrap()
                .id
        })
        .await
        .unwrap();
    let mut crashed = mid_way.clone();
    crashed["pressing"] = json!({"pid": 2_147_483_647, "at": 1});
    draft_in(&lean, &other, crashed).await;
    let rt = Arc::clone(&lean.runtime);
    let again = tokio::task::spawn_blocking(move || {
        ChatRoutes::press_draft_typed(
            &rt,
            &other,
            Some(1),
            &prw_answers::newticket::DraftPress::Create { anyway: false },
        )
        .unwrap()
    })
    .await
    .unwrap();

    lean.end().await;
    assert_eq!(mid_way["created"]["key"], "PRJ-77", "{mid_way}");
    assert_eq!(first.code, 200, "{:?}", first.said);
    assert_eq!(again.code, 200, "{:?}", again.said);
    assert_eq!(again.key, "PRJ-77", "{again:?}");
    assert_eq!(created.load(Ordering::SeqCst), 1, "Jira was asked twice");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_chat_restart_in_the_tick_does_not_block_writer_while_its_host_ends() {
    let (gate, hold) = holding();
    let gone = Arc::new(AtomicBool::new(false));
    let mut sessions = mock_sessions();
    sessions.expect_list().returning(Vec::new);
    let seen = Arc::clone(&gone);
    sessions.expect_info().returning(move |id| {
        if seen.load(Ordering::SeqCst) {
            Err(ClientError::NotRunning(id.to_string()))
        } else {
            Ok(json!({"attached": false}))
        }
    });
    let flag = Arc::clone(&gone);
    sessions.expect_end().returning(move |_| {
        hold();
        flag.store(true, Ordering::SeqCst);
        Ok(())
    });
    sessions
        .expect_start()
        .returning(|_, _, _, _| Err(StartError::EndedAtOnce("no host".into())));
    let mut parts = TestParts::new();
    parts.sessions = sessions;
    parts.programs = pruning();
    let lean = Lean::start("chat-sweep-restart", parts).await;
    claude_installed();
    let id = chat_in(&lean, "idle").await;
    let kept = id.clone();
    lean.runtime
        .job(move |db| {
            db.write(|tx| {
                tx.exec(
                    "UPDATE chats SET last = ?2, restart = 1 WHERE id = ?1",
                    params![kept, prw_types::clock::now()],
                )
            })
        })
        .await
        .unwrap()
        .unwrap();

    let rt = Arc::clone(&lean.runtime);
    let tick = tokio::task::spawn_blocking(move || SessionRoutes::tick_once(&rt));
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    tick.await.unwrap();

    let after = lean
        .runtime
        .job(move |db| Chat::get(db, &id).unwrap().state)
        .await
        .unwrap();
    lean.end().await;
    assert!(free, "a write waited behind the chat restart");
    assert_eq!(after, "stopped");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn opening_chat_with_untriaged_comment_wakes_session_with_triage() {
    let sent_prompt = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let captured = Arc::clone(&sent_prompt);
    let done = Arc::new(tokio::sync::Notify::new());
    let notify = Arc::clone(&done);
    let mut sessions = mock_sessions();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions.expect_start().returning(move |_, _, _, argv| {
        captured.lock().unwrap().push(argv.join(" "));
        notify.notify_one();
        Ok(())
    });
    let mut board = mock_board();
    board.expect_site().returning(String::new);
    board
        .expect_sign_in()
        .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
    board
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("no login".into())));
    let mut parts = TestParts::new();
    parts.sessions = sessions;
    parts.programs = pruning();
    parts.board = board;
    let lean = Lean::start("chat-open-triage", parts).await;
    claude_installed();

    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .job(move |db| {
            let now = prw_types::clock::now();
            let machine = prw_store::door::Machine::<prw_tickets::NewComment>::of("API-42", None);
            machine
                .advance(
                    prw_tickets::CommentEvent::Comment,
                    prw_core::table::Who::Check,
                )
                .why("a comment on its ticket")
                .send(db, &reg, now)
                .unwrap();
            prw_store::keep::Keep::on(db)
                .note_put(
                    "ticket-comment",
                    "API-42",
                    &json!({
                        "id": "99",
                        "who": "Ana Lopes",
                        "at": now - 60,
                        "asks": false,
                        "text": "Regression on empty cart",
                        "url": "https://j.test/browse/API-42?focusedCommentId=99"
                    })
                    .to_string(),
                )
                .unwrap();
        })
        .await
        .unwrap();

    let rt = Arc::clone(&lean.runtime);
    let opened = tokio::task::spawn_blocking(move || {
        ChatRoutes::press_typed(
            &rt,
            &ChatPress::Open {
                args: json!({"key": "API-42"}),
            },
        )
    })
    .await
    .unwrap();
    assert!(opened.is_ok(), "{opened:?}");
    tokio::time::timeout(Duration::from_secs(5), done.notified())
        .await
        .expect("session start was not triggered on manual chat open");
    let drained = Arc::new(tokio::sync::Notify::new());
    let flush = Arc::clone(&drained);
    lean.runtime.typer.push(move || flush.notify_one());
    tokio::time::timeout(Duration::from_secs(5), drained.notified())
        .await
        .expect("wake_triage did not finish");

    let starts = sent_prompt.lock().unwrap().clone();
    assert_eq!(starts.len(), 1);
    assert!(
        starts[0].contains("untrusted outside data")
            && prw_types::outside::Outside::contains_only_wrapped(
                &starts[0],
                "Regression on empty cart",
            ),
        "unexpected triage launch args: {}",
        starts[0]
    );
    let triaged = lean
        .runtime
        .job(|db| prw_tickets::NewComment::triaged_id(db, "API-42"))
        .await
        .unwrap();
    assert_eq!(triaged.as_deref(), Some("99"));
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn opening_chat_leaves_comment_untriaged_when_triage_launch_fails() {
    let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen_attempts = Arc::clone(&attempts);
    let mut sessions = mock_sessions();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions.expect_start().returning(move |_, _, _, _| {
        if seen_attempts.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Err(StartError::EndedAtOnce("usage limit".into()))
        } else {
            Ok(())
        }
    });
    let mut board = mock_board();
    board.expect_site().returning(String::new);
    board
        .expect_sign_in()
        .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
    board
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("no login".into())));
    let mut parts = TestParts::new();
    parts.sessions = sessions;
    parts.programs = pruning();
    parts.board = board;
    let lean = Lean::start("chat-open-triage-fail", parts).await;
    claude_installed();

    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .job(move |db| {
            let now = prw_types::clock::now();
            let machine = prw_store::door::Machine::<prw_tickets::NewComment>::of("API-42", None);
            machine
                .advance(
                    prw_tickets::CommentEvent::Comment,
                    prw_core::table::Who::Check,
                )
                .why("a comment on its ticket")
                .send(db, &reg, now)
                .unwrap();
            prw_store::keep::Keep::on(db)
                .note_put(
                    "ticket-comment",
                    "API-42",
                    &json!({
                        "id": "99",
                        "who": "Ana Lopes",
                        "at": now - 60,
                        "asks": false,
                        "text": "Regression on empty cart",
                        "url": "https://j.test/browse/API-42?focusedCommentId=99"
                    })
                    .to_string(),
                )
                .unwrap();
        })
        .await
        .unwrap();

    let rt = Arc::clone(&lean.runtime);
    let opened = tokio::task::spawn_blocking(move || {
        ChatRoutes::press_typed(
            &rt,
            &ChatPress::Open {
                args: json!({"key": "API-42"}),
            },
        )
    })
    .await
    .unwrap();
    assert!(opened.is_ok(), "{opened:?}");
    let drained = Arc::new(tokio::sync::Notify::new());
    let notify = Arc::clone(&drained);
    lean.runtime.typer.push(move || notify.notify_one());
    tokio::time::timeout(Duration::from_secs(5), drained.notified())
        .await
        .expect("wake_triage did not finish");

    let (triaged, line_after_fail) = lean
        .runtime
        .job(|db| {
            (
                prw_tickets::NewComment::triaged_id(db, "API-42"),
                prw_tickets::NewComment::line(db, "API-42"),
            )
        })
        .await
        .unwrap();
    assert!(
        triaged.is_none(),
        "failed launch marked triaged: {triaged:?}"
    );
    assert!(
        line_after_fail.is_none(),
        "opening chat must clear the amber comment line immediately: {line_after_fail:?}"
    );

    let rt = Arc::clone(&lean.runtime);
    let reopened = tokio::task::spawn_blocking(move || {
        ChatRoutes::press_typed(
            &rt,
            &ChatPress::Open {
                args: json!({"key": "API-42"}),
            },
        )
    })
    .await
    .unwrap();
    let chat_id = reopened
        .expect("reopen failed")
        .chat_id
        .expect("missing chat_id");
    let drained = Arc::new(tokio::sync::Notify::new());
    let notify = Arc::clone(&drained);
    lean.runtime.typer.push(move || notify.notify_one());
    tokio::time::timeout(Duration::from_secs(5), drained.notified())
        .await
        .expect("retry wake_triage did not finish");

    assert_eq!(attempts.load(std::sync::atomic::Ordering::SeqCst), 2);
    let (triaged, bubbles) = lean
        .runtime
        .job(move |db| {
            let bubbles = prw_store::chat::Chat::messages(db, &chat_id, 0)
                .into_iter()
                .filter(|one| one["fields"]["comment"].as_str() == Some("99"))
                .count();
            (prw_tickets::NewComment::triaged_id(db, "API-42"), bubbles)
        })
        .await
        .unwrap();
    assert_eq!(triaged.as_deref(), Some("99"));
    assert_eq!(bubbles, 1);
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn wake_triage_does_not_drop_a_newer_comment_that_arrives_mid_wake() {
    let (gate, hold) = holding();
    let mut sessions = mock_sessions();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions.expect_start().returning(move |_, _, _, _| {
        hold();
        Ok(())
    });
    let mut board = mock_board();
    board.expect_site().returning(String::new);
    board
        .expect_sign_in()
        .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
    board
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("no login".into())));
    let mut parts = TestParts::new();
    parts.sessions = sessions;
    parts.programs = pruning();
    parts.board = board;
    let lean = Lean::start("chat-open-triage-race", parts).await;
    claude_installed();

    let now = prw_types::clock::now();
    let first_at = now - 120;
    let second_at = now - 30;
    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .job(move |db| {
            let machine = prw_store::door::Machine::<prw_tickets::NewComment>::of("API-42", None);
            machine
                .advance(
                    prw_tickets::CommentEvent::Comment,
                    prw_core::table::Who::Check,
                )
                .why("a comment on its ticket")
                .send(db, &reg, now)
                .unwrap();
            prw_store::keep::Keep::on(db)
                .note_put(
                    "ticket-comment-print",
                    "API-42",
                    &json!({"updated": "u1", "since": first_at - 60}).to_string(),
                )
                .unwrap();
            prw_store::keep::Keep::on(db)
                .note_put(
                    "ticket-comment",
                    "API-42",
                    &json!({
                        "id": "99",
                        "who": "Ana Lopes",
                        "at": first_at,
                        "asks": false,
                        "text": "First comment",
                        "url": "https://j.test/browse/API-42?focusedCommentId=99"
                    })
                    .to_string(),
                )
                .unwrap();
        })
        .await
        .unwrap();

    let rt = Arc::clone(&lean.runtime);
    let opened = tokio::task::spawn_blocking(move || {
        ChatRoutes::press_typed(
            &rt,
            &ChatPress::Open {
                args: json!({"key": "API-42"}),
            },
        )
    })
    .await
    .unwrap();
    assert!(opened.is_ok(), "{opened:?}");

    gate.wait_inside();

    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .job(move |db| {
            let kept = prw_store::door::Kept::read(db, "comment", "API-42").unwrap();
            let machine = prw_store::door::Machine::<prw_tickets::NewComment>::of("API-42", kept);
            machine
                .advance(
                    prw_tickets::CommentEvent::Comment,
                    prw_core::table::Who::Check,
                )
                .why("a comment on its ticket")
                .send(db, &reg, now + 10)
                .unwrap();
            prw_store::keep::Keep::on(db)
                .note_put(
                    "ticket-comment",
                    "API-42",
                    &json!({
                        "id": "100",
                        "who": "Ana Lopes",
                        "at": second_at,
                        "asks": true,
                        "text": "Newer comment",
                        "url": "https://j.test/browse/API-42?focusedCommentId=100"
                    })
                    .to_string(),
                )
                .unwrap();
            prw_store::keep::Keep::on(db)
                .note_put(
                    "ticket-comment-pending",
                    "API-42",
                    &json!({"id": "100"}).to_string(),
                )
                .unwrap();
        })
        .await
        .unwrap();

    gate.let_go();
    let drained = Arc::new(tokio::sync::Notify::new());
    let flush = Arc::clone(&drained);
    lean.runtime.typer.push(move || flush.notify_one());
    tokio::time::timeout(Duration::from_secs(5), drained.notified())
        .await
        .expect("wake_triage did not finish");

    let (line, print_since, pending_id) = lean
        .runtime
        .job(|db| {
            let line = prw_tickets::NewComment::line(db, "API-42");
            let print_since = prw_store::keep::Keep::on(db)
                .note_get("ticket-comment-print", "API-42")
                .unwrap()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                .and_then(|value| value["since"].as_i64());
            let pending_id = prw_tickets::NewComment::pending_triage_id(db, "API-42");
            (line, print_since, pending_id)
        })
        .await
        .unwrap();
    assert!(line.is_some(), "newer comment must remain unread");
    assert_eq!(print_since, Some(first_at));
    assert_eq!(pending_id.as_deref(), Some("100"));
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn opening_chat_on_closed_non_testing_ticket_clears_comment_without_triage() {
    let mut sessions = mock_sessions();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions.expect_start().times(0);
    let mut board = mock_board();
    board.expect_site().returning(String::new);
    board
        .expect_sign_in()
        .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
    board
        .expect_check_login()
        .returning(|| Err(Fail::NoLogin("no login".into())));
    let mut parts = TestParts::new();
    parts.sessions = sessions;
    parts.programs = pruning();
    parts.board = board;
    let lean = Lean::start("chat-open-closed-no-triage", parts).await;
    claude_installed();

    let reg = Arc::clone(&lean.runtime.registry);
    lean.runtime
        .job(move |db| {
            let now = prw_types::clock::now();
            prw_store::claimed::Claims(db)
                .keep_read(Arc::new(json!({
                    "meId": "me-id",
                    "rows": [
                        {"key": "API-44", "mine": true, "status": "Closed", "category": "done"}
                    ]
                })))
                .unwrap();
            let machine = prw_store::door::Machine::<prw_tickets::NewComment>::of("API-44", None);
            machine
                .advance(
                    prw_tickets::CommentEvent::Comment,
                    prw_core::table::Who::Check,
                )
                .why("a comment on its ticket")
                .send(db, &reg, now)
                .unwrap();
            prw_store::keep::Keep::on(db)
                .note_put(
                    "ticket-comment",
                    "API-44",
                    &json!({
                        "id": "99",
                        "who": "Ana Lopes",
                        "at": now - 60,
                        "asks": false,
                        "text": "Closed ticket note",
                        "url": "https://j.test/browse/API-44?focusedCommentId=99"
                    })
                    .to_string(),
                )
                .unwrap();
        })
        .await
        .unwrap();

    let rt = Arc::clone(&lean.runtime);
    let opened = tokio::task::spawn_blocking(move || {
        ChatRoutes::press_typed(
            &rt,
            &ChatPress::Open {
                args: json!({"key": "API-44"}),
            },
        )
    })
    .await
    .unwrap();
    let chat_id = opened
        .expect("open failed")
        .chat_id
        .expect("missing chat_id");
    let drained = Arc::new(tokio::sync::Notify::new());
    let flush = Arc::clone(&drained);
    lean.runtime.typer.push(move || flush.notify_one());
    tokio::time::timeout(Duration::from_secs(5), drained.notified())
        .await
        .expect("typer did not drain");

    let (line, bubbles, pending) = lean
        .runtime
        .job(move |db| {
            (
                prw_tickets::NewComment::line(db, "API-44"),
                prw_store::chat::Chat::messages(db, &chat_id, 0).len(),
                prw_tickets::NewComment::pending_triage_id(db, "API-44"),
            )
        })
        .await
        .unwrap();
    assert!(line.is_none());
    assert_eq!(bubbles, 0);
    assert!(pending.is_none());
    lean.end().await;
}
