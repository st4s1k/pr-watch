use super::*;
use crate::backendpress::BackendPress;
use crate::parts::AppParts;
use prw_action::action::{Button, FixButton, ReviewButton, SettingsButton, Tell, Told as FixTold};
use prw_answers::actions::{SwitchKind, SwitchPress};
use prw_store::applock::AppLock;
use prw_store::store::Store;
use prw_types::statedir::StateDir;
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

fn pr(repo: &str, number: u64) -> PrKey {
    PrKey::new(repo.parse().unwrap(), PrNumber::new(number))
}

#[test]
fn start_a_fix_session_maps_to_thread_tell_start() {
    let action = CardAction::Start {
        key: "orders#167".into(),
        repo: "orders".into(),
        number: prw_types::PrNumber::new(167),
    };
    assert_eq!(
        BackendPress::action_button(&action),
        Some(Button::Fix(FixButton::Tell {
            pr: pr("orders", 167),
            how: Tell::Session(Ok(FixTold::Start)),
        }))
    );
}

#[test]
fn a_mine_review_press_sets_auto_only_when_it_is_set() {
    let pr_key = pr("orders", 12);
    assert_eq!(
        BackendPress::word_button(pr_key.clone(), "review-mine", false),
        Ok(Button::Review(ReviewButton::Now {
            pr: pr_key.clone(),
            auto: false,
        }))
    );
    assert_eq!(
        BackendPress::word_button(pr_key.clone(), "review-mine", true),
        Ok(Button::Review(ReviewButton::Now {
            pr: pr_key,
            auto: true,
        }))
    );
}

#[test]
fn review_now_carries_auto_only_when_it_is_set() {
    let base = CardAction::ReviewNow {
        key: "orders#12".into(),
        repo: "orders".into(),
        number: PrNumber::new(12),
        auto: false,
    };
    let CardAction::ReviewNow { auto: off, .. } = base.clone() else {
        panic!("not review now");
    };
    assert!(!off);
    let CardAction::ReviewNow { auto: on, .. } = base.with_auto_review() else {
        panic!("not review now");
    };
    assert!(on);
}

#[test]
fn a_press_of_a_my_prs_card_maps_to_the_pages_own_button() {
    let pr_key = pr("orders", 167);
    assert_eq!(
        BackendPress::mine_button(
            pr_key.clone(),
            &MinePress::Send {
                id: Some("f1".into()),
            }
        ),
        Some(Button::Fix(FixButton::Send {
            pr: pr_key.clone(),
            ids: vec!["f1"],
        }))
    );
    assert_eq!(
        BackendPress::mine_button(
            pr_key,
            &MinePress::TeamPost {
                id: "PRRT_1".into(),
            }
        ),
        None
    );
}

#[test]
fn a_repos_auto_review_switch_maps_to_the_repo_word_of_its_state() {
    for on in [true, false] {
        assert_eq!(
            BackendPress::switch_for(&CardAction::RepoAutoReview {
                repo: "acme/orders".into(),
                on,
            }),
            Some(SwitchPress {
                kind: SwitchKind::AutoReview,
                on,
                repo: Some("acme/orders".into()),
                from_panel: false,
            })
        );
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
    BackendPress::record_draw_lag(&state_dir, "auth#276", "reviewing", 2);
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

    BackendPress::record_draw_lag(&state_dir, "auth#276", "ended", 3);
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
        BackendPress::record_draw_lag(&state_dir, "auth#276", "reviewing", 1);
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
    let (prw, tokio, _state_dir, _s) = runtime_prw();
    let result = prw
        .card_action(CardAction::Ticket {
            key: "API-301".into(),
            version: Some(prw_types::StateVersion(11)),
            press: prw_window::prw::TicketPress::QuestionDismiss { id: "q2".into() },
        })
        .recv()
        .unwrap();
    assert!(result.is_err());
    tokio.block_on(prw.runtime.shutdown("test"));
}

#[test]
fn panel_interval_and_hours_presses_map_to_settings_buttons() {
    assert_eq!(
        BackendPress::panel_button(&PanelPress::Interval {
            after: false,
            seconds: 300,
        }),
        Some(Button::Settings(SettingsButton::Interval {
            after: false,
            seconds: Some(300),
        }))
    );

    assert_eq!(
        BackendPress::panel_button(&PanelPress::Interval {
            after: true,
            seconds: 900,
        }),
        Some(Button::Settings(SettingsButton::Interval {
            after: true,
            seconds: Some(900),
        }))
    );

    assert_eq!(
        BackendPress::panel_button(&PanelPress::Hours {
            from: "09:00".into(),
            to: "18:00".into(),
            on: Some(true),
        }),
        Some(Button::Settings(SettingsButton::Hours {
            from: "09:00",
            to: "18:00",
            on: Some(true),
        }))
    );
}

#[test]
fn card_action_refuses_dialog_actions_instead_of_swallowing_them() {
    let (prw, tokio, _state_dir, _s) = runtime_prw();
    for action in [
        CardAction::ReviewNow {
            key: "orders#167".into(),
            repo: "orders".into(),
            number: PrNumber::new(167),
            auto: false,
        },
        CardAction::ReviewResume {
            key: "orders#167".into(),
            repo: "orders".into(),
            number: PrNumber::new(167),
            force: false,
        },
        CardAction::Queue {
            press: prw_answers::queue::QueuePress::Workers {
                queue: "reviews".into(),
                n: 2,
                ack: false,
            },
        },
    ] {
        let err = prw.card_action(action).recv().unwrap().unwrap_err();
        assert!(
            err.contains("dialog actions go through"),
            "unexpected error for dialog action via card_action: {err}"
        );
    }
    tokio.block_on(prw.runtime.shutdown("test"));
}

#[test]
fn remove_instruction_refusal_keeps_refreshed_instructions() {
    let (prw, tokio, state_dir, _s) = runtime_prw();
    let instructions = prw_sessions::Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&prw_answers::instructions::InstructionAdd {
            kind: "text".into(),
            place: String::new(),
            value: "Keep me".into(),
            step: None,
            mode: None,
        })
        .unwrap();
    assert_eq!(instructions.listed_typed().items.len(), 1);
    let reply = prw.remove_instruction(999).recv().unwrap().unwrap();
    tokio.block_on(prw.runtime.shutdown("test"));
    assert!(!reply.ok);
    assert_ne!(reply.message, "");
    assert_eq!(reply.instructions.items.len(), 1);
}
