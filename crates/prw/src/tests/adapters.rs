use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;

#[test]
fn github_and_git_are_retried_until_found_and_then_cached() {
    let dir = std::env::temp_dir().join(format!("prw-adapters-retry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    for tool in ["gh", "git"] {
        let script = bin.join(tool);
        std::fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths = vec![bin];
    paths.extend(std::env::split_paths(&old_path));
    std::env::set_var("PATH", std::env::join_paths(paths).unwrap());

    let gh_ready = Arc::new(AtomicBool::new(false));
    let gh_calls = Arc::new(AtomicUsize::new(0));
    let git_ready = Arc::new(AtomicBool::new(false));
    let git_calls = Arc::new(AtomicUsize::new(0));

    let gh_ready_in = Arc::clone(&gh_ready);
    let gh_calls_in = Arc::clone(&gh_calls);
    let git_ready_in = Arc::clone(&git_ready);
    let git_calls_in = Arc::clone(&git_calls);

    let adapters = Adapters::with_finders(
        &StateDir::new(&dir),
        Box::new(move || {
            gh_calls_in.fetch_add(1, Ordering::SeqCst);
            if gh_ready_in.load(Ordering::SeqCst) {
                GhCli::find()
            } else {
                Err(HostError::NoProgram)
            }
        }),
        Box::new(move || {
            git_calls_in.fetch_add(1, Ordering::SeqCst);
            if git_ready_in.load(Ordering::SeqCst) {
                GitCli::find()
            } else {
                Err(GitError::NoGit)
            }
        }),
    );

    assert!(adapters.account().is_none());
    assert!(adapters.reads_or().is_err());
    assert!(adapters.watcher_account().is_none());
    assert!(adapters.git().is_none());
    assert!(adapters.git_or().is_err());

    gh_ready.store(true, Ordering::SeqCst);
    git_ready.store(true, Ordering::SeqCst);

    assert!(adapters.account().is_some());
    assert!(adapters.reads().is_some());
    assert!(adapters.writes().is_some());
    assert!(adapters.branches().is_some());
    assert!(adapters.watcher_account().is_some());
    let found_gh_calls = gh_calls.load(Ordering::SeqCst);
    assert!(adapters.account().is_some());
    assert_eq!(gh_calls.load(Ordering::SeqCst), found_gh_calls);

    assert!(adapters.git().is_some());
    assert!(adapters.git_or().is_ok());
    let found_git_calls = git_calls.load(Ordering::SeqCst);
    assert!(adapters.git().is_some());
    assert_eq!(git_calls.load(Ordering::SeqCst), found_git_calls);

    std::env::set_var("PATH", old_path);
    let _ = std::fs::remove_dir_all(&dir);
}
