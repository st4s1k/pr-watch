use super::*;
use crate::parts::AppParts;
use prw_core::process;
use prw_store::applock::AppLock;
use prw_store::store::Store;
use serde_json::json;
use testkit::Sandbox;

fn runtime_world() -> (AppAround, StateDir, Sandbox) {
    let s = Sandbox::answering(&json!([]));
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let tokio = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
    );
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let around = AppAround::new(
        state_dir.clone(),
        &s.root().join("pr-watch-app"),
        None,
        tokio,
        runtime,
    );
    (around, state_dir, s)
}

#[test]
fn stop_everything_shuts_down_runtime_and_releases_lock() {
    let (around, state_dir, _s) = runtime_world();
    assert!(AppLock::is_running(&state_dir).unwrap());
    let said = around.stop_everything("tray menu").recv().unwrap();
    assert_eq!(said, "app stopped");
    assert!(!AppLock::is_running(&state_dir).unwrap());
}

#[test]
fn what_opens_after_a_stop_is_not_refused_when_a_check_was_ended() {
    let (around, _state_dir, _s) = runtime_world();
    let (tell, refused) = sync_channel(1);
    process::halt(true);
    around
        .stop_then("switch to PR Watch Plus", move |_| {
            tell.send(process::is_halted()).unwrap();
        })
        .recv()
        .unwrap();
    assert!(!refused.recv().unwrap());
}

#[test]
fn leaving_releases_lock_and_relaunches_swapped_bundle() {
    let s = Sandbox::answering(&json!([]));
    let open_log = s.root().join("open-calls.log");
    std::env::set_var("PRW_OPEN_LOG", &open_log);
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let tokio = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
    );
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let bundle = s.root().join("PR Watch.app");
    let around = AppAround::new(
        state_dir.clone(),
        &bundle.join("Contents/MacOS/PR Watch"),
        Some(&bundle),
        tokio,
        runtime,
    );
    around.leaving(false, "update swap").recv().unwrap();
    assert!(!AppLock::is_running(&state_dir).unwrap());
    let logged = std::fs::read_to_string(&open_log).unwrap();
    assert!(logged.contains("PR Watch.app"), "{logged}");
    assert!(logged.contains("hidden"), "{logged}");
    let dashboard = std::fs::read_to_string(state_dir.log("dashboard")).unwrap();
    assert!(
        dashboard.contains("Quit: app stopped (update swap)"),
        "{dashboard}"
    );
}

#[test]
fn a_failure_of_the_apps_own_is_kept_in_errors_as_reported_by_pr_watch() {
    let (around, state_dir, s) = runtime_world();
    std::env::set_var("PRW_NOTIFY_LOG", s.root().join("notified.log"));
    around.report("Open at Login could not be turned on", "no bundle");
    let conn = Store::open_read(&state_dir.db()).unwrap();
    let kept = prw_errors::Record::list(&conn, true).unwrap();
    drop(conn);
    around.stop_everything("tray menu").recv().unwrap();
    let one = kept
        .iter()
        .find(|one| one.message == "Open at Login could not be turned on")
        .expect("the error is kept");
    assert_eq!(one.reporter, "PR Watch");
    assert_eq!(one.detail.as_deref(), Some("no bundle"));
}

#[test]
fn stop_everything_logs_reason_and_second_shutdown_does_not_log_twice() {
    let (around, state_dir, _s) = runtime_world();
    prw_core::log::Logs::new(&state_dir).init();
    around.stop_everything("cmd-q / macos").recv().unwrap();
    around
        .tokio
        .block_on(around.runtime.shutdown("window close"));
    let dashboard = std::fs::read_to_string(state_dir.log("dashboard")).unwrap();
    assert!(
        dashboard.contains("Quit: app stopped (cmd-q / macos)"),
        "{dashboard}"
    );
    let actions = std::fs::read_to_string(state_dir.log("actions")).unwrap();
    let stopped_lines: Vec<&str> = actions
        .lines()
        .filter(|line| line.contains("app: stopped"))
        .collect();
    assert_eq!(stopped_lines.len(), 1, "{actions}");
    assert!(
        stopped_lines[0].contains("app: stopped (cmd-q / macos)"),
        "{actions}"
    );
}

#[test]
fn leaving_to_releases_lock_and_launches_target_bundle() {
    let s = Sandbox::answering(&json!([]));
    let open_log = s.root().join("open-calls.log");
    std::env::set_var("PRW_OPEN_LOG", &open_log);
    let state_dir = StateDir::new(s.state());
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let tokio = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap(),
    );
    let parts = AppParts::new(&state_dir);
    let runtime = tokio
        .block_on(AppRuntime::start(
            state_dir.clone(),
            parts,
            lock,
            None,
            None,
        ))
        .unwrap();
    let current_bundle = s.root().join("PR Watch.app");
    let plus_bundle = s.root().join("PR Watch Plus.app");
    let around = AppAround::new(
        state_dir.clone(),
        &current_bundle.join("Contents/MacOS/PR Watch"),
        Some(&current_bundle),
        tokio,
        runtime,
    );
    around
        .leaving_to(&plus_bundle, true, "switch to PR Watch Plus")
        .recv()
        .unwrap();
    assert!(!AppLock::is_running(&state_dir).unwrap());
    let logged = std::fs::read_to_string(&open_log).unwrap();
    assert!(logged.contains("PR Watch Plus.app"), "{logged}");
    assert!(logged.contains("shown"), "{logged}");
    let dashboard = std::fs::read_to_string(state_dir.log("dashboard")).unwrap();
    assert!(
        dashboard.contains("Quit: app stopped (switch to PR Watch Plus)"),
        "{dashboard}"
    );
}

#[test]
fn the_app_stays_after_an_uninstall_only_while_the_default_folder_holds_another_copy() {
    let (around, _state_dir, s) = runtime_world();
    let first = StateDir::new(s.home().join(StateDir::FOLDER));
    std::fs::create_dir_all(&first).unwrap();
    assert_eq!(around.app_after_uninstall(), AppFate::Goes);

    std::fs::write(first.config(), "{}").unwrap();

    assert_eq!(around.app_after_uninstall(), AppFate::Stays);
    around.stop_everything("tray menu").recv().unwrap();
}

#[test]
fn a_test_run_never_has_the_real_home_as_its_home() {
    testkit::RealHome::refuse_as_home();
}
