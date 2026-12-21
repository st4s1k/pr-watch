use super::*;
use serde_json::json;
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;

#[test]
fn an_early_end_says_how_the_program_ended() {
    #[cfg(unix)]
    let status = std::process::ExitStatus::from_raw(256);
    #[cfg(windows)]
    let status = std::os::windows::process::ExitStatusExt::from_raw(1);
    let said = ended_at_once(status, Some(&json!({"how": "Terminated by Hangup"}))).to_string();
    assert!(said.contains("Terminated by Hangup"), "{said}");
    assert!(ended_at_once(status, None)
        .to_string()
        .contains("kept no word"));
}

#[cfg(unix)]
#[test]
fn eagain_is_not_collapsed_to_host_ended_at_once() {
    let status = std::process::ExitStatus::from_raw(i32::from(EAGAIN_EXIT) << 8);
    let err = ended_at_once(status, None);
    match err {
        StartError::HostNotStarted(io_err) => {
            assert_eq!(io_err.raw_os_error(), Some(libc::EAGAIN));
        }
        other => panic!("expected HostNotStarted(EAGAIN), got {other:?}"),
    }
}

#[test]
fn with_host_uses_explicit_file_and_rejects_missing_file() {
    let root = std::env::temp_dir().join(format!("prw-launch-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let state = StateDir::new(root.clone());
    let missing = root.join("missing-host");
    let present = root.join("present-host");
    std::fs::write(&present, b"").unwrap();

    assert!(matches!(
        Launch::new(&state).with_host(missing).host_exe(),
        Err(StartError::HostMissing(_))
    ));
    let expected = if cfg!(windows) {
        state
            .join("hosts")
            .join(env!("CARGO_PKG_VERSION"))
            .join(host_exe_name())
    } else {
        present.clone()
    };
    assert_eq!(
        Launch::new(&state).with_host(present).host_exe().unwrap(),
        expected
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
mod through_launchd {
    use super::*;
    use crate::session::launchd::tests::{folder, Fake};
    use crate::session::launchd::{JobState, Label, Launchctl};
    use std::sync::Arc;
    use std::time::Instant;

    fn world(name: &str) -> (std::path::PathBuf, StateDir, std::path::PathBuf) {
        let root = folder(name);
        let state = StateDir::new(root.join("state"));
        std::fs::create_dir_all(state.join("sessions")).unwrap();
        std::fs::create_dir_all(root.join("work")).unwrap();
        let host = root.join("pr-watch-session");
        std::fs::write(&host, "#!/bin/sh\nexit 0\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&host, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        (root, state, host)
    }

    fn fake(state: &StateDir, states: Vec<JobState>) -> Arc<Fake> {
        Arc::new(Fake::new(&state.join("launchd"), states))
    }

    fn start(state: &StateDir, host: &std::path::Path, fake: &Arc<Fake>) -> Result<(), StartError> {
        let ctl: Arc<dyn Launchctl> = Arc::<Fake>::clone(fake);
        let setup = Setup {
            dir: Some(host.parent().unwrap().join("work")),
            env: vec![("PRW_STATE_DIR".into(), "/made-up/state".into())],
            unset: vec!["HOME".into()],
        };
        let job = Job {
            job: "chat",
            ticket: "",
            pr: "",
        };
        Launch::new(state)
            .with_host(host.to_path_buf())
            .with_launchctl(Some(ctl))
            .start(
                &"chat-1".parse().unwrap(),
                &job,
                &setup,
                &["/bin/echo".to_string()],
            )
    }

    #[test]
    fn a_start_hands_launchd_the_label_arguments_folder_and_environment_and_spawns_nothing() {
        let (root, state, host) = world("port");
        let fake = fake(&state, vec![JobState::Ended(Some(1))]);
        let label = Label::of(&state, &"chat-1".parse().unwrap());

        let result = start(&state, &host, &fake);

        assert!(
            matches!(result, Err(StartError::HostEndedAtOnce(_))),
            "{result:?}"
        );
        let plist = fake.plist.lock().unwrap().clone();
        assert!(
            plist.contains(&format!("<string>{label}</string>")),
            "{plist}"
        );
        assert!(plist.contains("<string>--state-dir</string>"));
        assert!(plist.contains("<string>/bin/echo</string>"));
        let flat: String = plist.split_whitespace().collect();
        let work = format!(
            "<key>WorkingDirectory</key><string>{}</string>",
            root.join("work").display()
        );
        assert!(flat.contains(&work), "{plist}");
        let handoff = fake.handoff.lock().unwrap().clone();
        assert!(handoff.contains("PRW_STATE_DIR"), "{handoff}");
        assert!(handoff.contains("DISABLE_TELEMETRY"), "{handoff}");
        assert!(
            !handoff.contains("\"HOME\""),
            "an unset name travels: {handoff}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_host_that_ends_at_once_is_reported_at_once_and_eagain_is_not_collapsed() {
        let (root, state, host) = world("ends");
        let began = Instant::now();
        let busy = fake(&state, vec![JobState::Ended(Some(i32::from(EAGAIN_EXIT)))]);
        match start(&state, &host, &busy) {
            Err(StartError::HostNotStarted(why)) => {
                assert_eq!(why.raw_os_error(), Some(libc::EAGAIN));
            }
            other => panic!("expected HostNotStarted(EAGAIN), got {other:?}"),
        }

        let gone = fake(&state, vec![JobState::Gone]);
        LastScreens::new(&state).keep(
            &"chat-1".parse().unwrap(),
            &json!({}),
            "Terminated by Hangup",
            1,
        );
        let said = start(&state, &host, &gone);
        assert!(
            matches!(said, Err(StartError::EndedAtOnce(ref how)) if how == "Terminated by Hangup"),
            "{said:?}"
        );
        assert!(
            began.elapsed() < Duration::from_secs(10),
            "waited out READY"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn launchd_refusing_falls_back_to_the_direct_start() {
        let (root, state, host) = world("refused");
        let refusing =
            Arc::new(Fake::new(&state.join("launchd"), vec![]).refusing("Bootstrap failed: 5"));

        let result = start(&state, &host, &refusing);

        assert!(
            matches!(
                result,
                Err(StartError::HostEndedAtOnce(_) | StartError::EndedAtOnce(_))
            ),
            "the fake host program was run directly: {result:?}"
        );
        let asked = refusing.seen();
        assert_eq!(
            asked.iter().filter(|event| *event == "bootstrap").count(),
            1
        );
        let _ = std::fs::remove_dir_all(root);
    }
}

#[cfg(unix)]
#[test]
fn a_start_of_the_app_sweeps_old_launchd_files_and_a_direct_launch_sweeps_nothing() {
    use crate::session::launchd::tests::{folder, Fake};
    use crate::session::launchd::Launchctl;
    let root = folder("sweeping");
    let state = StateDir::new(root.join("state"));
    let files = state.join("launchd");
    std::fs::create_dir_all(&files).unwrap();
    let left = files.join("old.env");
    std::fs::File::create(&left)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(600))
        .unwrap();

    assert_eq!(
        Launch::new(&state)
            .with_launchctl(None)
            .sweep_launchd_files(),
        0
    );
    assert!(left.exists());
    let ctl: std::sync::Arc<dyn Launchctl> = std::sync::Arc::new(Fake::new(&files, vec![]));
    assert_eq!(
        Launch::new(&state)
            .with_launchctl(Some(ctl))
            .sweep_launchd_files(),
        1
    );
    assert!(!left.exists());
    let _ = std::fs::remove_dir_all(root);
}

#[cfg(unix)]
#[test]
fn a_silent_host_is_killed_and_leaves_no_socket() {
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("prw-launch-silent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let state = StateDir::new(root.clone());
    let pid_file = root.join("host.pid");
    let script = root.join("silent-host.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho $$ > '{}'\nexec sleep 30\n",
            pid_file.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let id: SessionId = "silent-test".parse().unwrap();
    let err = Launch::new(&state)
        .with_host(script)
        .within(Duration::from_millis(250))
        .start(&id, &Job::default(), &Setup::default(), &["true".into()])
        .unwrap_err();
    assert!(matches!(err, StartError::HostSilent(_)), "{err:?}");

    let pid: i32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "silent host still alive");
    assert!(
        !Endpoint::new(&state)
            .folder()
            .join(format!("{}.sock", id.as_str()))
            .exists(),
        "socket file left behind"
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a_socket_path_too_long_to_address_is_named_and_never_called_running() {
    let root = std::env::temp_dir().join(format!("prw-launch-long-{}", std::process::id()));
    let state = StateDir::new(root.join("s".repeat(120)));
    let id: SessionId = "long-test".parse().unwrap();

    let said = Launch::new(&state)
        .with_host(root.join("never-run"))
        .start(&id, &Job::default(), &Setup::default(), &["true".into()])
        .unwrap_err()
        .to_string();

    assert!(said.contains("too long"), "{said}");
    assert!(said.contains(&"s".repeat(120)), "{said}");
    assert!(said.contains(" bytes"), "{said}");
}
