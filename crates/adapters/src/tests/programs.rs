use super::*;

#[test]
fn windows_run_check_uses_delayed_errorlevel_expansion() {
    let args = HostPrograms::windows_check_args("git status");
    assert_eq!(args.first().map(String::as_str), Some("/V:ON"));
    assert_eq!(args.get(1).map(String::as_str), Some("/C"));
    let script = args.get(2).expect("cmd script arg");
    assert!(script.contains("!ERRORLEVEL!"), "{script}");
    assert!(!script.contains("%ERRORLEVEL%"), "{script}");
}

#[cfg(unix)]
#[test]
fn verify_signature_team_of_and_mac_name_time_out_on_hanging_program() {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("prw-programs-timeout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("hang");
    std::fs::write(&script, "#!/bin/sh\nsleep 3600\n").unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();
    let bin = script.to_str().unwrap();
    let limit = Duration::from_millis(100);

    let sig = verify_signature_with(bin, &dir, limit);
    assert!(
        matches!(sig, Err(SignatureFault::NotRun(ref msg)) if msg.contains(process::STOPPED)),
        "{sig:?}"
    );
    assert_eq!(team_of_with(bin, &dir, limit), None);
    let fallback = std::env::var("COMPUTERNAME")
        .ok()
        .unwrap_or_else(|| "this Mac".to_string());
    assert_eq!(mac_name_with(bin, limit), fallback);
    let _ = std::fs::remove_dir_all(&dir);
}
