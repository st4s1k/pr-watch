use super::*;

#[test]
fn the_plist_is_plistlibs_text() {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let want = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\t<key>EnvironmentVariables</key>\n\t<dict>\n\t\t<key>PATH</key>\n\t\t<string>/a&amp;b:/c&lt;d&gt;:/bin</string>\n\t\t<key>PRW_DEV_TOOLS</key>\n\t\t<string>/t/dev</string>\n\t</dict>\n\
\t<key>KeepAlive</key>\n\t<dict>\n\t\t<key>SuccessfulExit</key>\n\t\t<false/>\n\t</dict>\n\t<key>Label</key>\n\t<string>local.x</string>\n\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>/t/dev/board-window/target/release/prw-dev</string>\n\t\t<string>tray</string>\n\t</array>\n\
\t<key>RunAtLoad</key>\n\t<true/>\n\t<key>StandardErrorPath</key>\n\t<string>/t/dev/state/boot.log</string>\n\t<key>StandardOutPath</key>\n\t<string>/t/dev/state/boot.log</string>\n</dict>\n</plist>\n";
    assert_eq!(
        LaunchAgent::plist("local.x", "/t/dev", "/a&b:/c<d>:/bin"),
        want
    );
}

#[test]
fn the_plist_uses_dev_app_hidden_when_installed() {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let text = LaunchAgent::plist_for("local.x", "/t/dev", "/bin", true);
    assert!(
        text.contains(
            "<key>ProgramArguments</key>\n\t<array>\n\t\t<string>/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)</string>\n\t\t<string>--relaunched</string>\n\t\t<string>hidden</string>\n\t</array>"
        ),
        "{text}"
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
        proc("9", "/t/prw-dev tray"),
        proc(
            "10",
            "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)",
        ),
        proc(
            "11",
            "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev) window --app",
        ),
        proc(
            "12",
            "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev) --again",
        ),
        proc("13", "/other/PR Watch"),
        proc("14", "/t/prw-dev run boot"),
        proc("15", "/t/prw-dev tray --again"),
        proc("99", "/t/prw-dev tray"),
    ];
    assert_eq!(
        LaunchAgent::trays_for(&table, "/t/prw-dev", DEV_APP_EXE, 99),
        vec![9, 10, 11]
    );
}

#[test]
fn kick_spawns_detached_tray_again_child_process() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("agent-kick-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let tools = root.join("dev");
    let bin = tools.join("board-window/target/release/prw-dev");
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    let marker = root.join("kicked");
    fs::write(
        &bin,
        format!("#!/bin/sh\nprintf '%s' \"$*\" > \"{}\"\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();

    LaunchAgent::kick(&tools);
    let want = "tray --again";
    let read = || fs::read_to_string(&marker).unwrap_or_default();
    let start = std::time::Instant::now();
    while read() != want && start.elapsed() < std::time::Duration::from_secs(60) {
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let said = read();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(said, want);
}

#[test]
fn loaded_program_reads_program_line_from_launchctl_print() {
    let out = "gui/1/local.pr-watch-runner = {\n\
        \tstate = running\n\
        \tprogram = /t/dev/board-window/target/release/prw-dev\n\
        \targuments = {\n\
        \t\t/t/dev/board-window/target/release/prw-dev\n\
        \t\ttray\n\
        \t}\n\
        }\n";
    assert_eq!(
        LaunchAgent::loaded_program(out),
        Some("/t/dev/board-window/target/release/prw-dev")
    );
    assert_eq!(LaunchAgent::loaded_program("state = running\n"), None);
}

#[test]
fn program_running_checks_only_the_wanted_program() {
    let proc = |pid: &str, command: &str| Proc {
        pid: pid.into(),
        ppid: "1".into(),
        secs: 1,
        command: command.into(),
    };
    let only_tray = [proc("9", "/t/prw-dev tray")];
    assert!(LaunchAgent::program_running(
        &only_tray,
        "/t/prw-dev",
        DEV_APP_EXE,
        false
    ));
    assert!(!LaunchAgent::program_running(
        &only_tray,
        "/t/prw-dev",
        DEV_APP_EXE,
        true
    ));
    let with_dev_app = [
        proc("9", "/t/prw-dev tray"),
        proc(
            "10",
            "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev)",
        ),
    ];
    assert!(LaunchAgent::program_running(
        &with_dev_app,
        "/t/prw-dev",
        DEV_APP_EXE,
        true
    ));
    let only_helper = [proc(
        "12",
        "/Applications/PR Watch (Dev).app/Contents/MacOS/PR Watch (Dev) --again",
    )];
    assert!(!LaunchAgent::program_running(
        &only_helper,
        "/t/prw-dev",
        DEV_APP_EXE,
        true
    ));
}

#[test]
fn ensure_switches_loaded_job_when_program_changes() {
    let root = std::env::temp_dir().join(format!("agent-ensure-switch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("local.pr-watch-runner.plist");
    let want = LaunchAgent::plist_for(LABEL, "/t/dev", "/bin", true);
    fs::write(&file, &want).unwrap();
    let print_out = "\tprogram = /t/dev/board-window/target/release/prw-dev\n";
    let mut calls = Vec::new();
    let outcome = LaunchAgent::ensure_with(
        &EnsureSpec {
            file: &file,
            want: &want,
            want_program: DEV_APP_EXE,
            boot: "PR Watch (Dev) --relaunched hidden",
            domain: "gui/1",
            print_out: Some(print_out),
            already_running: false,
        },
        |args| {
            calls.push(
                args.iter()
                    .map(std::string::ToString::to_string)
                    .collect::<Vec<_>>(),
            );
            true
        },
    );
    let file_str = file.to_string_lossy().into_owned();
    let _ = fs::remove_dir_all(&root);
    assert_eq!(
        calls,
        vec![
            vec!["bootout", "gui/1/local.pr-watch-runner"],
            vec!["bootstrap", "gui/1", &file_str],
        ]
    );
    assert!(outcome.said.contains("switched"), "{}", outcome.said);
    assert!(outcome.need.is_none());
}

#[test]
fn ensure_starts_no_second_copy_when_wanted_program_already_runs() {
    let root = std::env::temp_dir().join(format!("agent-ensure-nocopy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("local.pr-watch-runner.plist");
    let want = LaunchAgent::plist_for(LABEL, "/t/dev", "/bin", true);
    let print_out = "\tprogram = /t/dev/board-window/target/release/prw-dev\n";

    let mut calls_loaded = Vec::new();
    let outcome_loaded = LaunchAgent::ensure_with(
        &EnsureSpec {
            file: &file,
            want: &want,
            want_program: DEV_APP_EXE,
            boot: "PR Watch (Dev) --relaunched hidden",
            domain: "gui/1",
            print_out: Some(print_out),
            already_running: true,
        },
        |args| {
            calls_loaded.push(
                args.iter()
                    .map(std::string::ToString::to_string)
                    .collect::<Vec<_>>(),
            );
            true
        },
    );
    assert_eq!(
        calls_loaded,
        vec![vec!["bootout", "gui/1/local.pr-watch-runner"]],
        "boots out old job and does not bootstrap a second copy"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), want);
    assert!(outcome_loaded.need.is_none());

    let mut calls_unloaded = Vec::new();
    let outcome_unloaded = LaunchAgent::ensure_with(
        &EnsureSpec {
            file: &file,
            want: &want,
            want_program: DEV_APP_EXE,
            boot: "PR Watch (Dev) --relaunched hidden",
            domain: "gui/1",
            print_out: None,
            already_running: true,
        },
        |args| {
            calls_unloaded.push(
                args.iter()
                    .map(std::string::ToString::to_string)
                    .collect::<Vec<_>>(),
            );
            true
        },
    );
    let _ = fs::remove_dir_all(&root);
    assert_eq!(calls_unloaded, Vec::<Vec<String>>::new());
    assert!(outcome_unloaded.need.is_none());
}

#[test]
fn ensure_keeps_loaded_job_when_program_matches() {
    let root = std::env::temp_dir().join(format!("agent-ensure-same-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("local.pr-watch-runner.plist");
    let want = LaunchAgent::plist_for(LABEL, "/t/dev", "/bin", true);
    fs::write(&file, &want).unwrap();
    let print_out = format!("\tprogram = {DEV_APP_EXE}\n");
    let mut calls = Vec::new();
    let outcome = LaunchAgent::ensure_with(
        &EnsureSpec {
            file: &file,
            want: &want,
            want_program: DEV_APP_EXE,
            boot: "PR Watch (Dev) --relaunched hidden",
            domain: "gui/1",
            print_out: Some(&print_out),
            already_running: true,
        },
        |args| {
            calls.push(
                args.iter()
                    .map(std::string::ToString::to_string)
                    .collect::<Vec<_>>(),
            );
            true
        },
    );
    let _ = fs::remove_dir_all(&root);
    assert_eq!(calls, Vec::<Vec<String>>::new());
    assert!(outcome.said.starts_with("there, runs "), "{}", outcome.said);
}

#[test]
fn ensure_needs_a_file_it_could_not_write_and_says_why() {
    let root = std::env::temp_dir().join(format!("agent-ensure-refused-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let plain = root.join("LaunchAgents");
    fs::write(&plain, "a file, not a folder").unwrap();
    let file = plain.join("local.pr-watch-runner.plist");
    let mut calls = 0;
    let outcome = LaunchAgent::ensure_with(
        &EnsureSpec {
            file: &file,
            want: "a plist",
            want_program: "/t/prw-dev",
            boot: "/t/prw-dev tray",
            domain: "gui/1",
            print_out: None,
            already_running: false,
        },
        |_| {
            calls += 1;
            true
        },
    );
    let _ = fs::remove_dir_all(&root);
    let start = format!("not written to {}: ", file.display());
    assert!(outcome.said.starts_with(&start), "{}", outcome.said);
    let need = outcome.need.expect("a file not written is still needed");
    assert!(need.starts_with(&start), "{need}");
    assert_eq!(calls, 0, "a file that is not there is not loaded");
}

fn login_folder(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("agent-rewrite-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn a_start_at_login_file_that_differs_is_replaced_whole() {
    let root = login_folder("differs");
    let file = root.join("local.pr-watch-runner.plist");
    fs::write(&file, "an old plist, longer than the new one").unwrap();
    let was = fs::File::open(&file).unwrap();
    LaunchAgent::rewrite_at(&file, "a new plist").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "a new plist");
    assert_eq!(
        std::io::read_to_string(was).unwrap(),
        "an old plist, longer than the new one",
        "the old file is swapped for a whole new one, never written in place"
    );
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_start_at_login_file_that_could_not_be_written_keeps_its_text_and_says_why() {
    let root = login_folder("refused");
    let file = root.join(format!("{}.plist", "n".repeat(249)));
    fs::write(&file, "the old plist").unwrap();
    let why = LaunchAgent::rewrite_at(&file, "a new plist").unwrap_err();
    assert!(why.to_string().contains("File name too long"), "{why}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "the old plist");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_start_at_login_file_that_is_not_there_is_not_made() {
    let root = login_folder("absent");
    let file = root.join("local.pr-watch-runner.plist");
    LaunchAgent::rewrite_at(&file, "a new plist").unwrap();
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&root);
}
