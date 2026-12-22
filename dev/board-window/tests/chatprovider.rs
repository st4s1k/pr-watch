use prw_dev::chatprovider::*;
use std::fs;

#[test]
fn a_saved_provider_leaves_its_file_and_no_temp_file() {
    let dir = std::env::temp_dir().join(format!("prw-chatprovider-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state = dir.join("state");
    ChatProvider::Agy.save(&state);
    let names: Vec<String> = fs::read_dir(&state)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    let text = fs::read_to_string(state.join("provider.json")).unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(names, ["provider.json"]);
    assert_eq!(text, "\"agy\"\n");
}
