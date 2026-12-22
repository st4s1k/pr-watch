use prw_dev::slow::*;
use std::fs;

#[test]
fn a_kept_reading_leaves_its_file_and_no_temp_file() {
    let tools = std::env::temp_dir().join(format!("prw-slow-keep-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    let state = tools.join("state");
    fs::create_dir_all(&state).unwrap();
    keep(&tools, ".progress-usage", "{\"Ok\":1}");
    let names: Vec<String> = fs::read_dir(&state)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    let text = fs::read_to_string(state.join(".progress-usage")).unwrap();
    let _ = fs::remove_dir_all(&tools);
    assert_eq!(names, [".progress-usage"]);
    assert_eq!(text, "{\"Ok\":1}");
}
