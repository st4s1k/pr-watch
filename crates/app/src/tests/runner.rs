use super::*;
use prw_types::fresh_dir;

fn raw(words: &[&str]) -> Vec<String> {
    words.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn window_icon_writes_icns_ico_and_png_files() {
    let folder = fresh_dir("prw-window-icon");

    let icns = folder.join("AppIcon.icns");
    let ico = folder.join("AppIcon.ico");
    let png = folder.join("icon.png");

    assert_eq!(
        Runner::icon(icns.to_str().unwrap(), None),
        Ok(String::new())
    );
    assert_eq!(Runner::icon(ico.to_str().unwrap(), None), Ok(String::new()));
    assert_eq!(
        Runner::icon(png.to_str().unwrap(), Some(256)),
        Ok(String::new())
    );

    assert!(std::fs::read(&icns).unwrap().starts_with(b"icns"));
    assert!(std::fs::read(&ico).unwrap().starts_with(&[0, 0, 1, 0]));
    assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));

    let bad = folder.join("icon.txt");
    let err = Runner::icon(bad.to_str().unwrap(), None).unwrap_err();
    assert_eq!(err.code, 2);

    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_apps_own_program_starts_the_window_as_the_app() {
    for program_path in [
        "/Applications/PR Watch.app/Contents/MacOS/PR Watch",
        "/Users/me/target/release/pr-watch-app",
        "/Users/me/target/release/pr-watch-app.exe",
        "/Program Files/PR Watch/PR Watch.exe",
    ] {
        let program = Some(std::ffi::OsStr::new(program_path));
        assert_eq!(
            Runner::as_the_app(program, raw(&[])),
            raw(&["window", "--app"])
        );
        assert_eq!(
            Runner::as_the_app(program, raw(&["-psn_0_123", "--relaunched", "hidden"])),
            raw(&["window", "--app", "--relaunched", "hidden"])
        );
    }
}

#[test]
fn the_apps_own_program_still_runs_a_word_it_is_given_and_other_bins_stay_unchanged() {
    let program = Some(std::ffi::OsStr::new(
        "/x/PR Watch.app/Contents/MacOS/PR Watch",
    ));
    let notify = raw(&["window", "notify", "{}"]);
    assert_eq!(Runner::as_the_app(program, notify.clone()), notify);
    let credential = raw(&["git-credential", "get"]);
    assert_eq!(Runner::as_the_app(program, credential.clone()), credential);
    let app_bin = Some(std::ffi::OsStr::new(
        "/Users/me/target/release/pr-watch-app",
    ));
    assert_eq!(Runner::as_the_app(app_bin, credential.clone()), credential);
    let cli = Some(std::ffi::OsStr::new("/usr/local/bin/ticket-workflow"));
    assert_eq!(Runner::as_the_app(cli, raw(&[])), raw(&[]));
    assert_eq!(Runner::as_the_app(cli, raw(&["window"])), raw(&["window"]));
}

#[test]
fn recognizes_pr_watch_plus() {
    let plus_bin = Some(std::ffi::OsStr::new(
        "/Applications/PR Watch Plus.app/Contents/MacOS/PR Watch Plus",
    ));
    if cfg!(feature = "plus") {
        assert_eq!(
            Runner::as_the_app(plus_bin, raw(&[])),
            raw(&["window", "--app"])
        );
    } else {
        assert_eq!(Runner::as_the_app(plus_bin, raw(&[])), raw(&[]));
    }
}

#[test]
fn a_second_start_leaves_a_database_of_another_schema_as_it_is() {
    let folder = fresh_dir("prw-second-start");
    let state = StateDir::new(&folder);
    drop(rusqlite::Connection::open(state.db()).unwrap());

    let asked = Runner::enqueue_show_window(&state);

    let raw = rusqlite::Connection::open(state.db()).unwrap();
    let version: u32 = raw
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert!(asked.is_err(), "a second start asked on another schema");
    assert_eq!(version, 0, "a second start moved the schema");
    drop(raw);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn tool_bin_uses_exe_suffix_for_refusal_check() {
    let folder = std::env::temp_dir().join(format!("prw-tool-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("bin")).unwrap();
    std::fs::write(folder.join("bin/pr-watch.exe"), "").unwrap();
    std::fs::write(folder.join("bin/ticket-workflow.exe"), "").unwrap();

    assert_eq!(
        Refusal::of(
            &folder,
            &Runner::tool_bin(&folder, "pr-watch", ".exe"),
            &Runner::tool_bin(&folder, "ticket-workflow", ".exe"),
        ),
        None
    );
    assert!(Refusal::of(
        &folder,
        &Runner::tool_bin(&folder, "pr-watch", ""),
        &Runner::tool_bin(&folder, "ticket-workflow", ""),
    )
    .is_some());

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn relaunched_hidden_exits_quietly_when_app_lock_is_already_held() {
    let folder = std::env::temp_dir().join(format!("prw-relaunched-hidden-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let state = StateDir::new(&folder);
    let held = AppLock::acquire(&state, false)
        .unwrap()
        .expect("first lock");

    let second = Runner::acquire_lock(
        &state,
        Some(window::Window::Hidden),
        Duration::from_millis(100),
    )
    .unwrap();
    assert!(second.is_none());
    assert!(!state.db().exists());

    drop(held);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn relaunched_shown_says_so_when_the_app_lock_stays_held_after_the_wait() {
    let folder = std::env::temp_dir().join(format!("prw-relaunched-shown-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let state = StateDir::new(&folder);
    let held = AppLock::acquire(&state, false)
        .unwrap()
        .expect("first lock");

    let second = Runner::acquire_lock(
        &state,
        Some(window::Window::Shown),
        Duration::from_millis(100),
    );

    assert!(second.is_err());
    drop(held);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn relaunched_hidden_gets_an_app_lock_freed_during_its_wait() {
    let folder = std::env::temp_dir().join(format!("prw-relaunched-wait-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let state = StateDir::new(&folder);
    let held = AppLock::acquire(&state, false)
        .unwrap()
        .expect("first lock");
    let (got, getting) = sync_channel(1);
    let waiting = state.clone();
    std::thread::spawn(move || {
        let lock = Runner::acquire_lock(
            &waiting,
            Some(window::Window::Hidden),
            Duration::from_secs(30),
        );
        let _ = got.send(lock.map(|lock| lock.is_some()));
    });

    assert!(
        getting.recv_timeout(Duration::from_millis(300)).is_err(),
        "it did not wait"
    );
    drop(held);

    let lock = getting.recv_timeout(Duration::from_secs(30)).unwrap();
    assert!(lock.unwrap(), "the freed lock was not taken");
    let _ = std::fs::remove_dir_all(&folder);
}

fn dashboard_lines(state: &StateDir) -> Vec<String> {
    std::fs::read_to_string(state.log("dashboard"))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

#[test]
fn a_failed_relaunch_is_in_the_dashboard_log_and_in_errors() {
    let folder = fresh_dir("prw-relaunch-failed");
    std::env::set_var("PRW_NOTIFY_LOG", folder.join("notified.log"));
    let state = StateDir::new(folder.join("state"));

    let reply = Runner::relaunch(&state, OldApp::Gone, |_| {
        Err(OpenError::OpenerFailed("/A/PR Watch.app".into()))
    });

    assert_eq!(reply.unwrap_err().code, 1);
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("relaunch failed: "), "{lines:?}");
    assert!(lines[0].contains("/A/PR Watch.app"), "{lines:?}");
    let conn = Store::open_read(&state.db()).unwrap();
    let kept = prw_errors::Record::list(&conn, true).unwrap();
    drop(conn);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].source, "app");
    assert!(kept[0].message.contains("relaunch failed"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_relaunch_beside_the_old_app_says_so_in_the_dashboard_log() {
    let folder = fresh_dir("prw-relaunch-beside");
    let state = StateDir::new(folder.join("state"));

    let gone = Runner::relaunch(&state, OldApp::Gone, |_| Ok(()));
    assert_eq!(gone, Ok(String::new()));
    assert_eq!(dashboard_lines(&state), Vec::<String>::new());

    let mut opened_beside = None;
    let beside = Runner::relaunch(&state, OldApp::StillRunning, |old| {
        opened_beside = Some(old);
        Ok(())
    });
    assert_eq!(beside, Ok(String::new()));
    assert_eq!(opened_beside, Some(OldApp::StillRunning));
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("still running"), "{lines:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

fn newer() -> Failure {
    usage(
        "/x/pr-watch.db is from a newer PR Watch (schema 30, this build knows 28): update PR Watch",
    )
}

#[test]
fn a_start_that_fails_opens_the_refusal_once_with_the_reason_and_answers_the_failure() {
    let mut shown = Vec::new();

    let answer = Runner::or_refuse(Err::<(), _>(newer()), |refusal| {
        shown.push(refusal);
        Ok(())
    });

    assert_eq!(answer, Err(newer()));
    assert_eq!(shown, [Refusal::no_database(&newer().line)]);
}

#[test]
fn a_refusal_that_cannot_open_still_answers_the_failure_of_the_start() {
    let answer = Runner::or_refuse(Err::<(), _>(newer()), |_| {
        Err(eframe::Error::AppCreation("no screen".into()))
    });

    assert_eq!(answer, Err(newer()));
}

#[test]
fn a_start_that_works_opens_no_refusal() {
    let mut shown = 0;

    let answer = Runner::or_refuse(Ok(7), |_| {
        shown += 1;
        Ok(())
    });

    assert_eq!((answer, shown), (Ok(7), 0));
}
