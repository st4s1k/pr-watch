use std::path::PathBuf;

use super::AgyGuardDir;

fn function_body<'a>(source: &'a str, name: &str) -> &'a str {
    let needle = format!("fn {name}(");
    let from = source
        .find(&needle)
        .unwrap_or_else(|| panic!("missing fn {name}"));
    let rest = &source[from..];
    let to = rest[1..]
        .find("\n    fn ")
        .or_else(|| rest[1..].find("\nfn "))
        .map_or(rest.len(), |at| at + 1);
    &rest[..to]
}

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
fn verify_owned_dir_avoids_unsafe_and_accepts_private_dir() {
    let source = include_str!("../agyguard.rs");
    let body = function_body(source, "verify_owned_dir");
    assert!(
        !body.contains("unsafe {"),
        "verify_owned_dir must not use unsafe blocks"
    );

    let dir = unique_temp_dir("part1");
    AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
    AgyGuardDir::verify_owned_dir(&dir).expect("owned private dir verified");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn verify_owned_dir_rejects_permissive_dir_without_literal_0o777() {
    let source = include_str!("../agyguard.rs");
    let body = function_body(source, "verify_owned_dir");
    assert!(
        !body.contains("0o777"),
        "verify_owned_dir must not contain literal 0o777"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = unique_temp_dir("part2");
        AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))
            .expect("set permissive mode");
        assert!(
            AgyGuardDir::verify_owned_dir(&dir).is_err(),
            "permissive directory must be rejected"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn write_private_new_file_avoids_unsafe_and_writes_private_file() {
    let source = include_str!("../agyguard.rs");
    let body = function_body(source, "write_private_new_file");
    assert!(
        !body.contains("unsafe {"),
        "write_private_new_file must not use unsafe blocks"
    );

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
fn write_private_new_file_checks_mode_without_literal_0o777() {
    let source = include_str!("../agyguard.rs");
    let body = function_body(source, "write_private_new_file");
    assert!(
        !body.contains("0o777"),
        "write_private_new_file must not contain literal 0o777"
    );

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
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn verify_owned_file_rejects_permissive_or_symlinked_file_without_unsafe_or_0o777() {
    let source = include_str!("../agyguard.rs");
    for name in ["verify_owned_file", "verify_owned_entry"] {
        let body = function_body(source, name);
        assert!(
            !body.contains("unsafe {"),
            "{name} must not use unsafe blocks"
        );
        assert!(
            !body.contains("0o777"),
            "{name} must not contain literal 0o777"
        );
    }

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
