#[cfg(unix)]
#[test]
fn branch_times_out_without_hanging() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let dir = prw_types::fresh_dir("prw-lent-timeout");
    let script = dir.join("git");
    std::fs::write(&script, "#!/bin/sh\nsleep 3600\n").unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let out = super::branch_with(script.to_str().unwrap(), &dir, Duration::from_millis(100));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out, "");
}
