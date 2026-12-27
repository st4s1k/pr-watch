use std::fs;
use std::sync::mpsc::{sync_channel, TryRecvError};
use std::sync::Arc;

use prw_answers::uninstall::UninstallAsk;
use prw_core::log::{Logs, ACTIONS, DASHBOARD};
use prw_store::applock::AppLock;
use prw_types::fresh_dir;
use prw_types::leave::Leave;
use prw_types::statedir::StateDir;

use crate::cards::tests::{EnvGuard, FakeParts};
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

use super::InstallPress;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn in_app_purge_uninstall_stops_runtime_silences_logs_and_does_not_auto_quit() {
    let dir = fresh_dir("prw-installpress-purge");
    let _home = EnvGuard::set("HOME", &dir);
    let _claude = EnvGuard::set("CLAUDE_CONFIG_DIR", &dir.join(".claude"));
    fs::create_dir_all(dir.join(".claude")).unwrap();
    let state_dir = StateDir::new(dir.join(".pr-watch"));
    fs::create_dir_all(&*state_dir).unwrap();
    fs::write(state_dir.config(), "{}").unwrap();
    Logs::new(&state_dir).line(ACTIONS, "before uninstall");
    assert!(state_dir.log(ACTIONS).is_file());

    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let (quit_tx, quit_rx) = sync_channel::<Leave>(1);
    let runtime = AppRuntime::start(state_dir.clone(), parts, lock, None, Some(quit_tx))
        .await
        .unwrap();

    let removed = InstallPress::uninstall_typed(
        Arc::clone(&runtime),
        &UninstallAsk {
            keep: false,
            in_app: true,
        },
    )
    .await
    .expect("in-app purge uninstall succeeds");

    assert!(removed.left.is_empty(), "{:?}", removed.left);
    assert!(
        !state_dir.exists(),
        "state dir must stay purged after uninstall"
    );

    runtime.shutdown("window close").await;
    Logs::new(&state_dir).line(DASHBOARD, "Quit: app stopped");
    assert!(
        !state_dir.log(ACTIONS).exists(),
        "actions.log must not be recreated after purge"
    );
    assert!(
        !state_dir.db().exists(),
        "pr-watch.db must not be recreated after purge"
    );
    assert_eq!(
        quit_rx.try_recv(),
        Err(TryRecvError::Empty),
        "in-app uninstall must not auto-quit before the user closes the dialog"
    );
    let _ = fs::remove_dir_all(&dir);
}
