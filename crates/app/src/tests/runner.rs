use super::*;

fn raw(words: &[&str]) -> Vec<String> {
    words.iter().map(std::string::ToString::to_string).collect()
}

#[test]
fn window_icon_writes_icns_ico_and_png_files() {
    let folder = std::env::temp_dir().join(format!("prw-window-icon-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();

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
    let folder = std::env::temp_dir().join(format!("prw-second-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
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
