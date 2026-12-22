use prw_dev::reader::kept::save;
use std::fs;

#[test]
fn a_saved_cache_leaves_its_file_and_no_temp_file() {
    let dir = std::env::temp_dir().join(format!("prw-kept-save-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let saved = save(&dir.join("cache.json"), "{\"a\":1}");
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    let text = fs::read_to_string(dir.join("cache.json")).unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert!(saved);
    assert_eq!(names, ["cache.json"]);
    assert_eq!(text, "{\"a\":1}");
}
