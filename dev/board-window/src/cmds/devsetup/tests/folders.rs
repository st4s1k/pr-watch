use super::*;
use serde_json::json;

fn state(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-to-workers-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn to_workers_moves_the_key_and_the_claims() {
    let dir = state("moves");
    fs::write(
        dir.join("sessions.json"),
        r#"{"bugs":{"builders":3,"workflows":true},"tools":{"workers":2,"builders":5}}"#,
    )
    .unwrap();
    fs::write(dir.join("builders-bugs.json"), r#"{"1":["An item."]}"#).unwrap();
    let moved = Folders::to_workers(&dir);
    assert_eq!(moved.len(), 2, "{moved:?}");
    let all = files::object(&dir.join("sessions.json"));
    assert_eq!(all["bugs"], json!({"workers": 3, "workflows": true}));
    assert_eq!(all["tools"], json!({"workers": 2}), "a workers key stays");
    assert!(!dir.join("builders-bugs.json").exists());
    assert_eq!(
        fs::read_to_string(dir.join("workers-bugs.json")).unwrap(),
        r#"{"1":["An item."]}"#
    );
    let before = fs::read_to_string(dir.join("sessions.json")).unwrap();
    assert_eq!(Folders::to_workers(&dir), Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(dir.join("sessions.json")).unwrap(),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_claims_file_that_has_a_new_name_is_left() {
    let dir = state("kept");
    fs::write(dir.join("builders-bugs.json"), "old").unwrap();
    fs::write(dir.join("workers-bugs.json"), "new").unwrap();
    assert_eq!(Folders::to_workers(&dir), Vec::<String>::new());
    assert_eq!(
        fs::read_to_string(dir.join("workers-bugs.json")).unwrap(),
        "new"
    );
    assert!(dir.join("builders-bugs.json").exists());
    let _ = fs::remove_dir_all(&dir);
}
