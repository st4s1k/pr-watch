use super::UnpackDir;

#[test]
fn each_unpack_folder_is_new_and_beside_the_app() {
    let root = prw_types::fresh_dir("prw-unpackdir");
    let app = root.join("PR Watch.app");
    let first = UnpackDir::create(&app).expect("a first folder");
    let second = UnpackDir::create(&app).expect("a second folder");
    assert_ne!(first, second);
    assert_eq!(first.parent(), app.parent());
    assert!(first.is_dir() && second.is_dir());
    assert_ne!(
        first.file_name(),
        prw_core::here::beside(&app, "unpack").file_name()
    );
}

#[cfg(unix)]
#[test]
fn an_unpack_folder_is_for_its_owner_alone() {
    use std::os::unix::fs::PermissionsExt;
    let root = prw_types::fresh_dir("prw-unpackdir-mode");
    let dir = UnpackDir::create(&root.join("PR Watch.app")).expect("a folder");
    let mode = std::fs::metadata(dir)
        .expect("metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
}
