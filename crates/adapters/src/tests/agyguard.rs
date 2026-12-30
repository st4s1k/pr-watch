use std::path::PathBuf;

use super::AgyGuardDir;

fn unique_temp_dir(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "prw-agyguard-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ))
}

#[test]
fn verify_owned_dir_accepts_private_dir_and_rejects_file() {
    let dir = unique_temp_dir("part1");
    AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
    assert!(AgyGuardDir::verify_owned_dir(&dir).is_ok());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::symlink_metadata(&dir)
            .expect("dir metadata")
            .permissions()
            .mode()
            & 0o0777;
        assert_eq!(mode, 0o700);
    }

    let file = dir.join("not-a-dir");
    AgyGuardDir::write_private_new_file(&file, b"{}").expect("private file written");
    let err = AgyGuardDir::verify_owned_dir(&file).expect_err("file must not verify as dir");
    assert!(err.to_string().contains("not a private directory"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn verify_owned_dir_rejects_permissive_dir() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = unique_temp_dir("part2");
        AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))
            .expect("set permissive mode");
        let err =
            AgyGuardDir::verify_owned_dir(&dir).expect_err("permissive directory must be rejected");
        assert!(err.to_string().contains("0700"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[cfg(not(unix))]
    {
        let dir = unique_temp_dir("part2");
        AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
        assert!(AgyGuardDir::verify_owned_dir(&dir).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn write_private_new_file_writes_private_file() {
    let dir = unique_temp_dir("part3");
    AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
    let file = dir.join("hooks.json");
    AgyGuardDir::write_private_new_file(&file, b"{}").expect("private file written");
    assert_eq!(
        std::fs::read(&file).expect("read written file"),
        b"{}".as_slice()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn write_private_new_file_sets_private_mode_and_rejects_existing_file() {
    let dir = unique_temp_dir("part4");
    AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
    let file = dir.join("hooks.json");
    AgyGuardDir::write_private_new_file(&file, b"{}").expect("private file written");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::symlink_metadata(&file)
            .expect("file metadata")
            .permissions()
            .mode()
            & 0o0777;
        assert_eq!(mode, 0o600);
    }
    assert!(
        AgyGuardDir::write_private_new_file(&file, b"{}").is_err(),
        "pre-existing file must be rejected"
    );
    drop(AgyGuardDir { root: dir.clone() });
    assert!(!dir.exists(), "drop must remove owned guard directory");
}

#[test]
fn verify_owned_file_rejects_permissive_or_symlinked_file() {
    let dir = unique_temp_dir("part5");
    AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
    let file = dir.join("hooks.json");
    AgyGuardDir::write_private_new_file(&file, b"{}").expect("private file written");
    AgyGuardDir::verify_owned_file(&file).expect("private file verified");
    assert!(
        AgyGuardDir::verify_owned_file(&dir).is_err(),
        "directory must be rejected as a file"
    );
    assert!(
        AgyGuardDir::verify_owned_file(&dir.join("missing.json")).is_err(),
        "missing file must be rejected"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let link = dir.join("hooks-link.json");
        std::os::unix::fs::symlink(&file, &link).expect("create symlink");
        assert!(
            AgyGuardDir::verify_owned_file(&link).is_err(),
            "symlinked file must be rejected"
        );
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o0644))
            .expect("set permissive mode");
        assert!(
            AgyGuardDir::verify_owned_file(&file).is_err(),
            "permissive file must be rejected"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
