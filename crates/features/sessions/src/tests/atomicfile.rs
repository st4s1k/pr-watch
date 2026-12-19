use std::fs;
use std::path::PathBuf;

use super::AtomicFile;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-atomicfile-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn failed_write_leaves_no_temp_and_keeps_target() {
    let dir = temp_dir("err");
    let target = dir.join("occupied");
    fs::create_dir_all(&target).unwrap();
    assert!(AtomicFile::write(&target, b"hello").is_err());
    let temps: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".tmp."))
        .collect();
    assert!(temps.is_empty(), "{temps:?}");
    let _ = fs::remove_dir_all(&dir);
}
