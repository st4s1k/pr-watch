use std::fs;

use prw_types::statedir::StateDir;

use super::Endpoint;

#[test]
fn forget_removes_both_marker_and_meta() {
    let dir = std::env::temp_dir().join(format!("prw-endpoint-forget-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = StateDir::new(&dir);
    let endpoint = Endpoint::new(&state);
    let folder = endpoint.folder();
    fs::create_dir_all(&folder).unwrap();

    let id = "session-1";
    let sock = endpoint.marker(id);
    let meta = endpoint.meta(id);
    fs::write(&sock, "").unwrap();
    fs::write(&meta, r#"{"name":"session-1"}"#).unwrap();
    assert!(sock.exists());
    assert!(meta.exists());

    endpoint.forget(id);

    assert!(!sock.exists(), "marker must be removed");
    assert!(!meta.exists(), "meta.json must be removed");
    let _ = fs::remove_dir_all(&dir);
}
