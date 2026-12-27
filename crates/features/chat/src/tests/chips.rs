use super::*;
use crate::context::Context;
use crate::view::View;
use crate::world::{World, NOW};
use prw_core::cli::provider::Provider;
use prw_core::notifier::MockNotifier;
use prw_core::plan::Plan;
use prw_core::process::Failed;
use prw_core::ticketboard::MockTicketBoard;
use prw_core::turn::Turn;
use prw_core::{PlanError, TurnError};
#[cfg(unix)]
use std::ffi::OsString;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::MutexGuard;
use std::sync::{Arc, Mutex};

#[cfg(unix)]
static ENV_LOCK: Mutex<()> = Mutex::new(());

#[cfg(unix)]
struct FakeAgy {
    _guard: MutexGuard<'static, ()>,
    dir: PathBuf,
    prev_path: Option<OsString>,
    prev_places: Option<OsString>,
}

#[cfg(unix)]
impl FakeAgy {
    fn new(name: &str, remaining_fraction: f64) -> Self {
        let guard = ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = std::env::temp_dir().join(format!("prw-fake-agy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let script = format!(
            "#!/bin/sh\nif [ \"$1\" = \"models\" ]; then\n  echo 'Gemini 4 Neon'\nelif [ \"$1\" = \"usage\" ]; then\n  printf '{{\"command\":{{\"data\":{{\"groups\":[{{\"name\":\"Gemini\",\"buckets\":[{{\"remaining_fraction\":{remaining_fraction},\"reset_time\":\"2099-01-01T00:00:00Z\"}}]}}]}}}}}}\\n'\nfi\n"
        );
        let fake_agy = bin.join("agy");
        std::fs::write(&fake_agy, script).unwrap();
        std::fs::set_permissions(&fake_agy, std::fs::Permissions::from_mode(0o755)).unwrap();
        let prev_path = std::env::var_os("PATH");
        let prev_places = std::env::var_os("PRW_PLACES");
        std::env::set_var("PATH", &bin);
        std::env::set_var("PRW_PLACES", &bin);
        prw_types::clock::fix(&prw_types::clock::stamp(NOW));
        prw_core::cli::providers::Providers::clear_cache();
        Self {
            _guard: guard,
            dir,
            prev_path,
            prev_places,
        }
    }
}

#[cfg(unix)]
impl Drop for FakeAgy {
    fn drop(&mut self) {
        match &self.prev_path {
            Some(v) => std::env::set_var("PATH", v),
            None => std::env::remove_var("PATH"),
        }
        match &self.prev_places {
            Some(v) => std::env::set_var("PRW_PLACES", v),
            None => std::env::remove_var("PRW_PLACES"),
        }
        prw_core::cli::providers::Providers::clear_cache();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn ask_chips(
    state_dir: &StateDir,
    conn: &mut Db,
    chat: &Chat,
    card: &str,
    now: i64,
    provider: &dyn Provider,
    notifier: &dyn Notifier,
) -> bool {
    Chips::claim(conn, chat)
        && Chips::prepare_claimed(state_dir, conn, chat, card, now, provider, notifier)
            .and_then(|prepared| prepared.ask(provider))
            .is_some_and(|lines| Chips::keep(conn, &chat.id, &lines, now))
}

const CATALOG: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

#[derive(Clone, Debug)]
struct RecordedTurn {
    cli: Cli,
    model: String,
    effort: String,
    prompt: String,
    folder: PathBuf,
    no_tools: bool,
}

struct FakeProvider {
    reply: String,
    calls: Arc<Mutex<Vec<RecordedTurn>>>,
}

impl FakeProvider {
    fn returning(reply: &str) -> (Self, Arc<Mutex<Vec<RecordedTurn>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                reply: reply.to_string(),
                calls: Arc::clone(&calls),
            },
            calls,
        )
    }

    fn asked_for(&self, w: &mut World, chat: &Chat, card: &str, now: i64) -> bool {
        ask_chips(
            &w.state_dir,
            &mut w.conn,
            chat,
            card,
            now,
            self,
            &MockNotifier::new(),
        )
    }
}

impl Provider for FakeProvider {
    fn message(&self, _: &Path, _: &str, _: &str) -> Result<String, Failed> {
        Ok(String::new())
    }

    fn turn<'a>(&self, turn: &'a Turn<'a>) -> Result<String, TurnError> {
        self.calls.lock().unwrap().push(RecordedTurn {
            cli: turn.cli,
            model: turn.flags.model.clone(),
            effort: turn.flags.effort.clone(),
            prompt: turn.prompt.to_string(),
            folder: turn.folder.to_path_buf(),
            no_tools: turn.no_tools,
        });
        Ok(self.reply.clone())
    }

    fn plan(&self) -> Result<Plan, PlanError> {
        Err(PlanError::NotLoggedIn)
    }
}

fn chip_line(count: usize, surface_id: &str, event_name: &str) -> String {
    let mut components = Vec::new();
    let mut children = Vec::new();
    for i in 1..=count {
        let btn_id = format!("b{i}");
        let txt_id = format!("t{i}");
        children.push(json!(btn_id));
        components.push(json!({
            "id": txt_id,
            "component": "Text",
            "text": format!("Chip {i}")
        }));
        components.push(json!({
            "id": btn_id,
            "component": "Button",
            "child": txt_id,
            "action": {
                "event": {
                    "name": event_name,
                    "context": {"text": format!("Full question {i}?")}
                }
            }
        }));
    }
    components.insert(
        0,
        json!({
            "id": "root",
            "component": "Row",
            "children": children
        }),
    );
    json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": surface_id,
            "catalogId": CATALOG,
            "components": components
        }
    })
    .to_string()
}

fn board() -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(String::new);
    board
}

#[test]
fn empty_app_chat_keeps_chips_on_smallest_model() {
    let mut w = World::new("chips-smallest");
    let reply = chip_line(4, "chips", "say");
    let (provider, calls) = FakeProvider::returning(&reply);

    let kept = ask_chips(
        &w.state_dir,
        &mut w.conn,
        &w.chat,
        "",
        NOW,
        &provider,
        &MockNotifier::new(),
    );

    assert!(kept);
    let recorded = calls.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].cli, Cli::Claude);
    assert_eq!(recorded[0].model, "haiku");
    assert_eq!(recorded[0].effort, "low");

    let thread = w.thread();
    assert_eq!(thread.len(), 1);
    assert_eq!(thread[0]["kind"], "surface");
    assert_eq!(thread[0]["fields"]["surfaceId"], "chips");

    let (_, read) = View::of(&w.state_dir, &w.conn, &board()).read(&w.chat.id, 0, NOW);
    assert_eq!(read["unread"], json!(false));
    assert_eq!(Context::so_far(&thread).text, "");

    #[cfg(unix)]
    {
        let _agy = FakeAgy::new("chips-agy-smallest", 0.5);
        let mut w_agy = World::new("chips-agy-smallest");
        std::fs::write(w_agy.state_dir.config(), r#"{"sessions":{"cli":"agy"}}"#).unwrap();
        let (agy_provider, agy_calls) = FakeProvider::returning(&reply);
        let kept_agy = ask_chips(
            &w_agy.state_dir,
            &mut w_agy.conn,
            &w_agy.chat,
            "",
            NOW,
            &agy_provider,
            &MockNotifier::new(),
        );
        assert!(kept_agy);
        let agy_recorded = agy_calls.lock().unwrap();
        assert_eq!(agy_recorded.len(), 1);
        assert_eq!(agy_recorded[0].cli, Cli::Agy);
        assert_eq!(agy_recorded[0].model, "gemini-4-hydrogen");
        assert_eq!(agy_recorded[0].effort, "low");
    }
}

#[test]
fn prompt_carries_place_and_card() {
    let mut w = World::new("chips-place-card");
    let reply = chip_line(3, "chips", "say");
    let (provider, calls) = FakeProvider::returning(&reply);

    let ticket = Chat::open_record(&mut w.conn, &json!({"key": "PRJ-7"}), NOW).unwrap();
    assert!(provider.asked_for(&mut w, &ticket, "Ticket PRJ-7 card text", NOW));

    let pr =
        Chat::open_record(&mut w.conn, &json!({"pr": "api#221", "key": "PRJ-7"}), NOW).unwrap();
    assert!(provider.asked_for(&mut w, &pr, "PR api#221 card text", NOW));

    let app = Chat::open_record(&mut w.conn, &json!({}), NOW).unwrap();
    assert!(provider.asked_for(&mut w, &app, "App summary card", NOW));

    let recorded = calls.lock().unwrap();
    assert_eq!(recorded.len(), 3);
    assert!(recorded[0].prompt.contains("the ticket PRJ-7"));
    assert!(recorded[0].prompt.contains("Ticket PRJ-7 card text"));
    assert!(recorded[1]
        .prompt
        .contains("the PR api#221 of the ticket PRJ-7"));
    assert!(recorded[1].prompt.contains("PR api#221 card text"));
    assert!(recorded[2].prompt.contains("the app alone"));
    assert!(recorded[2].prompt.contains("App summary card"));
}

#[test]
fn drops_invalid_count_json_or_schema() {
    let bad_schema = json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": "chips",
            "catalogId": CATALOG,
            "components": [{"id": "root", "component": "Chart"}]
        }
    })
    .to_string();
    let cases = [
        chip_line(2, "chips", "say"),
        chip_line(6, "chips", "say"),
        "not json at all".to_string(),
        bad_schema,
        chip_line(3, "other", "say"),
        chip_line(3, "chips", "other_event"),
    ];

    for (idx, reply) in cases.iter().enumerate() {
        let mut w = World::new(&format!("chips-invalid-{idx}"));
        let (provider, _) = FakeProvider::returning(reply);
        let kept = ask_chips(
            &w.state_dir,
            &mut w.conn,
            &w.chat,
            "",
            NOW,
            &provider,
            &MockNotifier::new(),
        );
        assert!(!kept, "case {idx} should be dropped");
        assert!(w.thread().is_empty(), "case {idx} left a message");
    }
}

#[test]
fn asks_once_skips_talked_and_held() {
    let reply = chip_line(3, "chips", "say");

    let mut w = World::new("chips-once");
    let (provider, calls) = FakeProvider::returning(&reply);
    assert!(ask_chips(
        &w.state_dir,
        &mut w.conn,
        &w.chat,
        "",
        NOW,
        &provider,
        &MockNotifier::new(),
    ));
    assert!(!ask_chips(
        &w.state_dir,
        &mut w.conn,
        &w.chat,
        "",
        NOW,
        &provider,
        &MockNotifier::new(),
    ));
    assert_eq!(calls.lock().unwrap().len(), 1);

    let mut w_talked = World::new("chips-talked");
    Chat::add(
        &mut w_talked.conn,
        &w_talked.chat.id,
        "you",
        "say",
        "Hello",
        &json!({}),
        NOW,
    )
    .unwrap();
    let (provider_t, calls_t) = FakeProvider::returning(&reply);
    assert!(!ask_chips(
        &w_talked.state_dir,
        &mut w_talked.conn,
        &w_talked.chat,
        "",
        NOW,
        &provider_t,
        &MockNotifier::new(),
    ));
    assert_eq!(calls_t.lock().unwrap().len(), 0);

    let mut w_held = World::new("chips-held");
    std::fs::write(
        w_held.state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":false}}"#,
    )
    .unwrap();
    Keep::on(&w_held.conn)
        .note_put("plan-until", "claude", &(NOW + 600).to_string())
        .unwrap();
    let (provider_h, calls_h) = FakeProvider::returning(&reply);
    assert!(!ask_chips(
        &w_held.state_dir,
        &mut w_held.conn,
        &w_held.chat,
        "",
        NOW,
        &provider_h,
        &MockNotifier::new(),
    ));
    assert_eq!(calls_h.lock().unwrap().len(), 0);
}

#[test]
fn accepts_pretty_printed_and_multi_object_replies() {
    let single: Value = serde_json::from_str(&chip_line(3, "chips", "say")).unwrap();
    let pretty = serde_json::to_string_pretty(&single).unwrap();

    let mut w1 = World::new("chips-pretty");
    let (p1, _) = FakeProvider::returning(&pretty);
    assert!(ask_chips(
        &w1.state_dir,
        &mut w1.conn,
        &w1.chat,
        "",
        NOW,
        &p1,
        &MockNotifier::new(),
    ));
    assert_eq!(w1.thread().len(), 1);

    let fenced = format!("```json\n{pretty}\n```");
    let mut w2 = World::new("chips-fenced-pretty");
    let (p2, _) = FakeProvider::returning(&fenced);
    assert!(ask_chips(
        &w2.state_dir,
        &mut w2.conn,
        &w2.chat,
        "",
        NOW,
        &p2,
        &MockNotifier::new(),
    ));
    assert_eq!(w2.thread().len(), 1);

    let create_only = serde_json::to_string_pretty(&json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": "chips",
            "catalogId": CATALOG
        }
    }))
    .unwrap();
    let update = serde_json::to_string_pretty(&json!({
        "version": "1.0",
        "updateComponents": {
            "surfaceId": "chips",
            "components": single["createSurface"]["components"]
        }
    }))
    .unwrap();
    let multi = format!("{create_only}\n{update}");
    let mut w3 = World::new("chips-multi-pretty");
    let (p3, _) = FakeProvider::returning(&multi);
    assert!(ask_chips(
        &w3.state_dir,
        &mut w3.conn,
        &w3.chat,
        "",
        NOW,
        &p3,
        &MockNotifier::new(),
    ));
    assert_eq!(w3.thread().len(), 1);
}

#[cfg(unix)]
#[test]
fn respects_agy_quota_hold_and_falls_back_on_claude_hold() {
    let reply = chip_line(3, "chips", "say");

    let agy_out = FakeAgy::new("chips-agy-out", 0.0);
    let mut w_out = World::new("chips-agy-out");
    std::fs::write(w_out.state_dir.config(), r#"{"sessions":{"cli":"agy"}}"#).unwrap();
    let (provider_out, calls_out) = FakeProvider::returning(&reply);
    assert!(!ask_chips(
        &w_out.state_dir,
        &mut w_out.conn,
        &w_out.chat,
        "",
        NOW,
        &provider_out,
        &MockNotifier::new(),
    ));
    assert_eq!(calls_out.lock().unwrap().len(), 0);
    drop(agy_out);

    let _agy_ok = FakeAgy::new("chips-fallback-agy", 0.5);
    let mut w_fb = World::new("chips-claude-fallback");
    std::fs::write(
        w_fb.state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":true}}"#,
    )
    .unwrap();
    Keep::on(&w_fb.conn)
        .note_put("plan-until", "claude", &(NOW + 600).to_string())
        .unwrap();
    let (provider_fb, calls_fb) = FakeProvider::returning(&reply);
    let asked = ask_chips(
        &w_fb.state_dir,
        &mut w_fb.conn,
        &w_fb.chat,
        "",
        NOW,
        &provider_fb,
        &MockNotifier::new(),
    );
    let net = prw_core::cli::providers::Providers::new(&w_fb.state_dir);
    assert!(
        asked,
        "claude {:?} agy {:?}",
        net.login_for(Cli::Claude),
        net.login_for(Cli::Agy)
    );
    let recorded = calls_fb.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].cli, Cli::Agy);
    assert_eq!(recorded[0].model, "gemini-4-hydrogen");
    assert_eq!(recorded[0].effort, "low");
}

#[test]
fn a_chat_opened_during_a_hold_gets_its_chips_once_the_hold_ends() {
    let reply = chip_line(3, "chips", "say");
    let mut w = World::new("chips-after-hold");
    std::fs::write(
        w.state_dir.config(),
        r#"{"sessions":{"cli":"claude","usage_fallback":false}}"#,
    )
    .unwrap();
    Keep::on(&w.conn)
        .note_put("plan-until", "claude", &(NOW + 600).to_string())
        .unwrap();
    let (provider, calls) = FakeProvider::returning(&reply);
    let chat = w.chat.clone();
    assert!(!provider.asked_for(&mut w, &chat, "", NOW));

    let kept = provider.asked_for(&mut w, &chat, "", NOW + 700);
    let other = Chat::open_record(&mut w.conn, &json!({"pr": "made-up/repo#7"}), NOW).unwrap();
    assert!(
        provider.asked_for(&mut w, &other, "", NOW + 700),
        "the hold has not ended at NOW + 700"
    );

    assert!(
        kept,
        "the empty chat has no chips after the hold ended: {} turns asked",
        calls.lock().unwrap().len()
    );
}

#[test]
fn prepared_chips_runs_with_no_tools_and_never_uses_state_dir() {
    let mut w = World::new("chips-no-tools");
    let reply = chip_line(3, "chips", "say");
    let (provider, calls) = FakeProvider::returning(&reply);
    let chat = w.chat.clone();

    assert!(provider.asked_for(&mut w, &chat, "", NOW));
    let recorded = calls.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert!(
        recorded[0].no_tools,
        "PreparedChips must set no_tools: true"
    );
    assert_ne!(
        recorded[0].folder,
        w.state_dir.to_path_buf(),
        "PreparedChips must never use state_dir as folder"
    );
}
