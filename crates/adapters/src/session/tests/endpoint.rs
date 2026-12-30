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

fn pipe(id: &str) -> String {
    let state = StateDir::new(r"C:\Users\someone\AppData\Local\pr-watch");
    Endpoint::new(&state).pipe_name(id)
}

#[test]
fn ids_that_differ_only_in_a_sign_get_pipes_of_their_own() {
    assert_ne!(pipe("web_app-12-review"), pipe("web-app-12-review"));
    assert_ne!(pipe("a.b"), pipe("a-b"));
}

#[test]
fn ids_that_differ_only_in_case_get_pipes_of_their_own_as_windows_reads_them() {
    assert_ne!(
        pipe("Web-app-12-review").to_lowercase(),
        pipe("web-app-12-review").to_lowercase()
    );
}

#[test]
fn state_folders_that_differ_only_in_a_sign_get_pipes_of_their_own() {
    let one = StateDir::new("/home/someone/pr_watch");
    let other = StateDir::new("/home/someone/pr-watch");
    assert_ne!(
        Endpoint::new(&one).pipe_name("web-app-12-review"),
        Endpoint::new(&other).pipe_name("web-app-12-review")
    );
}

#[test]
fn the_same_session_always_gets_the_same_pipe() {
    let first = pipe("web_app-12-review");
    let second = pipe("web_app-12-review");
    assert_eq!(first, second);
    let suffix = first
        .strip_prefix(r"\\.\pipe\pr-watch-web-app-12-review-")
        .expect("pipe name must sanitize id and keep prefix");
    assert_eq!(suffix.len(), 16, "{first}");
    assert!(suffix.bytes().all(|b| b.is_ascii_hexdigit()), "{first}");
}

#[test]
fn a_long_id_gets_a_pipe_name_windows_accepts() {
    let name = pipe(&"x".repeat(400));
    assert!(name.starts_with(r"\\.\pipe\pr-watch-"), "{name}");
    assert!(name.chars().count() <= 256, "{}", name.chars().count());
}
