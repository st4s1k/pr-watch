use super::*;

#[test]
fn a_link_to_the_apps_prw_is_found_as_the_app() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(format!("here-link-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let inside = root.join("PR Watch.app/Contents/Resources/pr-watch");
    fs::create_dir_all(inside.join("bin")).unwrap();
    fs::write(inside.join("VERSION"), "v1.0.0\n").unwrap();
    fs::write(inside.join("bin/prw"), "").unwrap();
    fs::create_dir_all(root.join("local")).unwrap();
    let link = root.join("local/prw");
    std::os::unix::fs::symlink(inside.join("bin/prw"), &link).unwrap();
    let here = Here::find_from(&link).unwrap();
    let app = here.app.unwrap();
    let _ = fs::remove_dir_all(&root);
    assert!(app.ends_with("PR Watch.app"), "{app:?}");
}
