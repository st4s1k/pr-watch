use std::fs;

use prw_core::cli::Cli;
use prw_core::config::Settings;
use prw_store::keep::Keep;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::CardRoutes;

fn world(name: &str) -> (StateDir, store::Connection) {
    let dir = std::env::temp_dir().join(format!("prw-serve-cards-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let conn = store::open(&state_dir.db()).unwrap();
    (state_dir, conn)
}

#[test]
fn first_seen_single_provider_persists_default_cli_so_later_second_sign_in_keeps_it() {
    let (state_dir, conn) = world("persist-first");
    fs::write(state_dir.config(), "{}").unwrap();

    let first = CardRoutes::provider_note_for(&state_dir, &conn, &["agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(first, Value::Null);
    assert_eq!(
        Cli::default_for(&Settings::of(&state_dir), &|_| true),
        Cli::Agy
    );

    let second = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(
        second,
        json!({"other": "Claude Code", "default": "Antigravity"})
    );
    assert_eq!(
        Cli::default_for(&Settings::of(&state_dir), &|_| true),
        Cli::Agy
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn first_seen_default_provider_does_not_rewrite_config_until_second_signs_in() {
    let (state_dir, conn) = world("default-first");
    fs::write(state_dir.config(), "{}").unwrap();

    let first = CardRoutes::provider_note_for(&state_dir, &conn, &["claude"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(first, Value::Null);
    assert_eq!(fs::read_to_string(state_dir.config()).unwrap(), "{}");

    let second = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(
        second,
        json!({"other": "Antigravity", "default": "Claude Code"})
    );
    assert_eq!(
        Settings::of(&state_dir)
            .setting("sessions")
            .get("cli")
            .and_then(Value::as_str),
        Some("claude")
    );
    let _ = fs::remove_dir_all(&state_dir);
}

#[test]
fn both_signed_in_on_first_run_does_not_persist_default_cli() {
    let (state_dir, conn) = world("both-first");
    fs::write(state_dir.config(), "{}").unwrap();

    let first = CardRoutes::provider_note_for(&state_dir, &conn, &["claude", "agy"], &|value| {
        Keep::on(&conn).serve_put("providers_seen", value).unwrap();
    });
    assert_eq!(first, Value::Null);
    assert!(Settings::of(&state_dir)
        .setting("sessions")
        .get("cli")
        .is_none());
    let _ = fs::remove_dir_all(&state_dir);
}
