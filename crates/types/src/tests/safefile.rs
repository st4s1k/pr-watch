use std::fs;
use std::path::PathBuf;

use super::SafeFile;
use crate::fresh_dir;

fn temp_dir(name: &str) -> PathBuf {
    fresh_dir(&format!("prw-safefile-{name}"))
}

fn temps_in(dir: &std::path::Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".tmp."))
        .collect()
}

#[test]
fn write_replaces_target_and_leaves_no_temp() {
    let dir = temp_dir("replaces");
    let file = dir.join("state.json");
    SafeFile::write(&file, b"first").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "first");
    SafeFile::write(&file, b"second").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "second");
    assert!(temps_in(&dir).is_empty(), "{:?}", temps_in(&dir));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn failed_rename_over_directory_leaves_no_temp() {
    let dir = temp_dir("dir-target");
    let target = dir.join("occupied");
    fs::create_dir_all(&target).unwrap();
    let result = SafeFile::write(&target, b"new");
    assert!(result.is_err());
    assert!(target.is_dir());
    assert!(temps_in(&dir).is_empty(), "{:?}", temps_in(&dir));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn failed_write_in_readonly_folder_keeps_old_file_and_leaves_no_temp() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("readonly");
    let file = dir.join("kept.json");
    SafeFile::write(&file, b"old-content").unwrap();
    let ro = fs::Permissions::from_mode(0o555);
    fs::set_permissions(&dir, ro).unwrap();
    let rw = fs::Permissions::from_mode(0o755);
    if fs::write(dir.join("probe"), b"").is_ok() {
        fs::remove_file(dir.join("probe")).unwrap();
        fs::set_permissions(&dir, rw).unwrap();
        let _ = fs::remove_dir_all(&dir);
        eprintln!("not run: this user is not refused by a file mode");
        return;
    }
    let result = SafeFile::write(&file, b"new-content");
    fs::set_permissions(&dir, rw).unwrap();
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "old-content");
    assert!(temps_in(&dir).is_empty(), "{:?}", temps_in(&dir));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn write_private_tightens_existing_looser_file_to_0600() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("private-tighten");
    let file = dir.join("secret.json");
    fs::write(&file, b"old").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();

    SafeFile::write_private(&file, b"new-secret").unwrap();

    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "new-secret");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn write_private_creates_new_file_with_0600() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("private-new");
    let file = dir.join("secret.json");

    SafeFile::write_private(&file, b"secret").unwrap();

    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "secret");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn create_private_dir_sets_0700_and_tightens_existing_dir() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_dir("private-dir");
    let private = root.join("nested").join("tokens");

    SafeFile::create_private_dir(&private).unwrap();
    assert_eq!(
        fs::metadata(&private).unwrap().permissions().mode() & 0o777,
        0o700
    );

    fs::set_permissions(&private, fs::Permissions::from_mode(0o755)).unwrap();
    SafeFile::create_private_dir(&private).unwrap();
    assert_eq!(
        fs::metadata(&private).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn windows_acl_args_restrict_files_and_folders_to_owner() {
    let file = std::path::Path::new("C:\\Users\\ann\\.pr-watch\\tokens\\github.com");
    assert_eq!(
        SafeFile::windows_acl_args(file, "ACME\\ann", false),
        vec![
            std::ffi::OsString::from(file),
            std::ffi::OsString::from("/inheritance:r"),
            std::ffi::OsString::from("/grant:r"),
            std::ffi::OsString::from("ACME\\ann:(F)"),
        ]
    );
    let dir = std::path::Path::new("C:\\Users\\ann\\.pr-watch\\tokens");
    assert_eq!(
        SafeFile::windows_acl_args(dir, "ACME\\ann", true),
        vec![
            std::ffi::OsString::from(dir),
            std::ffi::OsString::from("/inheritance:r"),
            std::ffi::OsString::from("/grant:r"),
            std::ffi::OsString::from("ACME\\ann:(OI)(CI)(F)"),
        ]
    );
}

#[test]
fn create_dir_if_missing_reports_only_initial_creation() {
    let root = temp_dir("create-if-missing");
    let nested = root.join("nested").join("state");

    assert!(SafeFile::create_dir_if_missing(&nested).unwrap());
    assert!(!SafeFile::create_dir_if_missing(&nested).unwrap());
    assert!(!SafeFile::create_dir_if_missing(&nested.join("")).unwrap());

    let file = root.join("occupied");
    fs::write(&file, b"data").unwrap();
    assert!(SafeFile::create_dir_if_missing(&file).is_err());

    let _ = fs::remove_dir_all(&root);
}
