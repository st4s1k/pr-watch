use super::*;
use std::fs;
use std::path::Path;

#[test]
fn a_look_refused_here_leaves_the_saved_status_as_it_was() {
    let state = StateDir::new(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target")
            .join(format!("look-refused-{}", std::process::id())),
    );
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    let before = json!({"checkedAt": "2026-11-01T12:00:00Z", "newVersion": "v1.0.0"});
    Saved(&state).write(&before);
    std::env::set_var("PRW_RELEASE_DIR", "/prw-no-such-release-folder");
    let said = Look::of(&state).look_now();
    let after = Saved(&state).read();
    let _ = fs::remove_dir_all(&state);
    assert_eq!(said["ok"], false);
    assert!(said["message"]
        .as_str()
        .unwrap()
        .contains("neither the app"));
    assert_eq!(after, before);
}
