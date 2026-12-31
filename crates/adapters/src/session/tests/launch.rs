#![allow(unsafe_code)]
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
    let root = prw_types::fresh_dir("prw-launch-host");
    let state = StateDir::new(root.clone());
    let missing = root.join("missing-host");
    let present = root.join("present-host");
    std::fs::write(&present, b"").unwrap();

    assert!(matches!(
        Launch::new(&state).with_host(missing).host_exe(),
        Err(StartError::HostMissing(_))
    ));
    let expected = if cfg!(windows) {
        Launch::host_copy(&state.join("hosts"), &present).unwrap()
    } else {
        present.clone()
    };
    assert_eq!(
        Launch::new(&state).with_host(present).host_exe().unwrap(),
        expected
    );

    let _ = std::fs::remove_dir_all(&root);
}

mod host_copy {
    use super::*;
    use std::fs;
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    const WHOLE: &[u8] = b"the whole host program";

    fn world(name: &str) -> (PathBuf, PathBuf) {
        let root = prw_types::fresh_dir(&format!("prw-host-copy-{name}"));
        let source = root.join(host_exe_name());
        fs::write(&source, WHOLE).unwrap();
        (root.join("hosts"), source)
    }

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn touch(path: &Path, when: SystemTime) {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    fn modified(path: &Path) -> SystemTime {
        fs::metadata(path).unwrap().modified().unwrap()
    }

    fn beside(copy: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(copy.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| Some(name.as_str()) != copy.file_name().and_then(|own| own.to_str()))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_first_start_copies_the_host_whole_into_a_folder_named_by_the_version() {
        let (hosts, source) = world("first");

        let copy = Launch::host_copy(&hosts, &source).unwrap();

        assert_ne!(copy, source);
        assert!(copy.starts_with(&hosts), "{}", copy.display());
        let folder = copy
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy();
        assert!(folder.starts_with(env!("CARGO_PKG_VERSION")), "{folder}");
        assert_eq!(fs::read(&copy).unwrap(), WHOLE);
        assert_eq!(beside(&copy), Vec::<String>::new());
    }

    #[test]
    fn a_second_start_reuses_the_copy_and_writes_nothing() {
        let (hosts, source) = world("second");
        let first = Launch::host_copy(&hosts, &source).unwrap();
        touch(&first, at(1_000_000));

        let second = Launch::host_copy(&hosts, &source).unwrap();

        assert_eq!(second, first);
        assert_eq!(modified(&second), at(1_000_000));
        assert_eq!(beside(&second), Vec::<String>::new());
    }

    #[test]
    fn a_cut_copy_is_replaced_by_a_whole_one() {
        let (hosts, source) = world("cut");
        let copy = Launch::host_copy(&hosts, &source).unwrap();
        fs::write(&copy, &WHOLE[..9]).unwrap();

        let again = Launch::host_copy(&hosts, &source).unwrap();

        assert_eq!(again, copy);
        assert_eq!(fs::read(&again).unwrap(), WHOLE);
        assert_eq!(beside(&again), Vec::<String>::new());
    }

    #[test]
    fn a_rebuilt_host_of_another_length_gets_a_copy_of_its_own_and_the_old_copy_stays() {
        let (hosts, source) = world("longer");
        let old = Launch::host_copy(&hosts, &source).unwrap();
        fs::write(&source, b"a rebuilt host program, longer than before").unwrap();

        let new = Launch::host_copy(&hosts, &source).unwrap();

        assert_ne!(new, old);
        assert_eq!(
            fs::read(&new).unwrap(),
            b"a rebuilt host program, longer than before"
        );
        assert_eq!(fs::read(&old).unwrap(), WHOLE);
        assert_eq!(beside(&new), Vec::<String>::new());
    }

    #[test]
    fn a_rebuilt_host_of_the_same_length_and_a_new_time_gets_a_copy_of_its_own() {
        let (hosts, source) = world("same-length");
        touch(&source, at(2_000_000));
        let old = Launch::host_copy(&hosts, &source).unwrap();
        fs::write(&source, b"the whole HOST program").unwrap();
        touch(&source, at(3_000_000));

        let new = Launch::host_copy(&hosts, &source).unwrap();

        assert_ne!(new, old);
        assert_eq!(fs::read(&new).unwrap(), b"the whole HOST program");
        assert_eq!(fs::read(&old).unwrap(), WHOLE);
    }

    #[test]
    fn a_copy_that_cannot_be_replaced_fails_the_start_with_words_that_name_it() {
        let (hosts, source) = world("in-the-way");
        let copy = Launch::host_copy(&hosts, &source).unwrap();
        fs::remove_file(&copy).unwrap();
        fs::create_dir_all(copy.join("in-the-way")).unwrap();

        let said = Launch::host_copy(&hosts, &source).unwrap_err().to_string();

        assert!(said.contains(&copy.display().to_string()), "{said}");
        assert_eq!(beside(&copy), Vec::<String>::new());
    }

    fn folders(hosts: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(hosts)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn old_folder(hosts: &Path, name: &str) -> PathBuf {
        let folder = hosts.join(name);
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join(host_exe_name());
        fs::write(&program, b"an old host program").unwrap();
        program
    }

    #[test]
    fn a_sweep_leaves_only_the_copy_of_the_host_as_it_is_now() {
        let (hosts, source) = world("sweep-old");
        fs::write(&source, b"a build of another length").unwrap();
        Launch::host_copy(&hosts, &source).unwrap();
        fs::write(&source, WHOLE).unwrap();
        touch(&source, at(2_000_000));
        Launch::host_copy(&hosts, &source).unwrap();
        touch(&source, at(3_000_000));
        let now = Launch::host_copy(&hosts, &source).unwrap();
        old_folder(&hosts, "0.1.0");
        println!("before: {:#?}", folders(&hosts));
        assert_eq!(folders(&hosts).len(), 4);

        let gone = Launch::sweep_copies(&hosts, &source);

        println!("after: {:#?}", folders(&hosts));
        assert_eq!(gone, 3);
        assert_eq!(folders(&hosts).len(), 1);
        assert_eq!(fs::read(&now).unwrap(), WHOLE);
        assert_eq!(beside(&now), Vec::<String>::new());
    }

    #[test]
    fn a_sweep_before_the_first_copy_of_an_update_takes_every_old_folder() {
        let (hosts, source) = world("sweep-update");
        old_folder(&hosts, "0.1.0");
        old_folder(&hosts, "0.1.0-19-1");

        assert_eq!(Launch::sweep_copies(&hosts, &source), 2);

        assert_eq!(folders(&hosts), Vec::<String>::new());
        let copy = Launch::host_copy(&hosts, &source).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), WHOLE);
    }

    #[test]
    fn a_sweep_takes_nothing_when_the_host_is_missing() {
        let (hosts, source) = world("sweep-missing");
        let copy = Launch::host_copy(&hosts, &source).unwrap();
        let old = old_folder(&hosts, "0.1.0");
        fs::remove_file(&source).unwrap();

        assert_eq!(Launch::sweep_copies(&hosts, &source), 0);

        assert!(copy.is_file());
        assert!(old.is_file());
    }

    #[test]
    fn a_sweep_leaves_files_that_lie_beside_the_folders() {
        let (hosts, source) = world("sweep-file");
        old_folder(&hosts, "0.1.0");
        fs::write(hosts.join("a-file"), b"kept").unwrap();

        assert_eq!(Launch::sweep_copies(&hosts, &source), 1);

        assert_eq!(folders(&hosts), ["a-file"]);
    }

    #[test]
    fn a_sweep_takes_only_the_cut_off_copy_out_of_the_hosts_own_folder() {
        let (hosts, source) = world("sweep-part");
        let copy = Launch::host_copy(&hosts, &source).unwrap();
        let part = copy.with_file_name(format!("{}.7-8.part", host_exe_name()));
        fs::write(&part, &WHOLE[..9]).unwrap();

        assert_eq!(Launch::sweep_copies(&hosts, &source), 0);

        assert!(!part.exists());
        assert_eq!(fs::read(&copy).unwrap(), WHOLE);
    }

    fn sweep_past_a_held_copy(hosts: &Path, source: &Path, held: &Path) {
        old_folder(hosts, "0.0.9");
        old_folder(hosts, "0.2.0");

        assert_eq!(Launch::sweep_copies(hosts, source), 2);

        assert_eq!(folders(hosts), ["0.1.0"]);
        assert_eq!(fs::read(held).unwrap(), b"an old host program");
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_that_cannot_be_deleted_stays_and_the_other_old_ones_go() {
        use std::os::unix::fs::PermissionsExt;
        let (hosts, source) = world("sweep-held");
        let held = old_folder(&hosts, "0.1.0");
        let folder = held.parent().unwrap();
        fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
        let runs_as_root = fs::write(folder.join("probe"), b"").is_ok();
        if !runs_as_root {
            sweep_past_a_held_copy(&hosts, &source, &held);
        }
        fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_copy_that_cannot_be_deleted_stays_and_the_other_old_ones_go() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let (hosts, source) = world("sweep-held");
        let held = old_folder(&hosts, "0.1.0");
        let _open = fs::File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&held)
            .unwrap();
        sweep_past_a_held_copy(&hosts, &source, &held);
    }

    #[cfg(not(windows))]
    #[test]
    fn a_start_off_windows_deletes_nothing_in_the_hosts_folder() {
        let (hosts, source) = world("sweep-off-windows");
        let old = old_folder(&hosts, "0.1.0");
        let state = StateDir::new(hosts.parent().unwrap().to_path_buf());

        let gone = Launch::new(&state).with_host(source).sweep_host_copies();

        assert_eq!(gone, 0);
        assert!(old.is_file());
    }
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
        assert!(
            handoff.contains(r#"["DISABLE_TELEMETRY","1"]"#),
            "{handoff}"
        );
        assert!(
            !handoff.contains("\"HOME\""),
            "an unset name travels: {handoff}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_host_started_directly_has_telemetry_off() {
        let (root, state, host) = world("direct");
        let seen = root.join("env");
        std::fs::write(&host, format!("#!/bin/sh\nenv > '{}'\n", seen.display())).unwrap();
        let job = Job {
            job: "chat",
            ticket: "",
            pr: "",
        };

        let result = Launch::new(&state)
            .with_host(host)
            .with_launchctl(None)
            .start(
                &"chat-1".parse().unwrap(),
                &job,
                &Setup::default(),
                &["/bin/echo".to_string()],
            );

        assert!(
            matches!(result, Err(StartError::HostEndedAtOnce(_))),
            "{result:?}"
        );
        let env = std::fs::read_to_string(&seen).unwrap();
        assert!(
            env.lines().any(|line| line == "DISABLE_TELEMETRY=1"),
            "{env}"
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

    let root = prw_types::fresh_dir("prw-launch-silent");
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
