use prw_store::store::Store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Read;

#[test]
fn keep_logs_when_database_is_read_only() {
    let dir = std::env::temp_dir().join(format!("prw-ticket-read-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    Store::of(&state_dir).open().unwrap();
    let mut conn = Store::open_read(&state_dir.db()).unwrap();

    let ((), lines) = prw_core::log::captured(|| Read::keep(&mut conn, &json!({"rows": []})));
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        lines
            .iter()
            .any(|l| l.contains("save failed (ticket read)")),
        "{lines:?}"
    );
}
