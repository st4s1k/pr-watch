use std::ffi::OsStr;
use std::path::Path;

use prw_types::statedir::StateDir;

#[cfg(unix)]
#[test]
fn run_opener_times_out_with_timed_out_error() {
    use std::process::Command;
    use std::time::Duration;

    let mut command = Command::new("sh");
    command.args(["-c", "sleep 3600"]);
    let target = Path::new("/tmp/example");
    let err = super::run_opener(command, target, Duration::from_millis(100)).unwrap_err();
    assert!(matches!(err, super::OpenError::TimedOut(ref p) if p == target));
    assert!(err.to_string().contains(crate::process::STOPPED), "{err}");
}

#[cfg(unix)]
#[test]
fn run_opener_does_not_hang_when_child_forks_stdio_helper() {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;
    use std::time::{Duration, Instant};

    let dir = prw_types::fresh_dir("prw-open-fork");
    let tmp_file = dir.join("child.pid.tmp");
    let pid_file = dir.join("child.pid");
    let script = dir.join("opener.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nsleep 3600 &\necho $! > '{}' && mv '{}' '{}'\nexit 0\n",
            tmp_file.display(),
            tmp_file.display(),
            pid_file.display()
        ),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let started = Instant::now();
    let command = Command::new(&script);
    let done = super::run_opener(command, Path::new("/tmp/example"), Duration::from_secs(5));
    let elapsed = started.elapsed();

    if let Ok(pid) = std::fs::read_to_string(&pid_file) {
        let pid = pid.trim();
        if !pid.is_empty() {
            let mut kill = Command::new("kill");
            kill.args(["-9", pid]);
            let _ = crate::process::run_quiet(kill, "kill", Duration::from_secs(5));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);

    assert!(done.is_ok(), "{done:?}");
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
}

#[test]
fn the_waiter_is_the_program_of_the_app_it_opens_whatever_the_running_one_is_called() {
    let root = prw_types::fresh_dir("prw-open-waiter");
    let app = root.join("PR Watch Plus.app");
    let program = app.join("Contents/MacOS/PR Watch Plus");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(&program, "").unwrap();
    let command = super::Target(&app)
        .waiter_command(
            prw_types::window::Window::Hidden,
            42,
            &StateDir::new("/work/second copy"),
        )
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(command.get_program(), program);
    let args: Vec<_> = command
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args,
        [
            "window",
            "--after-pid",
            "42",
            "--relaunched",
            "hidden",
            "--state-dir",
            "/work/second copy"
        ]
    );
}

#[test]
fn an_app_without_a_program_gets_no_waiter_and_says_why() {
    let root = prw_types::fresh_dir("prw-open-no-waiter");
    let app = root.join("PR Watch Plus.app");
    let refused = super::Target(&app)
        .waiter_command(
            prw_types::window::Window::Hidden,
            42,
            &StateDir::new("/work/second copy"),
        )
        .map(|_| ());
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        matches!(refused, Err(crate::HereError::ProgramUnread { folder, .. }) if folder == app.join("Contents/MacOS"))
    );
}

#[test]
fn bundle_of_walks_up_from_the_executable() {
    assert_eq!(
        super::bundle_of(Path::new("/A/PR Watch.app/Contents/MacOS/PR Watch")),
        Some(Path::new("/A/PR Watch.app").to_path_buf())
    );
}

#[test]
fn the_bundle_opens_as_the_same_app_or_as_a_new_instance_with_its_state_folder() {
    use super::OpenAs;
    let args = |open_as| -> Vec<String> {
        let command = super::Target(Path::new("/A/PR Watch.app")).bundle_app_command(
            prw_types::window::Window::Shown,
            open_as,
            &StateDir::new("/work/second copy"),
        );
        assert_eq!(command.get_program(), "open");
        assert_eq!(
            command.get_envs().collect::<Vec<_>>(),
            [(
                OsStr::new("PRW_STATE_DIR"),
                Some(OsStr::new("/work/second copy"))
            )]
        );
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    };
    let opened = ["/A/PR Watch.app", "--args", "--relaunched", "shown"];
    assert_eq!(args(OpenAs::SameApp), [&["-g"], &opened[..]].concat());
    assert_eq!(
        args(OpenAs::NewInstance),
        [&["-g", "-n"], &opened[..]].concat()
    );
}

#[cfg(unix)]
mod the_state_folder {
    use std::ffi::OsString;
    use std::path::Path;

    use prw_types::statedir::StateDir;

    struct OldApp {
        state_dir: Option<&'static str>,
        config: Option<&'static str>,
    }

    impl OldApp {
        fn names_to_the_new_app(&self, folder: &StateDir) -> Option<OsString> {
            for (name, value) in [
                ("HOME", Some("/home/me")),
                ("PRW_STATE_DIR", self.state_dir),
                ("PR_WATCH_CONFIG", self.config),
            ] {
                match value {
                    Some(value) => std::env::set_var(name, value),
                    None => std::env::remove_var(name),
                }
            }
            crate::open::Target(Path::new("/A/PR Watch.app"))
                .bundle_app_command(
                    prw_types::window::Window::Shown,
                    crate::open::OpenAs::SameApp,
                    folder,
                )
                .get_envs()
                .find(|(name, _)| *name == "PRW_STATE_DIR")
                .map_or(self.state_dir.map(OsString::from), |(_, value)| {
                    value.map(OsString::from)
                })
        }
    }

    #[test]
    fn is_not_named_when_the_new_app_finds_it_so_its_terminal_can_start_a_second_copy() {
        let normal = OldApp {
            state_dir: None,
            config: None,
        };
        let home = StateDir::new("/home/me/.pr-watch");
        assert_eq!(normal.names_to_the_new_app(&home), None);
    }

    #[test]
    fn is_not_named_when_the_new_app_finds_it_by_the_config_variable() {
        let second = OldApp {
            state_dir: None,
            config: Some("/work/second copy/config.json"),
        };
        let folder = StateDir::new("/work/second copy");
        assert_eq!(second.names_to_the_new_app(&folder), None);
    }

    #[test]
    fn loses_the_name_an_earlier_update_gave_it_when_the_new_app_finds_it() {
        let updated = OldApp {
            state_dir: Some("/home/me/.pr-watch"),
            config: None,
        };
        let home = StateDir::new("/home/me/.pr-watch");
        assert_eq!(updated.names_to_the_new_app(&home), None);
    }

    #[test]
    fn is_named_when_the_new_app_would_find_another_or_none() {
        let config = Some("/work/second copy/config.json");
        for (state_dir, config, folder) in [
            (None, None, "/work/flag"),
            (Some("/work/named"), None, "/work/named"),
            (Some("/work/named"), config, "/work/named"),
            (None, config, "/home/me/.pr-watch"),
            (None, Some("/work/other.json"), "/home/me/.pr-watch"),
        ] {
            let old = OldApp { state_dir, config };
            assert_eq!(
                old.names_to_the_new_app(&StateDir::new(folder)),
                Some(folder.into()),
                "PRW_STATE_DIR={state_dir:?} PR_WATCH_CONFIG={config:?}"
            );
        }
    }
}

fn opener(system: prw_types::System, ask: super::Ask, target: &str) -> super::Opener {
    super::Opener::of(system, ask, std::path::Path::new(target)).unwrap()
}

fn words(system: prw_types::System, ask: super::Ask, target: &str) -> (&'static str, Vec<String>) {
    let opener = opener(system, ask, target);
    let args = opener
        .args
        .iter()
        .map(|arg| match arg {
            super::Arg::Plain(text) | super::Arg::Quoted(text) => {
                text.to_string_lossy().into_owned()
            }
        })
        .collect();
    (opener.program, args)
}

#[test]
fn windows_shows_a_script_in_its_folder_and_never_hands_it_over() {
    use super::Ask::Reveal;
    use prw_types::System::Windows;
    let selected = [r#"/select,"C:\work\my tool.bat""#.to_string()];
    for target in [r"C:\work\my tool.bat", "C:/work/my tool.bat"] {
        let (program, args) = words(Windows, Reveal, target);
        assert_eq!(program, "explorer.exe");
        assert_eq!(args, selected);
    }
    let opener = opener(Windows, Reveal, r"C:\work\my tool.bat");
    assert!(matches!(opener.args[..], [super::Arg::Quoted(_)]));
    assert!(!opener.exit_counts);
}

#[test]
fn windows_opens_a_file_whole_in_any_letters_without_a_shell() {
    use super::Ask::Open;
    use prw_types::System::Windows;
    for (target, quoted) in [
        (r"C:\work\a&calc.md", r#""C:\work\a&calc.md""#),
        (
            r"C:\work\Заметки\план 1.md",
            r#""C:\work\Заметки\план 1.md""#,
        ),
        ("C:/work/notes.md", r#""C:\work\notes.md""#),
        (r"C:\work\a,b=c.md", r#""C:\work\a,b=c.md""#),
    ] {
        let (program, args) = words(Windows, Open, target);
        assert_eq!(program, "explorer.exe");
        assert_eq!(args, [quoted]);
        let opener = opener(Windows, Open, target);
        assert!(matches!(opener.args[..], [super::Arg::Quoted(_)]));
        assert!(!opener.exit_counts);
    }
}

#[test]
fn windows_refuses_a_path_that_would_end_its_own_quotes() {
    use super::Ask::{Open, Reveal};
    let target = std::path::Path::new(r#"C:\work\tool.bat",x\..\a.md"#);
    for ask in [Open, Reveal] {
        let said = super::Opener::of(prw_types::System::Windows, ask, target);
        assert!(matches!(said, Err(super::OpenError::OpenerFailed(path)) if path == target));
    }
}

#[test]
fn macos_and_linux_keep_their_openers() {
    use super::Ask::{Open, Reveal};
    use prw_types::System::{Linux, Mac};
    let target = "/work/my tool.sh";
    for (system, ask, program, args) in [
        (Mac, Open, "open", vec![target]),
        (Mac, Reveal, "open", vec!["-R", target]),
        (Linux, Open, "xdg-open", vec![target]),
        (Linux, Reveal, "xdg-open", vec!["/work"]),
    ] {
        let (said, said_args) = words(system, ask, target);
        assert_eq!(
            (said, said_args),
            (program, args.iter().map(ToString::to_string).collect())
        );
        assert!(opener(system, ask, target).exit_counts);
    }
}

#[cfg(unix)]
#[test]
fn an_opener_whose_exit_does_not_count_fails_only_unstarted_or_for_a_missing_file() {
    let dir = prw_types::fresh_dir("prw-open-exit");
    let gone = dir.join("gone.bat");
    let fails = |program, exit_counts, target: &std::path::Path| {
        let opener = super::Opener {
            program,
            args: Vec::new(),
            exit_counts,
        };
        match opener.run(target) {
            Ok(()) => false,
            Err(super::OpenError::OpenerFailed(path)) => path == target,
            Err(other) => panic!("{other}"),
        }
    };
    let ignored = fails("false", false, &dir);
    let counted = fails("false", true, &dir);
    let unstarted = fails("prw-no-such-opener", false, &dir);
    let missing = fails("true", false, &gone);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!ignored);
    assert!(counted);
    assert!(unstarted);
    assert!(missing);
}

#[cfg(windows)]
#[test]
fn a_file_that_is_not_there_is_neither_opened_nor_shown() {
    let dir = prw_types::fresh_dir("prw-open-gone");
    let gone = dir.join("gone.bat");
    let done = [super::Ask::Open, super::Ask::Reveal].map(|ask| {
        super::Opener::of(prw_types::System::Windows, ask, &gone)
            .unwrap()
            .run(&gone)
    });
    let _ = std::fs::remove_dir_all(&dir);
    for said in done {
        assert!(matches!(said, Err(super::OpenError::OpenerFailed(ref p)) if *p == gone));
    }
}
