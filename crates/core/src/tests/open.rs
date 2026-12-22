#[cfg(unix)]
#[test]
fn run_opener_times_out_with_timed_out_error() {
    use std::path::Path;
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
    use std::path::Path;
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

#[cfg(unix)]
#[test]
fn waiter_command_names_the_old_pid_the_window_and_the_state_folder() {
    use std::ffi::OsStr;
    use std::path::Path;
    let command = crate::open::Target(Path::new("/A/PR Watch.app")).waiter_command(
        prw_types::window::Window::Hidden,
        42,
        &prw_types::statedir::StateDir::new("/work/second copy"),
        OsStr::new("PR Watch"),
    );
    assert_eq!(
        command.get_program(),
        "/A/PR Watch.app/Contents/MacOS/PR Watch"
    );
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
fn bundle_of_walks_up_from_the_executable() {
    use std::path::Path;
    assert_eq!(
        super::bundle_of(Path::new("/A/PR Watch.app/Contents/MacOS/PR Watch")),
        Some(Path::new("/A/PR Watch.app").to_path_buf())
    );
}

#[test]
fn the_bundle_opens_as_the_same_app_or_as_a_new_instance_with_its_state_folder() {
    use super::OpenAs;
    use std::ffi::OsStr;
    use std::path::Path;
    let args = |open_as| -> Vec<String> {
        let command = super::Target(Path::new("/A/PR Watch.app")).bundle_app_command(
            prw_types::window::Window::Shown,
            open_as,
            Path::new("/work/second copy"),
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
