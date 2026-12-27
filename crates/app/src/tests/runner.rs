use std::cell::{Cell, RefCell};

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
    for flag in ["--help", "-h", "help", "--version", "-V", "version"] {
        assert_eq!(
            Runner::as_the_app(app_bin, raw(&[flag])),
            raw(&[flag]),
            "{flag} must not launch window"
        );
    }
    let help = Runner::run(&raw(&["--help"])).expect("help succeeds");
    assert!(help.starts_with("usage: pr-watch-app"), "{help}");
    let version = Runner::run(&raw(&["--version"])).expect("version succeeds");
    assert!(version.starts_with("pr-watch-app "), "{version}");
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

struct Relaunched {
    reply: Reply,
    opened: Vec<OpenAs>,
    looks: usize,
    paused: Duration,
}

impl Relaunched {
    fn with(
        state: &StateDir,
        old: OldApp,
        open: impl FnMut() -> Result<(), OpenError>,
        is_back: impl Fn(&[OpenAs], usize) -> Result<bool, Failure>,
    ) -> Relaunched {
        Self::among(state, old, Ok(false), open, is_back)
    }

    fn among(
        state: &StateDir,
        old: OldApp,
        other_copy: Result<bool, Failed>,
        mut open: impl FnMut() -> Result<(), OpenError>,
        is_back: impl Fn(&[OpenAs], usize) -> Result<bool, Failure>,
    ) -> Relaunched {
        let opened = RefCell::new(Vec::new());
        let looks = Cell::new(0);
        let paused = Cell::new(Duration::ZERO);
        let reply = Runner::relaunch(
            state,
            old,
            || other_copy,
            |open_as| {
                opened.borrow_mut().push(open_as);
                open()
            },
            || {
                looks.set(looks.get() + 1);
                is_back(&opened.borrow(), looks.get())
            },
            |time| paused.set(paused.get() + time),
        );
        Relaunched {
            reply,
            opened: opened.into_inner(),
            looks: looks.get(),
            paused: paused.get(),
        }
    }
}

fn kept_errors(state: &StateDir) -> Vec<prw_errors::Record> {
    let conn = Store::open_read(&state.db()).unwrap();
    prw_errors::Record::list(&conn, true).unwrap()
}

#[test]
fn a_failed_relaunch_is_in_the_dashboard_log_and_in_errors() {
    let folder = fresh_dir("prw-relaunch-failed");
    std::env::set_var("PRW_NOTIFY_LOG", folder.join("notified.log"));
    let state = StateDir::new(folder.join("state"));

    let failed = Relaunched::with(
        &state,
        OldApp::Gone,
        || Err(OpenError::OpenerFailed("/A/PR Watch.app".into())),
        |_, _| Ok(false),
    );

    assert_eq!(failed.reply.unwrap_err().code, 1);
    assert_eq!((failed.opened, failed.looks), (vec![OpenAs::SameApp], 0));
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("relaunch failed: "), "{lines:?}");
    assert!(lines[0].contains("/A/PR Watch.app"), "{lines:?}");
    let kept = kept_errors(&state);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].source, "app");
    assert!(kept[0].message.contains("relaunch failed"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_relaunch_beside_the_old_app_says_so_in_the_dashboard_log() {
    let folder = fresh_dir("prw-relaunch-beside");
    let state = StateDir::new(folder.join("state"));

    let beside = Relaunched::with(&state, OldApp::StillRunning, || Ok(()), |_, _| Ok(false));

    assert_eq!(beside.reply, Ok(String::new()));
    assert_eq!(
        (beside.opened, beside.looks),
        (vec![OpenAs::NewInstance], 0)
    );
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("still running"), "{lines:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_relaunch_ends_with_the_first_look_that_finds_the_app_back() {
    let folder = fresh_dir("prw-relaunch-back");
    let state = StateDir::new(folder.join("state"));

    let back = Relaunched::with(&state, OldApp::Gone, || Ok(()), |_, look| Ok(look == 3));

    assert_eq!(back.reply, Ok(String::new()));
    assert_eq!((back.opened, back.looks), (vec![OpenAs::SameApp], 3));
    assert_eq!(back.paused, Duration::from_millis(400));
    assert_eq!(dashboard_lines(&state), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_app_that_did_not_come_back_opens_once_more_as_a_new_instance() {
    let folder = fresh_dir("prw-relaunch-again");
    let state = StateDir::new(folder.join("state"));

    let again = Relaunched::with(
        &state,
        OldApp::Gone,
        || Ok(()),
        |opened, _| Ok(opened.contains(&OpenAs::NewInstance)),
    );

    assert_eq!(again.reply, Ok(String::new()));
    assert_eq!(again.opened, [OpenAs::SameApp, OpenAs::NewInstance]);
    assert_eq!(again.paused, Duration::from_secs(30));
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].ends_with("relaunch: PR Watch did not come back, it opens as a new instance"),
        "{lines:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_app_that_never_comes_back_is_an_error_in_the_log_and_in_errors() {
    let folder = fresh_dir("prw-relaunch-never");
    std::env::set_var("PRW_NOTIFY_LOG", folder.join("notified.log"));
    let state = StateDir::new(folder.join("state"));

    let never = Relaunched::with(&state, OldApp::Gone, || Ok(()), |_, _| Ok(false));

    let said = "PR Watch did not come back, not even as a new instance";
    assert_eq!(never.reply, Err(refused(said)));
    assert_eq!(never.opened, [OpenAs::SameApp, OpenAs::NewInstance]);
    assert_eq!(never.paused, Duration::from_secs(60));
    let failed = format!("relaunch failed: {said}");
    let lines = dashboard_lines(&state);
    assert_eq!(
        lines.iter().filter(|line| line.ends_with(&failed)).count(),
        1,
        "{lines:?}"
    );
    let kept = kept_errors(&state);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].message, failed);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_copy_beside_another_opens_at_once_and_only_as_a_new_instance() {
    let folder = fresh_dir("prw-relaunch-two-copies");
    let state = StateDir::new(folder.join("state"));

    let second = Relaunched::among(
        &state,
        OldApp::Gone,
        Ok(true),
        || Ok(()),
        |opened, _| Ok(opened.contains(&OpenAs::NewInstance)),
    );

    assert_eq!(second.reply, Ok(String::new()));
    assert_eq!(second.opened, [OpenAs::NewInstance]);
    assert_eq!(second.paused, Duration::ZERO);
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("another copy"), "{lines:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_copy_that_is_back_already_is_not_opened_again() {
    let folder = fresh_dir("prw-relaunch-already-back");
    let state = StateDir::new(folder.join("state"));

    let back = Relaunched::among(&state, OldApp::Gone, Ok(true), || Ok(()), |_, _| Ok(true));

    assert_eq!(back.reply, Ok(String::new()));
    assert_eq!(back.opened, []);
    assert_eq!(dashboard_lines(&state), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_copy_beside_another_that_never_comes_back_is_an_error_after_one_wait() {
    let folder = fresh_dir("prw-relaunch-two-copies-never");
    std::env::set_var("PRW_NOTIFY_LOG", folder.join("notified.log"));
    let state = StateDir::new(folder.join("state"));

    let never = Relaunched::among(&state, OldApp::Gone, Ok(true), || Ok(()), |_, _| Ok(false));

    let said = "PR Watch did not come back, not even as a new instance";
    assert_eq!(never.reply, Err(refused(said)));
    assert_eq!(never.opened, [OpenAs::NewInstance]);
    assert_eq!(never.paused, Duration::from_secs(30));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_unread_process_list_wakes_no_other_copy_and_the_log_says_why() {
    let folder = fresh_dir("prw-relaunch-unread-processes");
    let state = StateDir::new(folder.join("state"));

    let unsure = Relaunched::among(
        &state,
        OldApp::Gone,
        Err(Failed::Said("ps broke".into())),
        || Ok(()),
        |opened, _| Ok(opened.contains(&OpenAs::NewInstance)),
    );

    assert_eq!(unsure.reply, Ok(String::new()));
    assert_eq!(unsure.opened, [OpenAs::NewInstance]);
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("ps broke"), "{lines:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

fn unread() -> Result<bool, Failure> {
    Err(usage("app lock open failed: it is gone"))
}

#[test]
fn a_look_that_cannot_read_the_lock_does_not_end_the_wait_for_the_app() {
    let folder = fresh_dir("prw-relaunch-unread-look");
    let state = StateDir::new(folder.join("state"));

    let back = Relaunched::with(
        &state,
        OldApp::Gone,
        || Ok(()),
        |_, look| if look < 3 { unread() } else { Ok(true) },
    );

    assert_eq!(back.reply, Ok(String::new()));
    assert_eq!((back.opened, back.looks), (vec![OpenAs::SameApp], 3));
    assert_eq!(dashboard_lines(&state), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_app_that_was_seen_not_running_opens_again_also_when_later_looks_cannot_read_the_lock() {
    let folder = fresh_dir("prw-relaunch-unread-later");
    let state = StateDir::new(folder.join("state"));

    let again = Relaunched::with(
        &state,
        OldApp::Gone,
        || Ok(()),
        |opened, look| {
            if opened.contains(&OpenAs::NewInstance) {
                Ok(true)
            } else if look == 1 {
                Ok(false)
            } else {
                unread()
            }
        },
    );

    assert_eq!(again.reply, Ok(String::new()));
    assert_eq!(again.opened, [OpenAs::SameApp, OpenAs::NewInstance]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_lock_that_is_never_read_beside_another_copy_wakes_no_other_copy_and_is_an_error() {
    let folder = fresh_dir("prw-relaunch-two-copies-unread");
    std::env::set_var("PRW_NOTIFY_LOG", folder.join("notified.log"));
    let state = StateDir::new(folder.join("state"));

    let unsure = Relaunched::among(&state, OldApp::Gone, Ok(true), || Ok(()), |_, _| unread());

    let said = "cannot tell whether PR Watch came back: app lock open failed: it is gone";
    assert_eq!(unsure.reply, Err(refused(said)));
    assert_eq!(unsure.opened, [OpenAs::NewInstance]);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_lock_that_is_never_read_opens_no_second_app_and_is_an_error_with_its_reason() {
    let folder = fresh_dir("prw-relaunch-unread");
    std::env::set_var("PRW_NOTIFY_LOG", folder.join("notified.log"));
    let state = StateDir::new(folder.join("state"));

    let unsure = Relaunched::with(&state, OldApp::Gone, || Ok(()), |_, _| unread());

    let said = "cannot tell whether PR Watch came back: app lock open failed: it is gone";
    assert_eq!(unsure.reply, Err(refused(said)));
    assert_eq!(unsure.opened, [OpenAs::SameApp]);
    assert_eq!(unsure.paused, Duration::from_secs(30));
    let failed = format!("relaunch failed: {said}");
    let lines = dashboard_lines(&state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with(&failed), "{lines:?}");
    let kept = kept_errors(&state);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].message, failed);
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

    let answer = Runner::or_refuse(Err::<(), _>(newer()), Runner::no_database, |refusal| {
        shown.push(refusal);
        Ok(())
    });

    assert_eq!(answer, Err(newer()));
    assert_eq!(shown, [Refusal::no_database(&newer().line)]);
}

#[test]
fn a_refusal_that_cannot_open_still_answers_the_failure_of_the_start() {
    let answer = Runner::or_refuse(Err::<(), _>(newer()), Runner::no_database, |_| {
        Err(eframe::Error::AppCreation("no screen".into()))
    });

    assert_eq!(answer, Err(newer()));
}

#[test]
fn a_start_that_works_opens_no_refusal() {
    let mut shown = 0;

    let answer = Runner::or_refuse(Ok(7), Runner::no_database, |_| {
        shown += 1;
        Ok(())
    });

    assert_eq!((answer, shown), (Ok(7), 0));
}

fn another_file() -> StateDirError {
    StateDirError::NotAConfigFile("/x/my.json".into())
}

fn another_file_answer() -> Failure {
    usage("PR_WATCH_CONFIG must name a config.json file by its full path: /x/my.json")
}

#[test]
fn a_start_with_no_settings_folder_shows_the_value_once_and_answers_the_failure() {
    let mut shown = Vec::new();

    let answer = Runner::state_dir_for_window(Err(another_file()), |refusal| {
        shown.push(refusal);
        Ok(())
    });

    assert_eq!(answer, Err(another_file_answer()));
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(shown[0].title, "PR Watch cannot find its settings");
    assert!(shown[0].text.contains("/x/my.json"), "{shown:?}");
}

#[test]
fn a_relaunch_with_no_settings_folder_shows_the_reason_once_and_opens_no_app() {
    let mut shown = 0;
    let mut opened = 0;

    let answer = Runner::state_dir_for_window(Err(another_file()), |_| {
        shown += 1;
        Ok(())
    })
    .and_then(|state_dir| {
        let open = |_| {
            opened += 1;
            Ok(())
        };
        Runner::relaunch(
            &state_dir,
            OldApp::Gone,
            || Ok(false),
            open,
            || Ok(true),
            |_| (),
        )
    });

    assert_eq!(answer, Err(another_file_answer()));
    assert_eq!((shown, opened), (1, 0));
}

#[test]
fn a_settings_refusal_that_cannot_open_still_answers_the_folders_failure() {
    let answer = Runner::state_dir_for_window(Err(another_file()), |_| {
        Err(eframe::Error::AppCreation("no screen".into()))
    });

    assert_eq!(answer, Err(another_file_answer()));
}

#[test]
fn a_settings_folder_that_is_found_shows_nothing() {
    let mut shown = 0;

    let answer = Runner::state_dir_for_window(Ok(StateDir::new("/srv/second")), |_| {
        shown += 1;
        Ok(())
    });

    assert_eq!((answer, shown), (Ok(StateDir::new("/srv/second")), 0));
}
