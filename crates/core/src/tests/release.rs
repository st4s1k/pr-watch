use std::fs;
use std::path::Path;

use super::Release;

#[test]
fn folder_from_finds_bundled_skills_in_app_resources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("release-bundle-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let app = root.join("PR Watch (Dev).app");
    let exe = app.join("Contents/MacOS/PR Watch (Dev)");
    let bundled = app.join("Contents/Resources/pr-watch");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, b"").unwrap();
    fs::create_dir_all(bundled.join("skills-prw")).unwrap();

    let found = Release::folder_from(&exe);
    let _ = fs::remove_dir_all(&root);
    assert_eq!(found.unwrap(), bundled);
}

#[test]
fn folder_from_finds_direct_ancestor_skills() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("release-ancestor-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let exe = root.join("target/debug/prw");
    fs::create_dir_all(exe.parent().unwrap()).unwrap();
    fs::write(&exe, b"").unwrap();
    fs::create_dir_all(root.join("skills-prw")).unwrap();

    let found = Release::folder_from(&exe);
    let _ = fs::remove_dir_all(&root);
    assert_eq!(found.unwrap(), root);
}
