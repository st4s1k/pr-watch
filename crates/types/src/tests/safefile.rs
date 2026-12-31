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

#[cfg(unix)]
#[test]
fn create_private_dir_clears_special_mode_bits_to_0700() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_dir("private-dir-special-bits");
    let private = root.join("tokens");

    SafeFile::create_private_dir(&private).unwrap();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o1700)).unwrap();
    assert_eq!(
        fs::metadata(&private).unwrap().permissions().mode() & 0o7_777,
        0o1700
    );

    SafeFile::create_private_dir(&private).unwrap();
    assert_eq!(
        fs::metadata(&private).unwrap().permissions().mode() & 0o7_777,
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
fn create_missing_dirs_returns_each_created_ancestor_once() {
    let root = temp_dir("create-missing-dirs");
    let parent = root.join("nested");
    let state = parent.join("state");

    assert_eq!(
        SafeFile::create_missing_dirs(&state).unwrap(),
        vec![parent.clone(), state.clone()]
    );
    assert_eq!(
        SafeFile::create_missing_dirs(&state).unwrap(),
        Vec::<PathBuf>::new()
    );
    assert_eq!(
        SafeFile::create_missing_dirs(&state.join("")).unwrap(),
        Vec::<PathBuf>::new()
    );
    assert_eq!(
        SafeFile::create_missing_dirs(&parent).unwrap(),
        Vec::<PathBuf>::new()
    );

    let file = root.join("occupied");
    fs::write(&file, b"data").unwrap();
    assert!(SafeFile::create_missing_dirs(&file).is_err());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn harden_paths_once_hardens_missing_ancestors_and_pre_existing_dirs_once() {
    use std::collections::HashSet;
    use std::sync::Mutex;

    use crate::hostpath::HostPath;

    let root = temp_dir("harden-once");
    let parent = root.join("nested");
    let state = parent.join("state");
    let hardened = Mutex::new(HashSet::new());
    let mut seen = Vec::new();

    let created = SafeFile::create_missing_dirs(&state).unwrap();
    let count = SafeFile::harden_paths_once(&hardened, &created, &state, None, |path| {
        seen.push(path.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert_eq!(count, 2);
    assert_eq!(
        seen,
        vec![
            HostPath::canonical(&parent).unwrap(),
            HostPath::canonical(&state).unwrap(),
        ]
    );

    let repeat_parent = SafeFile::harden_paths_once(&hardened, &[], &parent, None, |path| {
        seen.push(path.to_path_buf());
        Ok(())
    })
    .unwrap();
    let repeat_state = SafeFile::harden_paths_once(&hardened, &[], &state, None, |path| {
        seen.push(path.to_path_buf());
        Ok(())
    })
    .unwrap();
    assert_eq!(repeat_parent, 0);
    assert_eq!(repeat_state, 0);

    let pre_existing = root.join("pre-existing");
    fs::create_dir_all(&pre_existing).unwrap();
    let failed = SafeFile::harden_paths_once(&hardened, &[], &pre_existing, None, |_| {
        Err(std::io::Error::other("transient"))
    });
    assert!(failed.is_err());
    let first_existing = SafeFile::harden_paths_once(&hardened, &[], &pre_existing, None, |path| {
        seen.push(path.to_path_buf());
        Ok(())
    })
    .unwrap();
    let second_existing =
        SafeFile::harden_paths_once(&hardened, &[], &pre_existing, None, |path| {
            seen.push(path.to_path_buf());
            Ok(())
        })
        .unwrap();
    assert_eq!(first_existing, 1);
    assert_eq!(second_existing, 0);

    let skipped = root.join("skip");
    fs::create_dir_all(&skipped).unwrap();
    let skip_real = HostPath::canonical(&skipped).unwrap();
    let skipped_count =
        SafeFile::harden_paths_once(&hardened, &[], &skipped, Some(&skip_real), |path| {
            seen.push(path.to_path_buf());
            Ok(())
        })
        .unwrap();
    assert_eq!(skipped_count, 0);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn remove_temp_error_skips_not_found_and_omits_paths() {
    let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
    assert_eq!(SafeFile::remove_temp_error(&missing), None);

    let denied = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "permission denied");
    assert_eq!(
        SafeFile::remove_temp_error(&denied).as_deref(),
        Some("safefile: removing temp file failed: permission denied")
    );
}

#[cfg(unix)]
#[test]
fn open_private_append_creates_0600_and_tightens_existing_looser_file() {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("private-append");
    let fresh = dir.join("fresh.log");
    {
        let mut file = SafeFile::open_private_append(&fresh).unwrap();
        file.write_all(b"one\n").unwrap();
    }
    assert_eq!(
        fs::metadata(&fresh).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let loose = dir.join("loose.log");
    fs::write(&loose, b"before\n").unwrap();
    fs::set_permissions(&loose, fs::Permissions::from_mode(0o644)).unwrap();
    {
        let mut file = SafeFile::open_private_append(&loose).unwrap();
        file.write_all(b"after\n").unwrap();
    }
    assert_eq!(
        fs::metadata(&loose).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_to_string(&loose).unwrap(), "before\nafter\n");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn write_private_creates_missing_parents_0700_without_tightening_existing_parent() {
    use std::os::unix::fs::PermissionsExt;

    let root = temp_dir("private-parents");
    fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();

    let direct = root.join("existing-parent.json");
    SafeFile::write_private(&direct, b"ok").unwrap();
    assert_eq!(
        fs::metadata(&root).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(
        fs::metadata(&direct).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let nested = root.join("nested").join("sessions").join("a.screen");
    SafeFile::write_private(&nested, b"screen").unwrap();
    assert_eq!(
        fs::metadata(root.join("nested"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(root.join("nested").join("sessions"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&nested).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn open_private_append_refuses_symlinks_without_touching_target() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let dir = temp_dir("private-append-symlink");
    let target = dir.join("target.txt");
    fs::write(&target, b"keep\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o644)).unwrap();
    let link = dir.join("app.log");
    symlink(&target, &link).unwrap();

    assert!(SafeFile::open_private_append(&link).is_err());
    assert_eq!(fs::read_to_string(&target).unwrap(), "keep\n");
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o644
    );

    let missing_target = dir.join("missing.txt");
    let dangling = dir.join("dangling.log");
    symlink(&missing_target, &dangling).unwrap();
    assert!(SafeFile::open_private_append(&dangling).is_err());
    assert!(!missing_target.exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn open_private_append_stages_new_file_acl_and_hardens_existing_once() {
    use std::collections::HashSet;
    use std::io::Write;
    use std::sync::Mutex;

    use crate::hostpath::HostPath;

    let dir = temp_dir("private-append-staged");
    let hardened = Mutex::new(HashSet::new());

    let failed_path = dir.join("failed.log");
    let failed = SafeFile::open_staged_private_append(&failed_path, &hardened, |temp| {
        assert!(!failed_path.exists());
        assert_ne!(temp, failed_path);
        Err(std::io::Error::other("acl failed"))
    });
    assert!(failed.is_err());
    assert!(!failed_path.exists());
    assert!(temps_in(&dir).is_empty(), "{:?}", temps_in(&dir));

    let fresh = dir.join("fresh.log");
    let mut fresh_calls = 0usize;
    {
        let mut file = SafeFile::open_staged_private_append(&fresh, &hardened, |temp| {
            fresh_calls += 1;
            assert!(!fresh.exists());
            assert_ne!(temp, fresh);
            Ok(())
        })
        .unwrap();
        file.write_all(b"first\n").unwrap();
    }
    assert_eq!(fresh_calls, 1);
    assert!(temps_in(&dir).is_empty(), "{:?}", temps_in(&dir));
    {
        let mut file = SafeFile::open_staged_private_append(&fresh, &hardened, |_| {
            fresh_calls += 1;
            Ok(())
        })
        .unwrap();
        file.write_all(b"second\n").unwrap();
    }
    assert_eq!(fresh_calls, 1);
    assert_eq!(fs::read_to_string(&fresh).unwrap(), "first\nsecond\n");

    let existing = dir.join("existing.log");
    fs::write(&existing, b"old\n").unwrap();
    let mut seen = Vec::new();
    {
        let mut file = SafeFile::open_staged_private_append(&existing, &hardened, |target| {
            seen.push(target.to_path_buf());
            Ok(())
        })
        .unwrap();
        file.write_all(b"one\n").unwrap();
    }
    {
        let mut file = SafeFile::open_staged_private_append(&existing, &hardened, |target| {
            seen.push(target.to_path_buf());
            Ok(())
        })
        .unwrap();
        file.write_all(b"two\n").unwrap();
    }
    assert_eq!(seen, vec![HostPath::canonical(&existing).unwrap()]);
    assert_eq!(fs::read_to_string(&existing).unwrap(), "old\none\ntwo\n");

    let _ = fs::remove_dir_all(&dir);
}
