use super::*;
use crate::parts::AppParts;
use prw_store::applock::AppLock;
use prw_store::store::Store;
use prw_window::minepress::MinePress;
use testkit::Sandbox;

fn runtime_prw() -> (BackendPrw, Arc<tokio::runtime::Runtime>, StateDir, Sandbox) {
    let s = Sandbox::answering(&json!([]));
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let tokio = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
    );
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let prw = BackendPrw::new(runtime, Wake::default());
    (prw, tokio, state_dir, s)
}

#[test]
fn start_a_fix_session_posts_the_pages_thread_tell_start() {
    let (path, body) = BackendPrw::request(CardAction::Start {
        key: "orders#167".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
    });
    assert_eq!(path, "/api/action");
    assert_eq!(
        body,
        json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "start"})
    );
}

#[test]
fn a_mine_review_press_posts_auto_only_when_it_is_set() {
    let press = |auto| CardAction::Press {
        key: "orders#12".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(12),
        word: "review-mine".into(),
        auto,
    };
    assert_eq!(
        BackendPrw::request(press(false)).1,
        json!({"action": "review-mine", "repo": "orders", "pr": 12})
    );
    assert_eq!(
        BackendPrw::request(press(true)).1,
        json!({"action": "review-mine", "repo": "orders", "pr": 12, "auto": true})
    );
}

#[test]
fn review_now_posts_auto_only_when_it_is_set() {
    let now = |auto| CardAction::ReviewNow {
        key: "orders#12".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(12),
        auto,
    };
    assert_eq!(
        BackendPrw::request(now(false)).1,
        json!({"action": "review-now", "repo": "orders", "pr": 12})
    );
    assert_eq!(
        BackendPrw::request(now(true)).1,
        json!({"action": "review-now", "repo": "orders", "pr": 12, "auto": true})
    );
}

#[test]
fn a_press_of_a_my_prs_card_posts_the_pages_own_request() {
    let press = |press| CardAction::Mine {
        key: "orders#167".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
        press,
    };
    let (path, body) = BackendPrw::request(press(MinePress::Send {
        id: Some("f1".into()),
    }));
    assert_eq!(path, "/api/action");
    assert_eq!(
        body,
        json!({"action": "thread-send", "repo": "orders", "pr": 167, "id": "f1"})
    );
    let (path, body) = BackendPrw::request(press(MinePress::TeamPost {
        id: "PRRT_1".into(),
    }));
    assert_eq!(path, "/api/teamcomments/post");
    assert_eq!(body, json!({"repo": "orders", "pr": 167, "id": "PRRT_1"}));
}

#[test]
fn a_repos_auto_review_switch_posts_the_repo_word_of_its_state() {
    for (on, word) in [
        (true, "repo-auto-review-on"),
        (false, "repo-auto-review-off"),
    ] {
        let (path, body) = BackendPrw::request(CardAction::RepoAutoReview {
            repo: "acme/orders".into(),
            on,
        });
        assert_eq!(path, "/api/action");
        assert_eq!(body, json!({"action": word, "repo": "acme/orders"}));
    }
}

#[test]
fn backend_prw_reads_arcswap_slices_without_http() {
    let (prw, tokio, _state_dir, _s) = runtime_prw();
    let mine = prw.my_prs().recv().unwrap().unwrap();
    let reviews = prw.reviews().recv().unwrap().unwrap();
    let queue = prw.queue().recv().unwrap().unwrap();
    let panel = prw.panel().recv().unwrap().unwrap();
    let look = prw.look().recv().unwrap().unwrap();
    let _ = (&mine, &reviews, &queue, &panel, &look);

    tokio.block_on(prw.runtime.shutdown("test"));
    drop(prw);
    drop(tokio);
}

#[test]
fn draw_lag_writes_the_actions_log_and_warns_errors_only_over_two_seconds() {
    let s = Sandbox::new("");
    let state_dir = StateDir::new(s.state());
    BackendPrw::record_draw_lag(&state_dir, "auth#276", "reviewing", 2);
    let conn = Store::open_read(&state_dir.db()).unwrap();
    let count: i64 = conn
        .rx()
        .query_row(
            "SELECT COUNT(*) FROM errors WHERE source = 'draw lag'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);

    BackendPrw::record_draw_lag(&state_dir, "auth#276", "ended", 3);
    let logged = std::fs::read_to_string(state_dir.log(prw_core::log::ACTIONS)).unwrap();
    assert!(
        logged.contains("draw lag: auth#276 reviewing 2 s"),
        "{logged}"
    );
    assert!(logged.contains("draw lag: auth#276 ended 3 s"), "{logged}");
    let (severity, message): (String, String) = conn
        .rx()
        .query_row(
            "SELECT severity, message FROM errors WHERE source = 'draw lag'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(severity, "warning");
    assert_eq!(message, "The window showed auth#276 ended 3 s late");
}

#[test]
fn draw_lag_writes_one_spans_line() {
    let folder = std::env::temp_dir().join(format!("prw-window-lag-span-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder.clone());
    let ((), lines) = prw_core::spans::Spans::caught(&state_dir, || {
        BackendPrw::record_draw_lag(&state_dir, "auth#276", "reviewing", 1);
    });
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"], "window.lag");
    assert_eq!(lines[0]["ms"], 1000);
    assert_eq!(lines[0]["key"], "auth#276");
    assert_eq!(lines[0]["state"], "reviewing");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn dismissing_a_question_note_posts_question_dismiss_with_key_and_id() {
    let (path, body) = BackendPrw::request(CardAction::Ticket {
        key: "API-301".into(),
        version: "1.1".into(),
        press: TicketPress::QuestionDismiss { id: "q2".into() },
    });
    assert_eq!(path, "/api/tickets/question-dismiss");
    assert_eq!(
        body,
        json!({"key": "API-301", "version": "1.1", "id": "q2"})
    );
}

#[test]
fn panel_interval_and_hours_presses_parse_into_settings_buttons() {
    use prw_action::action::{Button, SettingsButton};

    let (path, body) = BackendPrw::panel_request(PanelPress::Interval {
        after: false,
        seconds: 300,
    });
    assert_eq!(path, "/api/action");
    assert_eq!(
        Button::parse(&body),
        Some(Button::Settings(SettingsButton::Interval {
            after: false,
            seconds: Some(300),
        }))
    );

    let (path, body) = BackendPrw::panel_request(PanelPress::Interval {
        after: true,
        seconds: 900,
    });
    assert_eq!(path, "/api/action");
    assert_eq!(
        Button::parse(&body),
        Some(Button::Settings(SettingsButton::Interval {
            after: true,
            seconds: Some(900),
        }))
    );

    let (path, body) = BackendPrw::panel_request(PanelPress::Hours {
        from: "09:00".into(),
        to: "18:00".into(),
        on: Some(true),
    });
    assert_eq!(path, "/api/action");
    assert_eq!(
        Button::parse(&body),
        Some(Button::Settings(SettingsButton::Hours {
            from: "09:00",
            to: "18:00",
            on: Some(true),
        }))
    );
}
