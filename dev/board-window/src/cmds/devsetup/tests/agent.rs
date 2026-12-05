use super::*;

#[test]
fn the_plist_is_plistlibs_text() {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let want = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\t<key>EnvironmentVariables</key>\n\t<dict>\n\t\t<key>PATH</key>\n\t\t<string>/a&amp;b:/c&lt;d&gt;:/bin</string>\n\t</dict>\n\
\t<key>KeepAlive</key>\n\t<dict>\n\t\t<key>SuccessfulExit</key>\n\t\t<false/>\n\t</dict>\n\t<key>Label</key>\n\t<string>local.x</string>\n\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>/t/dev/board-window/target/release/prw-dev</string>\n\t\t<string>tray</string>\n\t</array>\n\
\t<key>RunAtLoad</key>\n\t<true/>\n\t<key>StandardErrorPath</key>\n\t<string>/t/dev/state/boot.log</string>\n\t<key>StandardOutPath</key>\n\t<string>/t/dev/state/boot.log</string>\n</dict>\n</plist>\n";
    assert_eq!(
        LaunchAgent::plist("local.x", "/t/dev", "/a&b:/c<d>:/bin"),
        want
    );
}

#[test]
fn a_named_home_reaches_the_tray_at_login() {
    let root = std::env::temp_dir().join(format!("agent-named-home-{}", std::process::id()));
    let tools = root.join("dev");
    std::fs::create_dir_all(tools.join("../.git")).unwrap();
    std::fs::create_dir_all(tools.join("board-window")).unwrap();
    std::fs::write(tools.join("board-window/Cargo.toml"), "").unwrap();
    std::env::set_var("PR_WATCH_DEV_HOME", "/h/home");
    let text = LaunchAgent::plist("local.x", &tools.to_string_lossy(), "/bin");
    std::env::remove_var("PR_WATCH_DEV_HOME");
    std::fs::remove_dir_all(&root).unwrap();
    assert!(
        text.contains("<key>PR_WATCH_DEV_HOME</key>\n\t\t<string>/h/home</string>"),
        "{text}"
    );
}

#[test]
fn a_named_home_before_the_move_keeps_the_env_path_not_dev() {
    let root = std::env::temp_dir().join(format!("agent-before-move-{}", std::process::id()));
    let tools = root.join("dev");
    std::fs::create_dir_all(tools.join("../.git")).unwrap();
    std::fs::create_dir_all(tools.join("board-window")).unwrap();
    std::fs::write(tools.join("board-window/Cargo.toml"), "").unwrap();
    std::fs::create_dir_all(tools.join("state")).unwrap();
    std::env::set_var("PR_WATCH_DEV_HOME", "/h/home");
    let text = LaunchAgent::plist("local.x", &tools.to_string_lossy(), "/bin");
    std::env::remove_var("PR_WATCH_DEV_HOME");
    std::fs::remove_dir_all(&root).unwrap();
    assert!(
        text.contains("<key>PR_WATCH_DEV_HOME</key>\n\t\t<string>/h/home</string>"),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "<string>{}/state/boot.log</string>",
            tools.display()
        )),
        "{text}"
    );
}

#[test]
fn reload_boots_out_and_bootstraps_when_loaded() {
    let root = std::env::temp_dir().join(format!("agent-reload-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let missing = root.join("missing.plist");
    let mut missing_calls = Vec::new();
    LaunchAgent::reload_with(&missing, "gui/1", |args| {
        missing_calls.push(
            args.iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>(),
        );
        true
    });
    assert_eq!(missing_calls, Vec::<Vec<String>>::new());

    let file = root.join("local.pr-watch-runner.plist");
    std::fs::write(&file, "<plist/>").unwrap();
    let mut unloaded_calls = Vec::new();
    LaunchAgent::reload_with(&file, "gui/1", |args| {
        unloaded_calls.push(
            args.iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>(),
        );
        false
    });
    assert_eq!(
        unloaded_calls,
        vec![vec!["print", "gui/1/local.pr-watch-runner"]]
    );

    let mut calls = Vec::new();
    LaunchAgent::reload_with(&file, "gui/1", |args| {
        calls.push(
            args.iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>(),
        );
        true
    });
    std::fs::remove_dir_all(&root).unwrap();
    let file_str = file.to_string_lossy().into_owned();
    assert_eq!(
        calls,
        vec![
            vec!["print", "gui/1/local.pr-watch-runner"],
            vec!["bootout", "gui/1/local.pr-watch-runner"],
            vec!["bootstrap", "gui/1", &file_str],
        ]
    );
}

#[test]
fn every_tray_of_the_program_is_found_but_not_the_helper() {
    let proc = |pid: &str, command: &str| Proc {
        pid: pid.into(),
        ppid: "1".into(),
        secs: 1,
        command: command.into(),
    };
    let table = [
        proc("10", "/t/prw-dev tray"),
        proc("11", "/t/prw-dev tray --no-boot"),
        proc("12", "/t/prw-dev tray --again"),
        proc("13", "/other/prw-dev tray"),
        proc("14", "/t/prw-dev run boot"),
    ];
    assert_eq!(LaunchAgent::trays(&table, "/t/prw-dev"), vec![10, 11]);
}
