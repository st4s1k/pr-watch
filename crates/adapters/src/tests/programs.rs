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
