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

#[test]
fn verify_owned_dir_avoids_unsafe_and_accepts_private_dir() {
    let source = include_str!("../agyguard.rs");
    let body = function_body(source, "verify_owned_dir");
    assert!(
        !body.contains("unsafe {"),
        "verify_owned_dir must not use unsafe blocks"
    );

    let dir = std::env::temp_dir().join(format!(
        "prw-agyguard-part1-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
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
        let dir = std::env::temp_dir().join(format!(
            "prw-agyguard-part2-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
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

    let dir = std::env::temp_dir().join(format!(
        "prw-agyguard-part3-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    AgyGuardDir::create_private_new_dir(&dir).expect("private dir created");
    let file = dir.join("hooks.json");
    AgyGuardDir::write_private_new_file(&file, b"{}").expect("private file written");
    assert_eq!(
        std::fs::read(&file).expect("read written file"),
        b"{}".as_slice()
    );
    let _ = std::fs::remove_dir_all(&dir);
}
