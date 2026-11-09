//! The door has one way in: `Call::send`. `door::move_key` is private to the core crate, so no file outside it moves a
//! key any other way (the maintainer, 2026-11-07: "B then C, A").
use std::fs;
use std::path::Path;

fn rust_files(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_file_outside_the_core_door_names_move_key() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    rust_files(&crates, &mut files);
    let core = crates.join("core").join("src");
    let own = Path::new(file!()).file_name().unwrap().to_owned();
    let found: Vec<_> = files
        .iter()
        .filter(|path| !path.starts_with(&core))
        .filter(|path| path.file_name() != Some(&own))
        .filter(|path| fs::read_to_string(path).is_ok_and(|code| code.contains("move_key(")))
        .collect();
    assert!(found.is_empty(), "these name move_key: {found:?}");
}
