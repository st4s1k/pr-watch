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
