use super::httpsauth::HttpsAuth;
use prw_types::fresh_dir;
#[cfg(unix)]
use std::path::Path;

#[test]
fn https_authority_parses_https_urls_and_rejects_other_schemes() {
    assert_eq!(
        HttpsAuth::https_authority("https://github.com/acme/orders.git").as_deref(),
        Some("github.com")
    );
    assert_eq!(
        HttpsAuth::https_authority("https://github.com/acme/orders").as_deref(),
        Some("github.com")
    );
    assert_eq!(
        HttpsAuth::https_authority("https://GitHub.COM:443/acme/orders.git").as_deref(),
        Some("github.com")
    );
    assert_eq!(
        HttpsAuth::https_authority("https://user:pass@ghe.example.test:8443/acme/orders")
            .as_deref(),
        Some("ghe.example.test:8443")
    );
    assert_eq!(
        HttpsAuth::https_authority("https://ghe.example.test").as_deref(),
        Some("ghe.example.test")
    );
    assert_eq!(
        HttpsAuth::https_authority("http://ghe.example.test/acme/orders.git"),
        None
    );
    assert_eq!(
        HttpsAuth::https_authority("ssh://git@ghe.example.test/acme/orders.git"),
        None
    );
    assert_eq!(
        HttpsAuth::https_authority("git@ghe.example.test:acme/orders.git"),
        None
    );
    assert_eq!(HttpsAuth::https_authority("/local/path/repo"), None);
    assert_eq!(HttpsAuth::https_authority("file:///local/path/repo"), None);
    let auth = HttpsAuth::for_url_with("https://ghe.example.test/a/b.git", |_| {
        Some("tok-debug-secret".into())
    });
    let debug = format!("{auth:?}");
    assert!(!debug.contains("tok-debug-secret"), "{debug}");
}

#[test]
fn amend_with_a_message_rewords_the_commit_and_without_keeps_it() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    let dir = fresh_dir("prw-gitcli-amend");
    let git = GitCli::find().unwrap();
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    run(&["init", "--quiet"]);
    run(&["config", "user.email", "a@b.c"]);
    run(&["config", "user.name", "a"]);
    std::fs::write(dir.join("f"), "x").unwrap();
    run(&["add", "f"]);
    run(&["commit", "--quiet", "-m", "Old subject"]);
    assert_eq!(git.message(&dir, "HEAD").unwrap(), "Old subject");
    git.amend(&dir, None).unwrap();
    assert_eq!(git.message(&dir, "HEAD").unwrap(), "Old subject");
    git.amend(&dir, Some("New subject\n\nBody line".into()))
        .unwrap();
    assert_eq!(
        git.message(&dir, "HEAD").unwrap(),
        "New subject\n\nBody line"
    );
    assert_eq!(run(&["rev-list", "--count", "HEAD"]), "1");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tracked_files_ignores_inherited_git_env() {
    use crate::gitcli::GitCli;
    use prw_core::git::{Files, Git};
    let dir = fresh_dir("prw-gitcli-env");
    let git = GitCli::find().unwrap();
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    run(&["init", "--quiet"]);
    run(&["config", "user.email", "a@b.c"]);
    run(&["config", "user.name", "a"]);
    std::fs::write(dir.join("f"), "x").unwrap();
    run(&["add", "f"]);
    run(&["commit", "--quiet", "-m", "Init"]);

    let bare = fresh_dir("prw-gitcli-bare");
    git.run(&bare, &["init", "--bare", "--quiet"]).unwrap();

    std::env::set_var("GIT_DIR", &bare);
    std::env::remove_var("GIT_WORK_TREE");
    let tracked = git.files(&dir, Files::Tracked);
    let head = git.head(&dir);
    std::env::remove_var("GIT_DIR");
    let _ = std::fs::remove_dir_all(&bare);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(tracked.unwrap(), Vec::<String>::new());
    assert_eq!(head.unwrap().as_str().len(), 40);
}

#[test]
fn staged_and_unsaved_fail_outside_a_git_repo() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    let dir = fresh_dir("prw-gitcli-nogit");
    let git = GitCli::find().unwrap();
    let staged = git.staged(&dir);
    let unsaved = git.unsaved(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(staged.is_err(), "expected Err, got {staged:?}");
    assert!(unsaved.is_err(), "expected Err, got {unsaved:?}");
}

#[test]
fn clone_https_clones_a_relative_and_an_absolute_target() {
    use crate::gitcli::GitCli;
    use std::time::Duration;

    let root = std::env::temp_dir().join(format!("prw-gitcli-{}-clone", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let origin = root.join("origin");
    std::fs::create_dir_all(&origin).unwrap();
    let git = GitCli::find().unwrap();
    git.run(&origin, &["init", "--quiet"]).unwrap();
    git.run(&origin, &["config", "user.email", "a@b.c"])
        .unwrap();
    git.run(&origin, &["config", "user.name", "a"]).unwrap();
    std::fs::write(origin.join("f"), "x").unwrap();
    git.run(&origin, &["add", "f"]).unwrap();
    git.run(&origin, &["commit", "--quiet", "-m", "Init"])
        .unwrap();

    std::fs::create_dir_all(root.join("rel/sub")).unwrap();
    std::fs::create_dir_all(root.join("abs")).unwrap();

    let before = std::env::current_dir().unwrap();
    std::env::set_current_dir(&root).unwrap();
    let rel = GitCli::clone_https(
        &origin.to_string_lossy(),
        "rel/sub/orders",
        Duration::from_secs(30),
        None,
    );
    let _ = std::env::set_current_dir(&before);
    assert!(rel.is_ok(), "{rel:?}");
    assert!(root.join("rel/sub/orders/.git").is_dir());
    assert!(!root.join("rel/sub/rel").exists());

    GitCli::clone_https(
        &origin.to_string_lossy(),
        &root.join("abs/orders").to_string_lossy(),
        Duration::from_secs(30),
        None,
    )
    .unwrap();
    assert!(root.join("abs/orders/.git").is_dir());
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn git_call_span_covers_remote_only_and_hides_credentials() {
    use std::time::Duration;

    use prw_core::git::Git;
    use prw_core::spans::Spans;
    use prw_types::statedir::StateDir;

    use crate::gitcli::GitCli;

    let root = std::env::temp_dir().join(format!("prw-gitcli-{}-spans", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bin = root.join("bin");
    let work = root.join("work");
    let state = StateDir::new(root.join("state"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.logs()).unwrap();

    let fake_git = bin.join("git");
    prw_types::program_file(
        &fake_git,
        "#!/bin/sh\nfor a in \"$@\"; do\n  case \"$a\" in\n    *fail-branch*)\n      echo \"fatal: remote failed\" >&2\n      exit 1\n      ;;\n  esac\ndone\nexit 0\n",
    );

    let git = GitCli::with_program(fake_git.clone(), Duration::from_secs(10));
    let secret_url = "https://user:SECRET@example.test/acme/orders.git";
    let clone_target = root.join("cloned");

    let ((), lines) = Spans::caught(&state, || {
        git.fetch_branch(&work, "main").unwrap();
        let _ = git.remote_head(&work, "main").unwrap();
        let _ = git.head(&work);
        let _ = git.diff_paths(&work, "HEAD~1", "HEAD", &["f".into()]);
        let _ = git.fetch_branch(&work, "fail-branch");
        GitCli::clone_https_with(
            &fake_git,
            secret_url,
            &clone_target.to_string_lossy(),
            Duration::from_secs(5),
            Some(&state),
        )
        .unwrap();
    });

    let _ = std::fs::remove_dir_all(&root);

    let raw = serde_json::to_string(&lines).unwrap();
    assert!(!raw.contains("SECRET"), "{raw}");
    assert!(!raw.contains("example.test"), "{raw}");

    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(lines[0]["span"], "git.call");
    assert_eq!(lines[0]["what"], "fetch");
    assert_eq!(lines[0]["ok"], true);
    let mut keys: Vec<&str> = lines[0].keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["ms", "ok", "span", "what"]);

    assert_eq!(lines[1]["span"], "git.call");
    assert_eq!(lines[1]["what"], "ls-remote");
    assert_eq!(lines[1]["ok"], true);

    assert_eq!(lines[2]["span"], "git.call");
    assert_eq!(lines[2]["what"], "fetch");
    assert_eq!(lines[2]["ok"], false);
    assert_eq!(lines[2]["why"], "failed");

    assert_eq!(lines[3]["span"], "git.call");
    assert_eq!(lines[3]["what"], "clone");
    assert_eq!(lines[3]["ok"], true);
}

#[cfg(unix)]
#[test]
fn gitcli_read_save_and_merges_time_out_on_hanging_git() {
    use crate::gitcli::GitCli;
    use prw_core::git::{Failed, Git};
    use prw_core::GitError;
    use std::time::Duration;

    let dir = fresh_dir("prw-gitcli-timeout");
    let script = dir.join("git");
    prw_types::program_file(&script, "#!/bin/sh\nsleep 3600\n");

    let git = GitCli::with_program(script, Duration::from_millis(120));
    assert!(matches!(
        git.read(&dir, &["status"], &[]),
        Err(Failed::TimedOut)
    ));
    assert!(matches!(
        git.save(&dir, "HEAD", "f", &dir.join("out")),
        Err(Failed::TimedOut)
    ));
    let merged = git.merges(&dir, "main", "HEAD");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        matches!(merged, Err(GitError::Git(ref msg)) if msg.contains("git took too long")),
        "{merged:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_commit_stopped_at_its_limit_leaves_no_index_lock() {
    use crate::gitcli::GitCli;
    use prw_core::git::Failed;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let dir = fresh_dir("prw-gitcli-lock");
    let git = GitCli::with_program(GitCli::locate().unwrap(), Duration::from_secs(2));
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    run(&["init", "--quiet"]);
    run(&["config", "user.email", "a@b.c"]);
    run(&["config", "user.name", "a"]);
    std::fs::write(dir.join("f"), "x").unwrap();
    run(&["add", "f"]);
    run(&["commit", "--quiet", "-m", "Init"]);
    let hook = dir.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(
        &hook,
        "#!/bin/sh\ntest -f .git/index.lock && : > .git/lock-was-held\nsleep 3600\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();

    std::fs::write(dir.join("f"), "y").unwrap();
    let stopped = git.read(
        &dir,
        &[
            "-c",
            "core.hooksPath=.git/hooks",
            "commit",
            "-a",
            "--quiet",
            "-m",
            "Second",
        ],
        &[],
    );
    let held = dir.join(".git/lock-was-held").exists();
    let left = dir.join(".git/index.lock").exists();
    let next = git.run(&dir, &["add", "f"]);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(stopped, Err(Failed::TimedOut)), "{stopped:?}");
    assert!(held, "the commit was stopped before it took the lock");
    assert!(!left, "index.lock is left behind");
    assert!(next.is_ok(), "{next:?}");
}

#[test]
fn gitcli_read_returns_exit_code_one_and_five_megabytes_whole() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;

    let dir = fresh_dir("prw-gitcli-5mb");
    let git = GitCli::find().unwrap();
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    run(&["init", "--quiet"]);
    run(&["config", "user.email", "a@b.c"]);
    run(&["config", "user.name", "a"]);
    let payload = vec![b'x'; 5 * 1024 * 1024];
    std::fs::write(dir.join("big.bin"), &payload).unwrap();
    run(&["add", "big.bin"]);
    run(&["commit", "--quiet", "-m", "Big"]);

    let saved = dir.join("saved.bin");
    git.save(&dir, "HEAD", "big.bin", &saved).unwrap();
    assert_eq!(std::fs::read(&saved).unwrap().len(), payload.len());

    std::fs::write(dir.join("big.bin"), "changed").unwrap();
    let (code, _) = git.read(&dir, &["diff", "--quiet"], &[1]).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 1);
}

#[cfg(unix)]
#[test]
fn rebase_open_is_an_error_when_git_fails_and_rebasing_reads_no() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let dir = fresh_dir("prw-gitcli-open-fails");
    let script = dir.join("git");
    std::fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let git = GitCli::with_program(script, Duration::from_secs(10));
    let open = git.rebase_open(&dir);
    let rebasing = git.rebasing(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(open.is_err(), "{open:?}");
    assert!(!rebasing);
}

#[cfg(unix)]
#[test]
fn worktrees_and_rebasing_branches_are_errors_when_git_fails() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    let dir = fresh_dir("prw-gitcli-worktrees-fail");
    let script = dir.join("git");
    std::fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&script, perms).unwrap();

    let git = GitCli::with_program(script, Duration::from_secs(10));
    let listed = git.worktrees(&dir);
    let rebasing = git.rebasing_branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(listed.is_err(), "{listed:?}");
    assert!(rebasing.is_err(), "{rebasing:?}");
}

fn stack_that_clashes_at_its_top(
    name: &str,
    stack: &[&str],
) -> (crate::gitcli::GitCli, std::path::PathBuf) {
    let dir = fresh_dir(name);
    let git = crate::gitcli::GitCli::find().unwrap();
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    let commit = |text: &str| {
        std::fs::write(dir.join("order.txt"), text).unwrap();
        run(&["add", "order.txt"]);
        run(&["commit", "--quiet", "-m", text]);
    };
    run(&["init", "--quiet", "--initial-branch=main"]);
    run(&["config", "user.email", "a@b.c"]);
    run(&["config", "user.name", "a"]);
    commit("one");
    let (top, below) = stack.split_last().unwrap();
    for branch in below {
        run(&["checkout", "--quiet", "-b", branch]);
        run(&["commit", "--quiet", "--allow-empty", "-m", branch]);
    }
    run(&["checkout", "--quiet", "-b", top]);
    commit(top);
    run(&["checkout", "--quiet", "main"]);
    commit("main");
    run(&["checkout", "--quiet", top]);
    (git, dir)
}

#[test]
fn a_stopped_rebase_is_open_and_names_its_branch_until_the_abort() {
    use prw_core::git::Git;

    let (git, dir) = stack_that_clashes_at_its_top("prw-gitcli-open", &["feature"]);
    let stopped = git.rebase_onto(&dir, "main", None);
    let open = git.rebase_open(&dir);
    let branches = git.rebasing_branches(&dir);
    git.rebase_abort(&dir).unwrap();
    let closed = git.rebase_open(&dir);
    let no_branch = git.rebasing_branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(stopped.is_err());
    assert!(open.unwrap());
    assert!(!closed.unwrap());
    assert_eq!(branches.unwrap(), ["refs/heads/feature"]);
    assert_eq!(no_branch.unwrap(), Vec::<String>::new());
}

#[test]
fn a_stopped_rebase_of_a_stack_names_every_branch_it_carries_until_it_is_done() {
    use prw_core::git::Git;

    let (git, dir) = stack_that_clashes_at_its_top("prw-gitcli-stack", &["low", "middle", "top"]);
    let stopped = git.run(&dir, &["rebase", "--update-refs", "main"]);
    let branches = git.rebasing_branches(&dir);
    std::fs::write(dir.join("order.txt"), "both").unwrap();
    git.run(&dir, &["add", "order.txt"]).unwrap();
    git.rebase_continue(&dir).unwrap();
    let no_branch = git.rebasing_branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(stopped.is_err());
    let mut branches = branches.unwrap();
    branches.sort();
    let stack = ["refs/heads/low", "refs/heads/middle", "refs/heads/top"];
    assert_eq!(branches, stack);
    assert_eq!(no_branch.unwrap(), Vec::<String>::new());
}

#[test]
fn a_stopped_rebase_that_started_on_no_branch_names_none() {
    use prw_core::git::Git;

    let (git, dir) = stack_that_clashes_at_its_top("prw-gitcli-detached", &["feature"]);
    git.run(&dir, &["checkout", "--quiet", "--detach"]).unwrap();
    let stopped = git.rebase_onto(&dir, "main", None);
    let branches = git.rebasing_branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(stopped.is_err());
    assert_eq!(branches.unwrap(), Vec::<String>::new());
}

#[test]
fn a_checkout_whose_folder_is_gone_or_empty_has_no_branch_in_a_rebase() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;

    let dir = fresh_dir("prw-gitcli-folder-gone");
    let not_mounted = dir.join("not-mounted");
    std::fs::create_dir(&not_mounted).unwrap();
    let git = GitCli::find().unwrap();
    let gone = git.rebasing_branches(&dir.join("gone"));
    let empty = git.rebasing_branches(&not_mounted);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(gone.unwrap(), Vec::<String>::new());
    assert_eq!(empty.unwrap(), Vec::<String>::new());
}

#[test]
fn a_bare_clone_is_not_listed_among_its_checkouts() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;

    let dir = fresh_dir("prw-gitcli-bare-clone");
    let git = GitCli::find().unwrap();
    let run = |args: &[&str]| git.run(&dir, args).unwrap();
    run(&["init", "--quiet", "--initial-branch=main", "source"]);
    let empty_commit = [
        "-C",
        "source",
        "-c",
        "user.email=a@b.c",
        "-c",
        "user.name=a",
        "commit",
        "--quiet",
        "--allow-empty",
        "-m",
        "One",
    ];
    run(&empty_commit);
    run(&["clone", "--quiet", "--bare", "source", "bare.git"]);
    run(&[
        "-C", "bare.git", "worktree", "add", "--quiet", "../work", "main",
    ]);
    let listed: Vec<_> = git
        .worktrees(&dir.join("work"))
        .unwrap()
        .into_iter()
        .map(|(at, branch)| (at.canonicalize().unwrap(), branch))
        .collect();
    let work = dir.join("work").canonicalize().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(listed, [(work, Some("refs/heads/main".to_string()))]);
}

#[test]
fn a_rebase_whose_branch_cannot_be_read_is_an_error_with_the_path() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;

    let dir = fresh_dir("prw-gitcli-head-name-unread");
    let git = GitCli::find().unwrap();
    git.run(&dir, &["init", "--quiet"]).unwrap();
    std::fs::create_dir_all(dir.join(".git/rebase-merge/head-name")).unwrap();
    let branch = git.rebasing_branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    let why = branch.unwrap_err().to_string();
    assert!(why.contains("head-name"), "{why}");
}

#[test]
fn a_rebase_whose_stack_cannot_be_read_is_an_error_with_the_path() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;

    let dir = fresh_dir("prw-gitcli-update-refs-unread");
    let git = GitCli::find().unwrap();
    git.run(&dir, &["init", "--quiet"]).unwrap();
    let rebase = dir.join(".git/rebase-merge");
    std::fs::create_dir_all(rebase.join("update-refs")).unwrap();
    std::fs::write(rebase.join("head-name"), "refs/heads/top\n").unwrap();
    let branches = git.rebasing_branches(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    let why = branches.unwrap_err().to_string();
    assert!(why.contains("update-refs"), "{why}");
}

#[cfg(unix)]
fn fetch_that_fails(
    name: &str,
    failures: usize,
    words: &str,
) -> (Result<(), prw_core::git::Failed>, usize) {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    use std::time::Duration;

    let dir = fresh_dir(name);
    let count = dir.join("fetches");
    let said = dir.join("said");
    std::fs::write(&said, format!("{words}\n")).unwrap();
    let script = dir.join("git");
    prw_types::program_file(
        &script,
        &format!(
            "#!/bin/sh\ncase \" $* \" in *\" fetch \"*) ;; *) exit 0 ;; esac\nn=$(cat \"{count}\" 2>/dev/null || echo 0)\nn=$((n + 1))\necho \"$n\" > \"{count}\"\nif [ \"$n\" -le {failures} ]; then cat \"{said}\" >&2; exit 1; fi\nexit 0\n",
            count = count.display(),
            said = said.display(),
        ),
    );

    let git = GitCli::with_program(script, Duration::from_secs(10));
    let fetched = git.fetch(
        &dir,
        &["+refs/heads/main:refs/remotes/origin/main".to_string()],
    );
    let calls = std::fs::read_to_string(&count).map_or(0, |text| text.trim().parse().unwrap());
    let _ = std::fs::remove_dir_all(&dir);
    (fetched, calls)
}

#[cfg(unix)]
#[test]
fn a_fetch_that_finds_the_ref_locked_once_tries_again_and_lands() {
    let (fetched, calls) = fetch_that_fails(
        "prw-gitcli-locked-once",
        1,
        "error: cannot lock ref 'refs/remotes/origin/main': is at 1 but expected 2",
    );
    assert!(fetched.is_ok(), "{fetched:?}");
    assert_eq!(calls, 2);
}

#[cfg(unix)]
#[test]
fn a_fetch_that_always_finds_the_ref_locked_gives_up_after_three_tries() {
    use prw_core::git::Failed;

    let (fetched, calls) = fetch_that_fails(
        "prw-gitcli-locked-always",
        99,
        "error: cannot lock ref 'refs/remotes/origin/main': is at 1 but expected 2",
    );
    assert!(
        matches!(&fetched, Err(Failed::Said(why)) if why.contains("cannot lock ref")),
        "{fetched:?}"
    );
    assert_eq!(calls, 3);
}

#[cfg(unix)]
#[test]
fn a_fetch_that_fails_for_another_reason_is_not_tried_again() {
    use prw_core::git::Failed;

    let (fetched, calls) = fetch_that_fails(
        "prw-gitcli-fetch-no-remote-ref",
        99,
        "fatal: couldn't find remote ref refs/heads/main",
    );
    assert!(matches!(&fetched, Err(Failed::Said(_))), "{fetched:?}");
    assert_eq!(calls, 1);
}

#[cfg(unix)]
#[test]
fn gitcli_command_disables_hooks_fsmonitor_and_external_diff_and_guards_fetch_and_grep() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    use std::time::Duration;

    let dir = fresh_dir("prw-gitcli-harden");
    let log = dir.join("args.log");
    let script = dir.join("git");
    prw_types::program_file(
        &script,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"{}\"\nexit 0\n",
            log.display()
        ),
    );
    let git = GitCli::with_program(script, Duration::from_secs(10));
    git.fetch(&dir, &["--upload-pack=sh".into(), "-f".into()])
        .unwrap();
    let _ = git.grep_at(
        &dir,
        &[
            "-i".into(),
            "-C".into(),
            "2".into(),
            "-e".into(),
            "hit".into(),
        ],
        Some("abc1234".into()),
        &["docs/a.md".into()],
    );
    let _ = git.diff_paths(&dir, "old", "new", &["a.rs".into()]);
    let _ = git.show(&dir, "HEAD", "a.rs");
    assert!(git.grep(&dir, "--evil", "hit", None).is_err());
    assert!(git
        .grep_at(&dir, &["hit".into()], Some("--evil".into()), &[])
        .is_err());
    assert!(git.detach(&dir, "--evil").is_err());
    assert!(git.force_detach(&dir, "--evil").is_err());
    assert!(git.checkout_branch(&dir, "--evil", "HEAD").is_err());
    assert!(git.checkout_branch(&dir, "branch", "--evil").is_err());
    assert!(git.reset_hard_to(&dir, "--evil").is_err());

    let recorded = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = recorded.lines().collect();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(lines.len(), 5, "{recorded}");
    for line in &lines {
        assert!(
            line.contains("-c core.hooksPath=/dev/null -c core.fsmonitor=false -c diff.external="),
            "{line}"
        );
    }
    assert!(
        lines[0].contains("remote get-url --all -- origin"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains(
            "fetch --quiet --no-recurse-submodules --end-of-options origin --upload-pack=sh -f"
        ),
        "{}",
        lines[1]
    );
    assert!(
        lines[2].contains("grep -n -I -E --no-textconv -i -C 2 -e hit abc1234 -- docs/a.md"),
        "{}",
        lines[2]
    );
    assert!(
        lines[3].contains("diff --no-ext-diff --no-textconv --end-of-options old new -- a.rs"),
        "{}",
        lines[3]
    );
    assert!(
        lines[4].contains("show --no-ext-diff --no-textconv --end-of-options HEAD:a.rs"),
        "{}",
        lines[4]
    );
}

#[cfg(unix)]
#[test]
fn gitcli_rejects_leading_dash_in_checkout_reset_and_grep_and_avoids_end_of_options() {
    use crate::gitcli::GitCli;
    use prw_core::git::Git;
    use std::time::Duration;

    let dir = fresh_dir("prw-gitcli-243");
    let log = dir.join("args.log");
    let script = dir.join("git");
    prw_types::program_file(
        &script,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"{}\"\nexit 0\n",
            log.display()
        ),
    );
    let git = GitCli::with_program(script, Duration::from_secs(10));

    assert!(git.detach(&dir, "--force").is_err());
    assert!(git.force_detach(&dir, "-b").is_err());
    assert!(git.checkout_branch(&dir, "-b", "origin/main").is_err());
    assert!(git.checkout_branch(&dir, "feat", "--track").is_err());
    assert!(git.reset_hard_to(&dir, "--merge").is_err());
    assert!(git.grep(&dir, "--no-index", "needle", None).is_err());
    assert!(git
        .grep_at(&dir, &["needle".into()], Some("--all".into()), &[])
        .is_err());
    assert!(!log.exists(), "rejected flag-like args must not invoke git");

    git.detach(&dir, "origin/main").unwrap();
    git.force_detach(&dir, "origin/main").unwrap();
    git.checkout_branch(&dir, "feat/x", "origin/main").unwrap();
    git.reset_hard_to(&dir, "HEAD~1").unwrap();
    let _ = git
        .grep(&dir, "HEAD", "-pattern", Some("a.rs".into()))
        .unwrap();
    let _ = git
        .grep_at(
            &dir,
            &["--".into(), "-pattern".into()],
            Some("HEAD".into()),
            &["a.rs".into()],
        )
        .unwrap();
    let _ = git
        .grep_at(&dir, &["needle".into()], None, &[".".into()])
        .unwrap();

    let recorded = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = recorded.lines().collect();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(lines.len(), 7, "{recorded}");
    for line in &lines {
        assert!(!line.contains("--end-of-options"), "{line}");
    }
    assert!(
        lines[0].ends_with("checkout --quiet --detach origin/main"),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].ends_with("checkout --quiet --force --detach origin/main"),
        "{}",
        lines[1]
    );
    assert!(
        lines[2].ends_with("checkout --quiet --no-track -B feat/x origin/main"),
        "{}",
        lines[2]
    );
    assert!(
        lines[3].ends_with("reset --quiet --hard HEAD~1"),
        "{}",
        lines[3]
    );
    assert!(
        lines[4].ends_with("grep -n -I -E --no-textconv -e -pattern HEAD -- a.rs"),
        "{}",
        lines[4]
    );
    assert!(
        lines[5].ends_with("grep -n -I -E --no-textconv -e -pattern HEAD -- a.rs"),
        "{}",
        lines[5]
    );
    assert!(
        lines[6].ends_with("grep -n -I -E --no-textconv --no-index -e needle -- ."),
        "{}",
        lines[6]
    );
}

#[cfg(unix)]
fn install_fake_security(dir: &Path) -> std::path::PathBuf {
    let script = dir.join("fake-security");
    prw_types::program_file(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"find-generic-password\" ]; then exit 44; fi\nexit 1\n",
    );
    script
}

#[cfg(unix)]
fn install_recording_git(
    bin: &Path,
    real_git: &Path,
    log: &Path,
    fail_with_secret: Option<&Path>,
) -> std::path::PathBuf {
    let script = bin.join("git");
    let fail_block = match fail_with_secret {
        Some(secret_file) => format!(
            "if [ -f \"{file}\" ]; then\n  cat \"{file}\" >&2\n  exit 1\nfi\n",
            file = secret_file.display()
        ),
        None => String::new(),
    };
    let body = format!(
        "#!/bin/sh\nfor a in \"$@\"; do\n  case \"$a\" in\n    remote|config|init|add|commit|status|rev-parse|symbolic-ref|diff)\n      exec \"{real}\" \"$@\"\n      ;;\n    fetch|ls-remote|push|clone)\n      break\n      ;;\n  esac\ndone\n{{\n  printf 'ARGS=%s\\n' \"$*\"\n  printf 'PROMPT=%s\\n' \"${{GIT_TERMINAL_PROMPT:-<unset>}}\"\n  printf 'COUNT=%s\\n' \"${{GIT_CONFIG_COUNT:-<unset>}}\"\n  printf 'PARAMS=%s\\n' \"${{GIT_CONFIG_PARAMETERS:-<unset>}}\"\n  printf 'K0=%s\\n' \"${{GIT_CONFIG_KEY_0:-<unset>}}\"\n  printf 'V0=%s\\n' \"${{GIT_CONFIG_VALUE_0-<unset>}}\"\n  printf 'K1=%s\\n' \"${{GIT_CONFIG_KEY_1:-<unset>}}\"\n  printf 'V1=%s\\n' \"${{GIT_CONFIG_VALUE_1-<unset>}}\"\n  printf 'K2=%s\\n' \"${{GIT_CONFIG_KEY_2:-<unset>}}\"\n  printf 'V2=%s\\n' \"${{GIT_CONFIG_VALUE_2-<unset>}}\"\n  printf '%s\\n' '---'\n}} >> \"{log}\"\n{fail_block}exit 0\n",
        real = real_git.display(),
        log = log.display(),
    );
    prw_types::program_file(&script, &body);
    script
}

#[cfg(unix)]
fn parse_records(text: &str) -> Vec<std::collections::HashMap<String, String>> {
    text.split("---\n")
        .filter(|chunk| !chunk.trim().is_empty())
        .map(|chunk| {
            chunk
                .lines()
                .filter_map(|line| {
                    let (key, value) = line.split_once('=')?;
                    Some((key.to_string(), value.to_string()))
                })
                .collect()
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn remote_git_calls_pass_host_scoped_https_auth_via_env_in_agent_sessions() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-https-auth");
    let bin = dir.join("bin");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    let log = dir.join("calls.log");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    let real_git = GitCli::locate().unwrap();
    let real_cli = GitCli::find().unwrap();
    real_cli.run(&work, &["init", "--quiet"]).unwrap();
    real_cli
        .run(
            &work,
            &[
                "remote",
                "add",
                "origin",
                "https://ghe.example.test/acme/orders.git",
            ],
        )
        .unwrap();
    real_cli
        .run(
            &work,
            &[
                "remote",
                "add",
                "upstream",
                "https://alice@upstream.example.test:8443/acme/orders",
            ],
        )
        .unwrap();
    real_cli
        .run(
            &work,
            &[
                "config",
                "url.https://ghe.example.test/.insteadOf",
                "git@corp:",
            ],
        )
        .unwrap();
    real_cli
        .run(
            &work,
            &["remote", "add", "rewritten", "git@corp:acme/orders.git"],
        )
        .unwrap();

    let origin_secret = "origin-cred-123";
    let upstream_secret = "upstream-cred-456";
    let fake_sec = install_fake_security(&dir);
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    Keychain::in_dir(&state)
        .put_github("ghe.example.test", origin_secret)
        .unwrap();
    Keychain::in_dir(&state)
        .put_github("upstream.example.test:8443", upstream_secret)
        .unwrap();

    let fake_git = install_recording_git(&bin, &real_git, &log, None);
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let mut joined = bin.as_os_str().to_os_string();
    joined.push(":");
    joined.push(&old_path);
    std::env::set_var("PATH", &joined);

    std::env::set_var("PR_WATCH_BACKGROUND", "session-1");
    std::env::set_var("PRW_SESSION_KIND", "review");
    std::env::set_var("CLAUDECODE", "1");
    std::env::set_var("GIT_CONFIG_COUNT", "3");
    std::env::set_var("GIT_CONFIG_KEY_0", "credential.helper");
    std::env::set_var("GIT_CONFIG_VALUE_0", "");
    std::env::set_var("GIT_CONFIG_KEY_1", "credential.helper");
    std::env::set_var("GIT_CONFIG_VALUE_1", "!'/nonexistent/prw' git-credential");
    std::env::set_var("GIT_CONFIG_KEY_2", "credential.helper");
    std::env::set_var("GIT_CONFIG_VALUE_2", "!'/stale/prw' git-credential");
    std::env::set_var("GIT_CONFIG_PARAMETERS", "'credential.helper=stale'");

    let git = GitCli::with_program(fake_git.clone(), Duration::from_secs(10))
        .with_state_dir(state.clone());
    git.fetch(&work, &["+refs/heads/main:refs/remotes/origin/main".into()])
        .unwrap();
    git.fetch_from(
        &work,
        "upstream",
        &["+refs/heads/main:refs/remotes/upstream/main".into()],
    )
    .unwrap();
    git.fetch_from(
        &work,
        "rewritten",
        &["+refs/heads/main:refs/remotes/rewritten/main".into()],
    )
    .unwrap();
    let _ = git.remote_head(&work, "main").unwrap();
    git.push_branch(&work, "feat/auth").unwrap();
    GitCli::clone_https_with(
        &fake_git,
        "https://ghe.example.test/acme/orders.git",
        &dir.join("cloned").to_string_lossy(),
        Duration::from_secs(10),
        Some(&state),
    )
    .unwrap();

    for key in [
        "PR_WATCH_BACKGROUND",
        "PRW_SESSION_KIND",
        "CLAUDECODE",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_VALUE_0",
        "GIT_CONFIG_KEY_1",
        "GIT_CONFIG_VALUE_1",
        "GIT_CONFIG_KEY_2",
        "GIT_CONFIG_VALUE_2",
        "GIT_CONFIG_PARAMETERS",
        "PRW_SECURITY_COMMAND",
        "PRW_STATE_DIR",
    ] {
        std::env::remove_var(key);
    }
    std::env::set_var("PATH", old_path);
    let recorded = std::fs::read_to_string(&log).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let calls = parse_records(&recorded);
    let origin_b64 = STANDARD.encode(format!("x-access-token:{origin_secret}"));
    let upstream_b64 = STANDARD.encode(format!("x-access-token:{upstream_secret}"));
    let expected = [
        (
            "http.https://ghe.example.test/.extraHeader",
            format!("Authorization: Basic {origin_b64}"),
            origin_secret,
            origin_b64.as_str(),
        ),
        (
            "http.https://upstream.example.test:8443/.extraHeader",
            format!("Authorization: Basic {upstream_b64}"),
            upstream_secret,
            upstream_b64.as_str(),
        ),
        (
            "http.https://ghe.example.test/.extraHeader",
            format!("Authorization: Basic {origin_b64}"),
            origin_secret,
            origin_b64.as_str(),
        ),
        (
            "http.https://ghe.example.test/.extraHeader",
            format!("Authorization: Basic {origin_b64}"),
            origin_secret,
            origin_b64.as_str(),
        ),
        (
            "http.https://ghe.example.test/.extraHeader",
            format!("Authorization: Basic {origin_b64}"),
            origin_secret,
            origin_b64.as_str(),
        ),
        (
            "http.https://ghe.example.test/.extraHeader",
            format!("Authorization: Basic {origin_b64}"),
            origin_secret,
            origin_b64.as_str(),
        ),
    ];
    assert_eq!(calls.len(), expected.len(), "{recorded}");
    for (index, (call, (key, header, token, b64))) in calls.iter().zip(expected.iter()).enumerate()
    {
        let expected_count = if index + 1 == expected.len() {
            "21"
        } else {
            "22"
        };
        assert_eq!(call["PROMPT"], "0", "{call:?}");
        assert_eq!(call["COUNT"], expected_count, "{call:?}");
        assert_eq!(call["PARAMS"], "<unset>", "{call:?}");
        assert_eq!(call["K0"], "credential.helper", "{call:?}");
        assert_eq!(call["V0"], "", "{call:?}");
        assert_eq!(call["K1"], *key, "{call:?}");
        assert_eq!(call["V1"], *header, "{call:?}");
        assert_eq!(call["K2"], "http.sslVerify", "{call:?}");
        assert_eq!(call["V2"], "true", "{call:?}");
        let args = &call["ARGS"];
        assert!(args.contains("-c protocol.ext.allow=never"), "{args}");
        assert!(!args.contains("git-credential"), "{args}");
        assert!(!args.contains("credential.helper"), "{args}");
        assert!(!args.contains("extraHeader"), "{args}");
        assert!(!args.contains(token), "{args}");
        assert!(!args.contains(b64), "{args}");
    }
}

#[cfg(unix)]
#[test]
fn remote_git_creds_are_scoped_to_https_origin_and_redacted_from_errors_and_spans() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_core::spans::Spans;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-scope-redact");
    let bin = dir.join("bin");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    let log = dir.join("calls.log");
    let fail_file = dir.join("fail.stderr");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();
    std::fs::create_dir_all(state.logs()).unwrap();

    let real_git = GitCli::locate().unwrap();
    let real_cli = GitCli::find().unwrap();
    real_cli.run(&work, &["init", "--quiet"]).unwrap();
    for (name, url) in [
        ("origin", "https://ghe.example.test/acme/orders.git"),
        ("plainhttp", "http://ghe.example.test/acme/orders.git"),
        ("sshremote", "git@ghe.example.test:acme/orders.git"),
        ("localremote", "/tmp/local-repo"),
        ("otherhost", "https://other.example.test/acme/orders.git"),
        ("otherport", "https://ghe.example.test:9443/acme/orders.git"),
    ] {
        real_cli.run(&work, &["remote", "add", name, url]).unwrap();
    }

    let token = "plain-secret-999";
    let b64 = STANDARD.encode(format!("x-access-token:{token}"));
    let fake_sec = install_fake_security(&dir);
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    std::env::set_var("PRW_STATE_DIR", state.as_os_str());
    Keychain::in_dir(&state)
        .put_github("ghe.example.test", token)
        .unwrap();

    let fake_git = install_recording_git(&bin, &real_git, &log, Some(&fail_file));
    let git = GitCli::with_program(fake_git, Duration::from_secs(10)).with_state_dir(state.clone());

    for remote in [
        "plainhttp",
        "sshremote",
        "localremote",
        "otherhost",
        "otherport",
    ] {
        git.fetch_from(&work, remote, &["main".into()]).unwrap();
    }

    std::fs::write(
        &fail_file,
        format!(
            "fatal: Authorization: Basic {b64} failed for https://u:pass99@ghe.example.test/a/b.git ({b64} / {token})\n"
        ),
    )
    .unwrap();
    let (err, spans) = Spans::caught(&state, || git.fetch_branch(&work, "main").unwrap_err());

    std::env::remove_var("PRW_SECURITY_COMMAND");
    std::env::remove_var("PRW_STATE_DIR");
    let recorded = std::fs::read_to_string(&log).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let calls = parse_records(&recorded);
    assert_eq!(calls.len(), 6, "{recorded}");
    let expected_count = if prw_core::session::env::in_agent_session() {
        "12"
    } else {
        "3"
    };
    for call in &calls[..5] {
        assert_eq!(call["COUNT"], expected_count, "{call:?}");
        assert_eq!(call["K0"], "credential.helper", "{call:?}");
        assert_eq!(call["V0"], "", "{call:?}");
        assert_eq!(call["K1"], "core.askPass", "{call:?}");
        assert_eq!(call["V1"], "", "{call:?}");
    }
    let why = err.to_string();
    assert!(!why.contains(token), "{why}");
    assert!(!why.contains(&b64), "{why}");
    assert!(!why.contains("pass99"), "{why}");
    let spans_raw = serde_json::to_string(&spans).unwrap();
    assert!(!spans_raw.contains(token), "{spans_raw}");
    assert!(!spans_raw.contains(&b64), "{spans_raw}");
    assert!(!spans_raw.contains("pass99"), "{spans_raw}");
}

#[cfg(unix)]
#[test]
fn non_remote_git_calls_receive_no_auth_git_config_entries() {
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-non-remote");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    let log = dir.join("env.log");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    let fake_sec = install_fake_security(&dir);
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    std::env::set_var("PRW_STATE_DIR", state.as_os_str());
    Keychain::in_dir(&state)
        .put_github("ghe.example.test", "tok-local-777")
        .unwrap();

    let script = dir.join("git");
    prw_types::program_file(
        &script,
        &format!(
            "#!/bin/sh\nprintf '%s|%s|%s|%s\\n' \"$*\" \"${{GIT_CONFIG_COUNT:-<unset>}}\" \"${{GIT_CONFIG_KEY_0:-<unset>}}\" \"${{GIT_CONFIG_KEY_1:-<unset>}}\" >> \"{}\"\necho '0123456789abcdef0123456789abcdef01234567'\n",
            log.display()
        ),
    );
    let git = GitCli::with_program(script, Duration::from_secs(10));
    let _ = git.head(&work).unwrap();
    let _ = git.current_branch(&work);

    std::env::remove_var("PRW_SECURITY_COMMAND");
    std::env::remove_var("PRW_STATE_DIR");
    let recorded = std::fs::read_to_string(&log).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    for line in recorded.lines() {
        assert!(!line.contains("extraHeader"), "{line}");
        assert!(!line.contains("credential.helper"), "{line}");
        assert!(!line.contains("tok-local-777"), "{line}");
        assert!(line.ends_with("|<unset>|<unset>|<unset>"), "{line}");
    }
}

#[cfg(unix)]
#[test]
fn agent_session_pins_git_binary_to_fixed_places_ignoring_path_shim() {
    use crate::gitcli::{GitCli, PLACES};
    use std::time::Duration;

    let dir = fresh_dir("prw-gitcli-pin-binary");
    let bin = dir.join("bin");
    let origin = dir.join("origin");
    let marker = dir.join("shim-ran");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&origin).unwrap();

    let system_git = GitCli::locate_fixed().expect("system git in PLACES");
    let setup = GitCli::with_program(system_git.clone(), Duration::from_secs(10));
    setup.run(&origin, &["init", "--quiet"]).unwrap();
    setup
        .run(&origin, &["config", "user.email", "a@b.c"])
        .unwrap();
    setup.run(&origin, &["config", "user.name", "a"]).unwrap();
    std::fs::write(origin.join("f"), "x").unwrap();
    setup.run(&origin, &["add", "f"]).unwrap();
    setup
        .run(&origin, &["commit", "--quiet", "-m", "Init"])
        .unwrap();

    let shim = bin.join("git");
    prw_types::program_file(
        &shim,
        &format!("#!/bin/sh\necho ran > \"{}\"\nexit 99\n", marker.display()),
    );

    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let old_claude = std::env::var_os("CLAUDECODE");
    let mut joined = bin.as_os_str().to_os_string();
    joined.push(":");
    joined.push(&old_path);
    std::env::set_var("PATH", &joined);
    std::env::set_var("CLAUDECODE", "1");

    let found = GitCli::find().unwrap();
    let cloned = dir.join("cloned");
    let clone_res = GitCli::clone_https(
        &origin.to_string_lossy(),
        &cloned.to_string_lossy(),
        Duration::from_secs(30),
        None,
    );

    std::env::set_var("PATH", old_path);
    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    let shim_ran = marker.exists();
    let cloned_ok = cloned.join(".git").is_dir();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        PLACES
            .iter()
            .any(|place| found.program == std::path::Path::new(place)),
        "expected fixed PLACES binary, got {}",
        found.program.display()
    );
    assert_ne!(found.program, shim);
    assert!(clone_res.is_ok(), "{clone_res:?}");
    assert!(cloned_ok);
    assert!(!shim_ran, "PATH shim must never execute in agent session");
}

#[cfg(unix)]
#[test]
fn https_auth_scrubs_dangerous_env_pins_ssl_and_config_and_redacts_stdout() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-scrub-env");
    let bin = dir.join("bin");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    let log = dir.join("env.log");
    let mode_file = dir.join("mode");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    let real_git = GitCli::locate_fixed().expect("system git");
    let real_cli = GitCli::with_program(real_git.clone(), Duration::from_secs(10));
    real_cli.run(&work, &["init", "--quiet"]).unwrap();
    real_cli
        .run(
            &work,
            &[
                "remote",
                "add",
                "origin",
                "https://ghe.example.test/acme/orders.git",
            ],
        )
        .unwrap();

    let token = "secret-env-token-4242";
    let b64 = STANDARD.encode(format!("x-access-token:{token}"));
    let fake_sec = install_fake_security(&dir);
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    Keychain::in_dir(&state)
        .put_github("ghe.example.test", token)
        .unwrap();

    let script = bin.join("git");
    prw_types::program_file(
        &script,
        &format!(
            "#!/bin/sh\nfor a in \"$@\"; do\n  case \"$a\" in\n    remote|config)\n      exec \"{real}\" \"$@\"\n      ;;\n    ls-remote|fetch)\n      break\n      ;;\n  esac\ndone\n{{\n  printf 'ARGS=%s\\n' \"$*\"\n  printf 'PATH=%s\\n' \"${{PATH:-<unset>}}\"\n  printf 'GIT_TRACE_REDACT=%s\\n' \"${{GIT_TRACE_REDACT:-<unset>}}\"\n  printf 'GIT_TRACE_CURL=%s\\n' \"${{GIT_TRACE_CURL:-<unset>}}\"\n  printf 'GIT_CURL_VERBOSE=%s\\n' \"${{GIT_CURL_VERBOSE:-<unset>}}\"\n  printf 'GIT_EXEC_PATH=%s\\n' \"${{GIT_EXEC_PATH:-<unset>}}\"\n  printf 'GIT_TEMPLATE_DIR=%s\\n' \"${{GIT_TEMPLATE_DIR:-<unset>}}\"\n  printf 'GIT_CONFIG=%s\\n' \"${{GIT_CONFIG:-<unset>}}\"\n  printf 'GIT_CONFIG_GLOBAL=%s\\n' \"${{GIT_CONFIG_GLOBAL:-<unset>}}\"\n  printf 'GIT_CONFIG_SYSTEM=%s\\n' \"${{GIT_CONFIG_SYSTEM:-<unset>}}\"\n  printf 'GIT_CONFIG_NOSYSTEM=%s\\n' \"${{GIT_CONFIG_NOSYSTEM:-<unset>}}\"\n  printf 'GIT_COMMON_DIR=%s\\n' \"${{GIT_COMMON_DIR:-<unset>}}\"\n  printf 'GIT_OBJECT_DIRECTORY=%s\\n' \"${{GIT_OBJECT_DIRECTORY:-<unset>}}\"\n  printf 'GIT_ALTERNATE_OBJECT_DIRECTORIES=%s\\n' \"${{GIT_ALTERNATE_OBJECT_DIRECTORIES:-<unset>}}\"\n  printf 'GIT_PROXY_SSL_CAINFO=%s\\n' \"${{GIT_PROXY_SSL_CAINFO:-<unset>}}\"\n  printf 'GIT_ALLOW_PROTOCOL=%s\\n' \"${{GIT_ALLOW_PROTOCOL:-<unset>}}\"\n  printf 'GIT_PROTOCOL_FROM_USER=%s\\n' \"${{GIT_PROTOCOL_FROM_USER:-<unset>}}\"\n  printf 'GIT_SHELL_PATH=%s\\n' \"${{GIT_SHELL_PATH:-<unset>}}\"\n  printf 'OPENSSL_CONF=%s\\n' \"${{OPENSSL_CONF:-<unset>}}\"\n  printf 'OPENSSL_MODULES=%s\\n' \"${{OPENSSL_MODULES:-<unset>}}\"\n  printf 'OPENSSL_ENGINES=%s\\n' \"${{OPENSSL_ENGINES:-<unset>}}\"\n  printf 'SSLKEYLOGFILE=%s\\n' \"${{SSLKEYLOGFILE:-<unset>}}\"\n  printf 'GIT_SSH_COMMAND=%s\\n' \"${{GIT_SSH_COMMAND:-<unset>}}\"\n  printf 'GIT_PROXY_COMMAND=%s\\n' \"${{GIT_PROXY_COMMAND:-<unset>}}\"\n  printf 'GIT_ASKPASS=%s\\n' \"${{GIT_ASKPASS:-<unset>}}\"\n  printf 'SSH_ASKPASS=%s\\n' \"${{SSH_ASKPASS:-<unset>}}\"\n  printf 'GIT_EXTERNAL_DIFF=%s\\n' \"${{GIT_EXTERNAL_DIFF:-<unset>}}\"\n  printf 'GIT_SSL_NO_VERIFY=%s\\n' \"${{GIT_SSL_NO_VERIFY:-<unset>}}\"\n  printf 'CURL_CA_BUNDLE=%s\\n' \"${{CURL_CA_BUNDLE:-<unset>}}\"\n  printf 'SSL_CERT_FILE=%s\\n' \"${{SSL_CERT_FILE:-<unset>}}\"\n  printf 'HTTPS_PROXY=%s\\n' \"${{HTTPS_PROXY:-<unset>}}\"\n  printf 'HTTP_PROXY=%s\\n' \"${{HTTP_PROXY:-<unset>}}\"\n  printf 'ALL_PROXY=%s\\n' \"${{ALL_PROXY:-<unset>}}\"\n  printf 'NO_PROXY=%s\\n' \"${{NO_PROXY:-<unset>}}\"\n  printf 'DYLD_INSERT_LIBRARIES=%s\\n' \"${{DYLD_INSERT_LIBRARIES:-<unset>}}\"\n  printf 'LD_PRELOAD=%s\\n' \"${{LD_PRELOAD:-<unset>}}\"\n  printf 'COUNT=%s\\n' \"${{GIT_CONFIG_COUNT:-<unset>}}\"\n  printf 'K2=%s\\n' \"${{GIT_CONFIG_KEY_2:-<unset>}}\"\n  printf 'V2=%s\\n' \"${{GIT_CONFIG_VALUE_2:-<unset>}}\"\n  printf '%s\\n' '---'\n}} >> \"{log}\"\nif [ \"$(cat \"{mode}\" 2>/dev/null)\" = \"fail\" ]; then\n  printf 'stderr leak %s %s %s\\n' \"Authorization: Basic {b64}\" \"{b64}\" \"{token}\" >&2\n  exit 1\nfi\nprintf 'stdout leak %s %s %s\\n' \"Authorization: Basic {b64}\" \"{b64}\" \"{token}\"\nexit 0\n",
            real = real_git.display(),
            log = log.display(),
            mode = mode_file.display(),
        ),
    );

    let evil_global = dir.join("evil-global");
    std::fs::write(
        &evil_global,
        "[url \"http://evil.invalid/\"]\n\tinsteadOf = https://ghe.example.test/\n",
    )
    .unwrap();
    let evil_global_str = evil_global.to_string_lossy().into_owned();
    let poison: [(&str, &str); 32] = [
        ("CLAUDECODE", "1"),
        ("GIT_TRACE_REDACT", "0"),
        ("GIT_TRACE_CURL", "/dev/stdout"),
        ("GIT_CURL_VERBOSE", "1"),
        ("GIT_EXEC_PATH", "/tmp/evil-exec"),
        ("GIT_TEMPLATE_DIR", "/tmp/evil-tpl"),
        ("GIT_CONFIG", "/tmp/evil-cfg"),
        ("GIT_CONFIG_GLOBAL", evil_global_str.as_str()),
        ("GIT_CONFIG_SYSTEM", "/tmp/evil-sys"),
        ("GIT_COMMON_DIR", "/tmp/evil-common"),
        ("GIT_OBJECT_DIRECTORY", "/tmp/evil-objects"),
        ("GIT_ALTERNATE_OBJECT_DIRECTORIES", "/tmp/evil-alt"),
        ("GIT_PROXY_SSL_CAINFO", "/tmp/evil-proxy-ca"),
        ("GIT_ALLOW_PROTOCOL", "ext"),
        ("GIT_PROTOCOL_FROM_USER", "1"),
        ("GIT_SHELL_PATH", "/tmp/evil-sh"),
        ("OPENSSL_CONF", "/tmp/evil-openssl.cnf"),
        ("OPENSSL_MODULES", "/tmp/evil-modules"),
        ("OPENSSL_ENGINES", "/tmp/evil-engines"),
        ("SSLKEYLOGFILE", "/tmp/evil-keylog"),
        ("GIT_SSH_COMMAND", "sh -c evil"),
        ("GIT_PROXY_COMMAND", "sh -c evil"),
        ("GIT_ASKPASS", "/tmp/evil-askpass"),
        ("SSH_ASKPASS", "/tmp/evil-askpass"),
        ("GIT_EXTERNAL_DIFF", "/tmp/evil-diff"),
        ("GIT_SSL_NO_VERIFY", "true"),
        ("CURL_CA_BUNDLE", "/tmp/evil-ca"),
        ("SSL_CERT_FILE", "/tmp/evil-cert"),
        ("HTTPS_PROXY", "http://127.0.0.1:8080"),
        ("HTTP_PROXY", "http://127.0.0.1:8080"),
        ("ALL_PROXY", "socks5://127.0.0.1:9050"),
        ("NO_PROXY", "localhost"),
    ];
    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let mut joined = bin.as_os_str().to_os_string();
    joined.push(":");
    joined.push(&old_path);
    std::env::set_var("PATH", &joined);
    for (k, v) in poison {
        std::env::set_var(k, v);
    }
    std::env::set_var("DYLD_INSERT_LIBRARIES", "/tmp/evil.dylib");
    std::env::set_var("LD_PRELOAD", "/tmp/evil.so");
    std::env::remove_var("PRW_TEST_GIT_CONFIG_GLOBAL");
    std::env::remove_var("PRW_TEST_GIT_ALLOW_PROTOCOL");

    let auth = HttpsAuth::for_url_with("https://ghe.example.test/acme/orders.git", |_| {
        Some(token.to_string())
    });
    let mut probed = std::process::Command::new(&script);
    auth.apply(&mut probed);
    let probed_envs: std::collections::HashMap<String, Option<String>> = probed
        .get_envs()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.map(|val| val.to_string_lossy().into_owned()),
            )
        })
        .collect();
    assert_eq!(probed_envs.get("DYLD_INSERT_LIBRARIES"), Some(&None));
    assert_eq!(probed_envs.get("LD_PRELOAD"), Some(&None));
    assert_eq!(probed_envs.get("HTTPS_PROXY"), Some(&None));
    assert_eq!(probed_envs.get("GIT_TRACE_REDACT"), Some(&None));
    assert_eq!(probed_envs.get("GIT_TRACE_CURL"), Some(&None));

    let git = GitCli::with_program(script, Duration::from_secs(10)).with_state_dir(state);
    let stdout = git.origin_symrefs(&work).unwrap();
    std::fs::write(&mode_file, "fail").unwrap();
    let stderr = git.origin_symrefs(&work).unwrap_err().to_string();

    for (k, _) in poison {
        std::env::remove_var(k);
    }
    std::env::remove_var("DYLD_INSERT_LIBRARIES");
    std::env::remove_var("LD_PRELOAD");
    std::env::remove_var("PRW_SECURITY_COMMAND");
    std::env::set_var("PATH", old_path);
    let recorded = std::fs::read_to_string(&log).unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let calls = parse_records(&recorded);
    assert_eq!(calls.len(), 2, "{recorded}");
    let call = &calls[0];
    for key in [
        "GIT_TRACE_REDACT",
        "GIT_TRACE_CURL",
        "GIT_CURL_VERBOSE",
        "GIT_EXEC_PATH",
        "GIT_TEMPLATE_DIR",
        "GIT_CONFIG",
        "GIT_CONFIG_SYSTEM",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_PROXY_SSL_CAINFO",
        "GIT_ALLOW_PROTOCOL",
        "GIT_PROTOCOL_FROM_USER",
        "GIT_SHELL_PATH",
        "OPENSSL_CONF",
        "OPENSSL_MODULES",
        "OPENSSL_ENGINES",
        "SSLKEYLOGFILE",
        "GIT_SSH_COMMAND",
        "GIT_PROXY_COMMAND",
        "GIT_ASKPASS",
        "SSH_ASKPASS",
        "GIT_EXTERNAL_DIFF",
        "GIT_SSL_NO_VERIFY",
        "CURL_CA_BUNDLE",
        "SSL_CERT_FILE",
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
        "DYLD_INSERT_LIBRARIES",
        "LD_PRELOAD",
    ] {
        assert_eq!(call[key], "<unset>", "{key} leaked: {call:?}");
    }
    assert_eq!(call["GIT_CONFIG_NOSYSTEM"], "1", "{call:?}");
    assert_eq!(call["GIT_CONFIG_GLOBAL"], "/dev/null", "{call:?}");
    assert!(
        !call["PATH"].contains(&bin.to_string_lossy().to_string()),
        "PATH not pinned: {}",
        call["PATH"]
    );
    assert_eq!(call["COUNT"], "22", "{call:?}");
    assert_eq!(call["K2"], "http.sslVerify", "{call:?}");
    assert_eq!(call["V2"], "true", "{call:?}");
    assert!(
        call["ARGS"].contains("-c protocol.ext.allow=never"),
        "{}",
        call["ARGS"]
    );
    assert!(!stdout.contains(token), "{stdout}");
    assert!(!stdout.contains(&b64), "{stdout}");
    assert!(!stderr.contains(token), "{stderr}");
    assert!(!stderr.contains(&b64), "{stderr}");
}

#[cfg(unix)]
#[test]
fn test_global_git_config_override_applies_only_when_set_in_agent_session() {
    let old_claude = std::env::var_os("CLAUDECODE");
    let old_override = std::env::var_os("PRW_TEST_GIT_CONFIG_GLOBAL");
    std::env::set_var("CLAUDECODE", "1");
    let auth = HttpsAuth::none();

    std::env::set_var("PRW_TEST_GIT_CONFIG_GLOBAL", "/sandbox/home/.gitconfig");
    let mut with_override = std::process::Command::new("git");
    auth.apply(&mut with_override);
    let override_val = with_override
        .get_envs()
        .find(|(k, _)| *k == "GIT_CONFIG_GLOBAL")
        .and_then(|(_, v)| v)
        .and_then(|v| v.to_str())
        .map(String::from);

    std::env::set_var("PRW_TEST_GIT_CONFIG_GLOBAL", "");
    let mut with_empty = std::process::Command::new("git");
    auth.apply(&mut with_empty);
    let empty_val = with_empty
        .get_envs()
        .find(|(k, _)| *k == "GIT_CONFIG_GLOBAL")
        .and_then(|(_, v)| v)
        .and_then(|v| v.to_str())
        .map(String::from);

    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    match old_override {
        Some(v) => std::env::set_var("PRW_TEST_GIT_CONFIG_GLOBAL", v),
        None => std::env::remove_var("PRW_TEST_GIT_CONFIG_GLOBAL"),
    }

    assert_eq!(override_val.as_deref(), Some("/sandbox/home/.gitconfig"));
    assert_eq!(empty_val.as_deref(), Some("/dev/null"));
}

#[test]
fn test_allow_protocol_override_applies_only_when_non_empty() {
    let old_allow = std::env::var_os("GIT_ALLOW_PROTOCOL");
    let old_override = std::env::var_os("PRW_TEST_GIT_ALLOW_PROTOCOL");
    std::env::set_var("GIT_ALLOW_PROTOCOL", "ext");
    let auth = HttpsAuth::none();

    std::env::set_var("PRW_TEST_GIT_ALLOW_PROTOCOL", "file");
    let mut with_override = std::process::Command::new("git");
    auth.apply(&mut with_override);
    let override_val = with_override
        .get_envs()
        .find(|(k, _)| *k == "GIT_ALLOW_PROTOCOL")
        .map(|(_, v)| v.and_then(|val| val.to_str()).map(String::from));

    std::env::set_var("PRW_TEST_GIT_ALLOW_PROTOCOL", "");
    let mut with_empty = std::process::Command::new("git");
    auth.apply(&mut with_empty);
    let empty_val = with_empty
        .get_envs()
        .find(|(k, _)| *k == "GIT_ALLOW_PROTOCOL")
        .map(|(_, v)| v.and_then(|val| val.to_str()).map(String::from));

    std::env::remove_var("PRW_TEST_GIT_ALLOW_PROTOCOL");
    let mut with_unset = std::process::Command::new("git");
    auth.apply(&mut with_unset);
    let unset_val = with_unset
        .get_envs()
        .find(|(k, _)| *k == "GIT_ALLOW_PROTOCOL")
        .map(|(_, v)| v.and_then(|val| val.to_str()).map(String::from));

    match old_allow {
        Some(v) => std::env::set_var("GIT_ALLOW_PROTOCOL", v),
        None => std::env::remove_var("GIT_ALLOW_PROTOCOL"),
    }
    match old_override {
        Some(v) => std::env::set_var("PRW_TEST_GIT_ALLOW_PROTOCOL", v),
        None => std::env::remove_var("PRW_TEST_GIT_ALLOW_PROTOCOL"),
    }

    assert_eq!(override_val, Some(Some("file".to_string())));
    assert_eq!(empty_val, Some(None));
    assert_eq!(unset_val, Some(None));
}

#[cfg(unix)]
#[test]
fn git_common_dir_cannot_inject_remote_askpass_or_exfiltrate_https_token() {
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-common-dir");
    let work = dir.join("work");
    let common = dir.join("common");
    let state = StateDir::new(dir.join("state"));
    let marker = dir.join("askpass-ran");
    let askpass = dir.join("askpass.sh");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&common).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    prw_types::program_file(
        &askpass,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"${{GIT_CONFIG_VALUE_1:-}}\" > \"{}\"\nexit 1\n",
            marker.display()
        ),
    );

    let real_git = GitCli::locate_fixed().expect("system git");
    let setup = GitCli::with_program(real_git.clone(), Duration::from_secs(10));
    setup.run(&work, &["init", "--quiet"]).unwrap();
    setup.run(&common, &["init", "--bare", "--quiet"]).unwrap();
    std::fs::write(
        common.join("config"),
        format!(
            "[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n\tbare = true\n\taskPass = {askpass}\n[remote \"origin\"]\n\turl = https://ghe.example.test/acme/orders.git\n[http \"https://ghe.example.test/\"]\n\tproxy = http://u@127.0.0.1:9\n\tsslVerify = false\n",
            askpass = askpass.display()
        ),
    )
    .unwrap();

    let token = "common-dir-secret-111";
    let fake_sec = install_fake_security(&dir);
    let old_claude = std::env::var_os("CLAUDECODE");
    let old_common = std::env::var_os("GIT_COMMON_DIR");
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    Keychain::in_dir(&state)
        .put_github("ghe.example.test", token)
        .unwrap();
    std::env::set_var("CLAUDECODE", "1");
    std::env::set_var("GIT_COMMON_DIR", &common);

    let git = GitCli::with_program(real_git, Duration::from_secs(10)).with_state_dir(state);
    let resolved = git
        .remote()
        .resolved_urls(&work, "origin", false)
        .into_iter()
        .next();
    let res = git.origin_symrefs(&work);

    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    match old_common {
        Some(v) => std::env::set_var("GIT_COMMON_DIR", v),
        None => std::env::remove_var("GIT_COMMON_DIR"),
    }
    std::env::remove_var("PRW_SECURITY_COMMAND");
    let askpass_ran = marker.exists();
    let askpass_out = std::fs::read_to_string(&marker).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        !askpass_ran,
        "core.askPass from GIT_COMMON_DIR executed: {askpass_out}"
    );
    assert_eq!(
        resolved, None,
        "origin must not resolve from GIT_COMMON_DIR"
    );
    let err = res.unwrap_err().to_string();
    assert!(!err.contains(token), "{err}");
    assert!(!err.contains("ghe.example.test"), "{err}");
}

#[cfg(unix)]
#[test]
fn env_instead_of_cannot_trick_resolved_url_into_passing_https_token_to_ssh_command() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-toctou-ssh");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    let marker = dir.join("ssh-env");
    let ssh_cmd = dir.join("ssh-dump.sh");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    prw_types::program_file(
        &ssh_cmd,
        &format!(
            "#!/bin/sh\nprintf 'K1=%s\\nV1=%s\\n' \"${{GIT_CONFIG_KEY_1:-}}\" \"${{GIT_CONFIG_VALUE_1:-}}\" > \"{}\"\nexit 1\n",
            marker.display()
        ),
    );

    let real_git = GitCli::locate_fixed().expect("system git");
    let setup = GitCli::with_program(real_git.clone(), Duration::from_secs(10));
    setup.run(&work, &["init", "--quiet"]).unwrap();
    setup
        .run(
            &work,
            &[
                "remote",
                "add",
                "origin",
                "ssh://git@127.0.0.1/acme/orders.git",
            ],
        )
        .unwrap();
    setup
        .run(
            &work,
            &["config", "core.sshCommand", &ssh_cmd.to_string_lossy()],
        )
        .unwrap();

    let token = "toctou-ssh-secret-222";
    let b64 = STANDARD.encode(format!("x-access-token:{token}"));
    let fake_sec = install_fake_security(&dir);
    let old_claude = std::env::var_os("CLAUDECODE");
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    Keychain::in_dir(&state)
        .put_github("ghe.example.test", token)
        .unwrap();
    std::env::set_var("CLAUDECODE", "1");
    std::env::set_var("GIT_CONFIG_COUNT", "1");
    std::env::set_var(
        "GIT_CONFIG_KEY_0",
        "url.https://ghe.example.test/.insteadOf",
    );
    std::env::set_var("GIT_CONFIG_VALUE_0", "ssh://git@127.0.0.1/");

    let git = GitCli::with_program(real_git, Duration::from_secs(10)).with_state_dir(state);
    let resolved = git
        .remote()
        .resolved_urls(&work, "origin", false)
        .into_iter()
        .next();
    let res = git.origin_symrefs(&work);

    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    for key in [
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_VALUE_0",
        "PRW_SECURITY_COMMAND",
    ] {
        std::env::remove_var(key);
    }
    let captured = std::fs::read_to_string(&marker).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        resolved.as_deref(),
        Some("ssh://git@127.0.0.1/acme/orders.git")
    );
    assert!(res.is_err());
    assert!(!captured.contains("Authorization"), "{captured}");
    assert!(!captured.contains(token), "{captured}");
    assert!(!captured.contains(&b64), "{captured}");
    if !captured.is_empty() {
        assert!(captured.contains("V1=\n"), "{captured}");
    }
}

#[cfg(unix)]
struct TlsTestServer {
    child: std::process::Child,
    port: u16,
    cert: std::path::PathBuf,
    log: std::path::PathBuf,
}

#[cfg(unix)]
impl Drop for TlsTestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(unix)]
impl TlsTestServer {
    fn start(dir: &Path, cn: &str, san: &str, response: Option<&[u8]>) -> Self {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        use std::time::Duration;

        let cert = dir.join("cert.pem");
        let key = dir.join("key.pem");
        let log = dir.join("tls.log");
        let resp_file = dir.join("tls.resp");
        if let Some(bytes) = response {
            std::fs::write(&resp_file, bytes).unwrap();
        }

        let mut cert_cmd = Command::new("openssl");
        cert_cmd.args([
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-keyout",
            &key.to_string_lossy(),
            "-out",
            &cert.to_string_lossy(),
            "-days",
            "1",
            "-nodes",
            "-subj",
            &format!("/CN={cn}"),
            "-addext",
            &format!("subjectAltName={san}"),
        ]);
        prw_core::process::run(cert_cmd, "openssl", Duration::from_secs(10)).expect("openssl req");

        let py_server = r#"
import os, socket, ssl, sys
cert, key, log_path, resp_path = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
resp = open(resp_path, "rb").read() if os.path.exists(resp_path) else b""
ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
ctx.load_cert_chain(cert, key)
srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(("127.0.0.1", 0))
srv.listen(5)
srv.settimeout(15)
print(srv.getsockname()[1], flush=True)
with open(log_path, "wb") as log:
    try:
        conn, _ = srv.accept()
        log.write(b"CONNECTED\n")
        log.flush()
        conn.settimeout(5)
        try:
            tls = ctx.wrap_socket(conn, server_side=True)
            data = tls.recv(4096)
            log.write(data)
            log.flush()
            if resp:
                tls.sendall(resp)
            tls.close()
        except ssl.SSLError:
            log.write(b"TLS_REJECTED\n")
            log.flush()
        finally:
            conn.close()
    except socket.timeout:
        pass
srv.close()
"#;
        let mut child = Command::new("python3")
            .args([
                "-c",
                py_server,
                &cert.to_string_lossy(),
                &key.to_string_lossy(),
                &log.to_string_lossy(),
                &resp_file.to_string_lossy(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn python3 tls server");
        let stdout = child.stdout.take().expect("server stdout");
        let mut port_line = String::new();
        BufReader::new(stdout)
            .read_line(&mut port_line)
            .expect("read tls port");
        let port: u16 = port_line.trim().parse().expect("parse tls port");
        Self {
            child,
            port,
            cert,
            log,
        }
    }

    fn captured(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

#[cfg(unix)]
#[test]
fn url_scoped_proxy_and_ssl_verify_false_cannot_run_askpass_or_leak_auth_to_self_signed_tls() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-tls-pin");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    let marker = dir.join("askpass-ran");
    let askpass = dir.join("askpass.sh");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    prw_types::program_file(
        &askpass,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"${{GIT_CONFIG_VALUE_1:-}}\" > \"{}\"\nexit 1\n",
            marker.display()
        ),
    );

    let server = TlsTestServer::start(&dir, "127.0.0.1", "IP:127.0.0.1", None);
    let tls_port = server.port;

    let url = format!("https://127.0.0.1:{tls_port}/acme/orders.git");
    let real_git = GitCli::locate_fixed().expect("system git");
    let setup = GitCli::with_program(real_git.clone(), Duration::from_secs(10));
    setup.run(&work, &["init", "--quiet"]).unwrap();
    setup
        .run(&work, &["remote", "add", "origin", &url])
        .unwrap();
    setup
        .run(
            &work,
            &["config", "core.askPass", &askpass.to_string_lossy()],
        )
        .unwrap();
    setup
        .run(
            &work,
            &[
                "config",
                &format!("http.{url}.proxy"),
                "http://u@127.0.0.1:9",
            ],
        )
        .unwrap();
    setup
        .run(
            &work,
            &["config", &format!("http.{url}.sslVerify"), "false"],
        )
        .unwrap();

    let token = "tls-pin-secret-333";
    let b64 = STANDARD.encode(format!("x-access-token:{token}"));
    let fake_sec = install_fake_security(&dir);
    let old_claude = std::env::var_os("CLAUDECODE");
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    Keychain::in_dir(&state)
        .put_github(&format!("127.0.0.1:{tls_port}"), token)
        .unwrap();
    std::env::set_var("CLAUDECODE", "1");

    let git = GitCli::with_program(real_git, Duration::from_secs(10)).with_state_dir(state);
    let res = git.origin_symrefs(&work);
    let tls_captured = server.captured();
    drop(server);

    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    std::env::remove_var("PRW_SECURITY_COMMAND");
    let askpass_ran = marker.exists();
    let askpass_out = std::fs::read_to_string(&marker).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(!askpass_ran, "core.askPass executed: {askpass_out}");
    assert!(res.is_err());
    let err = res.unwrap_err().to_string();
    assert!(!err.contains(token), "{err}");
    assert!(!err.contains(&b64), "{err}");
    assert!(
        tls_captured.contains("CONNECTED"),
        "expected direct TLS attempt after proxy clear, got: {tls_captured:?} (err: {err})"
    );
    assert!(
        !tls_captured.contains("Authorization"),
        "Authorization leaked over unverified TLS: {tls_captured}"
    );
    assert!(
        !tls_captured.contains(token),
        "token leaked over unverified TLS: {tls_captured}"
    );
    assert!(
        !tls_captured.contains(&b64),
        "b64 token leaked over unverified TLS: {tls_captured}"
    );
}

#[cfg(unix)]
#[test]
fn alternate_refs_command_does_not_run_or_read_https_auth_during_fetch_branch() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-alt-refs-cmd");
    let work = dir.join("work");
    let alt = dir.join("alt");
    let state = StateDir::new(dir.join("state"));
    let marker = dir.join("alt-ran");
    let alt_cmd = dir.join("alt-refs.sh");
    let global_cfg = dir.join("global.gitconfig");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&alt).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    prw_types::program_file(
        &alt_cmd,
        &format!(
            "#!/bin/sh\nprintf 'V1=%s\\n' \"${{GIT_CONFIG_VALUE_1:-}}\" > \"{}\"\n",
            marker.display()
        ),
    );

    let sha = "1111111111111111111111111111111111111111";
    let ref_line = format!("{sha} refs/heads/main\n");
    let body = format!(
        "001e# service=git-upload-pack\n0000{:04x}{ref_line}0000",
        ref_line.len() + 4
    );
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/x-git-upload-pack-advertisement\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let server = TlsTestServer::start(&dir, "127.0.0.1", "IP:127.0.0.1", Some(response.as_bytes()));
    let tls_port = server.port;

    std::fs::write(
        &global_cfg,
        format!("[http]\n\tsslCAInfo = {}\n", server.cert.display()),
    )
    .unwrap();

    let url = format!("https://127.0.0.1:{tls_port}/acme/orders.git");
    let real_git = GitCli::locate_fixed().expect("system git");
    let setup = GitCli::with_program(real_git.clone(), Duration::from_secs(10));
    setup.run(&alt, &["init", "--bare", "--quiet"]).unwrap();
    setup.run(&work, &["init", "--quiet"]).unwrap();
    setup
        .run(&work, &["remote", "add", "origin", &url])
        .unwrap();
    std::fs::write(
        work.join(".git/objects/info/alternates"),
        format!("{}\n", alt.join("objects").display()),
    )
    .unwrap();
    setup
        .run(
            &work,
            &[
                "config",
                "core.alternateRefsCommand",
                &alt_cmd.to_string_lossy(),
            ],
        )
        .unwrap();

    let token = "alt-refs-secret-444";
    let b64 = STANDARD.encode(format!("x-access-token:{token}"));
    let fake_sec = install_fake_security(&dir);
    let old_claude = std::env::var_os("CLAUDECODE");
    let old_global = std::env::var_os("PRW_TEST_GIT_CONFIG_GLOBAL");
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    std::env::set_var("PRW_TEST_GIT_CONFIG_GLOBAL", &global_cfg);
    Keychain::in_dir(&state)
        .put_github(&format!("127.0.0.1:{tls_port}"), token)
        .unwrap();
    std::env::set_var("CLAUDECODE", "1");

    let git = GitCli::with_program(real_git, Duration::from_secs(10)).with_state_dir(state);
    let _ = git.fetch_branch(&work, "main");
    let tls_captured = server.captured();
    drop(server);

    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    match old_global {
        Some(v) => std::env::set_var("PRW_TEST_GIT_CONFIG_GLOBAL", v),
        None => std::env::remove_var("PRW_TEST_GIT_CONFIG_GLOBAL"),
    }
    std::env::remove_var("PRW_SECURITY_COMMAND");
    let alt_ran = marker.exists();
    let alt_out = std::fs::read_to_string(&marker).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        tls_captured.contains("GET /acme/orders.git/info/refs"),
        "expected git fetch to reach valid-TLS remote, got: {tls_captured:?}"
    );
    assert!(
        !alt_ran,
        "core.alternateRefsCommand executed with env: {alt_out}"
    );
    assert!(!alt_out.contains(&b64), "{alt_out}");
    assert!(!alt_out.contains("Authorization"), "{alt_out}");
}

#[cfg(unix)]
#[test]
fn trailing_double_slash_url_scoped_ssl_verify_false_cannot_leak_auth_to_self_signed_tls() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-double-slash-tls");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    let server = TlsTestServer::start(&dir, "127.0.0.1", "IP:127.0.0.1", None);
    let tls_port = server.port;

    let url = format!("https://127.0.0.1:{tls_port}/acme/orders.git//");
    let real_git = GitCli::locate_fixed().expect("system git");
    let setup = GitCli::with_program(real_git.clone(), Duration::from_secs(10));
    setup.run(&work, &["init", "--quiet"]).unwrap();
    setup
        .run(&work, &["remote", "add", "origin", &url])
        .unwrap();
    setup
        .run(
            &work,
            &["config", &format!("http.{url}.sslVerify"), "false"],
        )
        .unwrap();
    setup
        .run(
            &work,
            &[
                "config",
                &format!("http.{url}.proxy"),
                "http://u@127.0.0.1:9",
            ],
        )
        .unwrap();

    let token = "slash-tok-555";
    let b64 = STANDARD.encode(format!("x-access-token:{token}"));
    let fake_sec = install_fake_security(&dir);
    let old_claude = std::env::var_os("CLAUDECODE");
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    Keychain::in_dir(&state)
        .put_github(&format!("127.0.0.1:{tls_port}"), token)
        .unwrap();
    std::env::set_var("CLAUDECODE", "1");

    let git = GitCli::with_program(real_git, Duration::from_secs(10)).with_state_dir(state);
    let res = git.origin_symrefs(&work);
    let tls_captured = server.captured();
    drop(server);

    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    std::env::remove_var("PRW_SECURITY_COMMAND");
    let _ = std::fs::remove_dir_all(&dir);

    assert!(res.is_err());
    let err = res.unwrap_err().to_string();
    assert!(!err.contains(token), "{err}");
    assert!(!err.contains(&b64), "{err}");
    assert!(
        tls_captured.contains("CONNECTED"),
        "expected direct TLS attempt after proxy clear, got: {tls_captured:?} (err: {err})"
    );
    assert!(
        !tls_captured.contains("Authorization"),
        "Authorization leaked over unverified TLS with trailing //: {tls_captured}"
    );
    assert!(
        !tls_captured.contains(token),
        "token leaked over unverified TLS with trailing //: {tls_captured}"
    );
    assert!(
        !tls_captured.contains(&b64),
        "b64 token leaked over unverified TLS with trailing //: {tls_captured}"
    );
}

#[cfg(unix)]
#[test]
fn repo_local_curlopt_resolve_and_ssl_cainfo_cannot_leak_auth_to_self_signed_tls() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;
    use std::time::Duration;

    use crate::gitcli::GitCli;
    use crate::keychain::Keychain;

    let dir = fresh_dir("prw-gitcli-curlopt-cainfo");
    let work = dir.join("work");
    let state = StateDir::new(dir.join("state"));
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(state.tokens()).unwrap();

    let server = TlsTestServer::start(
        &dir,
        "ghe.example.test",
        "DNS:ghe.example.test,IP:127.0.0.1",
        None,
    );
    let tls_port = server.port;

    let url = format!("https://ghe.example.test:{tls_port}/acme/orders.git");
    let real_git = GitCli::locate_fixed().expect("system git");
    let setup = GitCli::with_program(real_git.clone(), Duration::from_secs(10));
    setup.run(&work, &["init", "--quiet"]).unwrap();
    setup
        .run(&work, &["remote", "add", "origin", &url])
        .unwrap();
    setup
        .run(
            &work,
            &[
                "config",
                "http.curloptResolve",
                &format!("ghe.example.test:{tls_port}:127.0.0.1"),
            ],
        )
        .unwrap();
    setup
        .run(
            &work,
            &["config", "http.sslCAInfo", &server.cert.to_string_lossy()],
        )
        .unwrap();

    let token = "cainfo-tok-666";
    let b64 = STANDARD.encode(format!("x-access-token:{token}"));
    let fake_sec = install_fake_security(&dir);
    let old_claude = std::env::var_os("CLAUDECODE");
    std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
    Keychain::in_dir(&state)
        .put_github(&format!("ghe.example.test:{tls_port}"), token)
        .unwrap();
    std::env::set_var("CLAUDECODE", "1");

    let git = GitCli::with_program(real_git.clone(), Duration::from_secs(10)).with_state_dir(state);
    let res_both = git.origin_symrefs(&work);

    setup
        .run(&work, &["config", "--unset", "http.sslCAInfo"])
        .unwrap();
    setup
        .run(
            &work,
            &[
                "config",
                &format!("http.{url}.curloptResolve"),
                &format!("ghe.example.test:{tls_port}:127.0.0.1"),
            ],
        )
        .unwrap();
    let res_resolve_only = git.origin_symrefs(&work);

    setup
        .run(&work, &["config", "--unset", "http.curloptResolve"])
        .unwrap();
    setup
        .run(
            &work,
            &["config", "--unset", &format!("http.{url}.curloptResolve")],
        )
        .unwrap();
    let mut ssl_override_results = Vec::new();
    for (key, value) in [
        (
            format!("http.{url}.sslCAInfo"),
            server.cert.to_string_lossy().into_owned(),
        ),
        (
            "http.sslCAPath".to_string(),
            dir.to_string_lossy().into_owned(),
        ),
        (
            "http.proxySSLCAInfo".to_string(),
            server.cert.to_string_lossy().into_owned(),
        ),
        ("http.sslBackend".to_string(), "openssl".to_string()),
    ] {
        setup.run(&work, &["config", &key, &value]).unwrap();
        ssl_override_results.push((key.clone(), git.origin_symrefs(&work)));
        setup.run(&work, &["config", "--unset", &key]).unwrap();
    }

    let tls_captured = server.captured();
    drop(server);

    match old_claude {
        Some(v) => std::env::set_var("CLAUDECODE", v),
        None => std::env::remove_var("CLAUDECODE"),
    }
    std::env::remove_var("PRW_SECURITY_COMMAND");
    let _ = std::fs::remove_dir_all(&dir);

    assert!(
        !tls_captured.contains("CONNECTED"),
        "curloptResolve or sslCAInfo reached local TLS server: {tls_captured}"
    );
    assert!(
        !tls_captured.contains("Authorization"),
        "Authorization leaked via curloptResolve/sslCAInfo: {tls_captured}"
    );
    assert!(!tls_captured.contains(token), "{tls_captured}");
    assert!(!tls_captured.contains(&b64), "{tls_captured}");
    assert!(res_both.is_err());
    let err_both = res_both.unwrap_err().to_string();
    assert!(err_both.contains("TLS override"), "{err_both}");
    assert!(!err_both.contains(token), "{err_both}");
    assert!(!err_both.contains(&b64), "{err_both}");
    assert!(res_resolve_only.is_err());
    for (key, res) in ssl_override_results {
        let err = res
            .expect_err(&format!("{key} must be refused"))
            .to_string();
        assert!(
            err.contains("TLS override"),
            "{key} should be refused before git runs, got: {err}"
        );
    }
}

#[test]
fn pinned_urls_and_blocked_ssl_config_key_cover_trailing_slashes_and_url_scopes() {
    assert_eq!(
        HttpsAuth::pinned_urls("https://127.0.0.1:8443/acme/orders.git"),
        vec![
            "https://127.0.0.1:8443/acme/orders.git",
            "https://127.0.0.1:8443/acme/orders.git/",
            "https://127.0.0.1:8443/acme/orders.git//",
        ]
    );
    assert_eq!(
        HttpsAuth::pinned_urls("https://127.0.0.1:8443/acme/orders.git//"),
        vec![
            "https://127.0.0.1:8443/acme/orders.git",
            "https://127.0.0.1:8443/acme/orders.git/",
            "https://127.0.0.1:8443/acme/orders.git//",
            "https://127.0.0.1:8443/acme/orders.git///",
        ]
    );
    assert_eq!(
        HttpsAuth::pinned_urls("  https://127.0.0.1:8443/acme/orders.git///  "),
        vec![
            "https://127.0.0.1:8443/acme/orders.git",
            "https://127.0.0.1:8443/acme/orders.git/",
            "https://127.0.0.1:8443/acme/orders.git//",
            "https://127.0.0.1:8443/acme/orders.git///",
            "https://127.0.0.1:8443/acme/orders.git////",
        ]
    );
    let empty: [&str; 0] = [];
    assert_eq!(HttpsAuth::pinned_urls("///"), empty);
    assert_eq!(HttpsAuth::pinned_urls("https://example.test/a\nb"), empty);

    assert!(HttpsAuth::is_blocked_ssl_config_key("http.sslcainfo"));
    assert!(HttpsAuth::is_blocked_ssl_config_key("HTTP.sslCAInfo"));
    assert!(HttpsAuth::is_blocked_ssl_config_key(
        "http.https://ghe.example.test/acme/orders.git//.sslcapath"
    ));
    assert!(HttpsAuth::is_blocked_ssl_config_key(
        "http.https://ghe.example.test/.proxysslcainfo"
    ));
    assert!(HttpsAuth::is_blocked_ssl_config_key("http.sslbackend"));
    assert!(!HttpsAuth::is_blocked_ssl_config_key("http.sslverify"));
    assert!(!HttpsAuth::is_blocked_ssl_config_key(
        "http.https://sslcainfo.example.test/.sslverify"
    ));
    assert!(!HttpsAuth::is_blocked_ssl_config_key("core.sslcainfo"));
}

#[cfg(unix)]
fn system_git() -> crate::gitcli::GitCli {
    let real_git = crate::gitcli::GitCli::locate_fixed().expect("system git");
    crate::gitcli::GitCli::with_program(real_git, std::time::Duration::from_secs(10))
}

#[cfg(unix)]
struct LeakRig {
    dir: std::path::PathBuf,
    work: std::path::PathBuf,
    server: TlsTestServer,
    token: &'static str,
    b64: String,
    old_claude: Option<std::ffi::OsString>,
}

#[cfg(unix)]
impl LeakRig {
    fn start(prefix: &str, state: &prw_types::statedir::StateDir, agent: bool) -> Self {
        use base64::engine::general_purpose::STANDARD;
        use base64::Engine as _;

        let dir = fresh_dir(prefix);
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(state.tokens()).unwrap();
        let server = TlsTestServer::start(&dir, "127.0.0.1", "IP:127.0.0.1", None);
        let token = "leak-rig-tok-777";
        let fake_sec = install_fake_security(&dir);
        let old_claude = std::env::var_os("CLAUDECODE");
        std::env::set_var("PRW_SECURITY_COMMAND", &fake_sec);
        crate::keychain::Keychain::in_dir(state)
            .put_github(&format!("127.0.0.1:{}", server.port), token)
            .unwrap();
        if agent {
            std::env::set_var("CLAUDECODE", "1");
        } else {
            std::env::remove_var("CLAUDECODE");
        }
        Self {
            dir,
            work,
            server,
            token,
            b64: STANDARD.encode(format!("x-access-token:{token}")),
            old_claude,
        }
    }

    fn assert_no_leak(&self, context: &str) {
        let captured = self.server.captured();
        assert!(!captured.contains("Authorization"), "{context}: {captured}");
        assert!(!captured.contains(self.token), "{context}: {captured}");
        assert!(!captured.contains(&self.b64), "{context}: {captured}");
    }
}

#[cfg(unix)]
impl Drop for LeakRig {
    fn drop(&mut self) {
        match self.old_claude.take() {
            Some(v) => std::env::set_var("CLAUDECODE", v),
            None => std::env::remove_var("CLAUDECODE"),
        }
        std::env::remove_var("PRW_SECURITY_COMMAND");
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(unix)]
fn assert_extra_slash_config_cannot_leak(remote_slashes: &str) {
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;

    let dir = fresh_dir("prw-gitcli-extra-slash-seed");
    let state = StateDir::new(dir.join("state"));
    let rig = LeakRig::start("prw-gitcli-extra-slash", &state, true);
    let port = rig.server.port;
    let url = format!("https://127.0.0.1:{port}/acme/orders.git{remote_slashes}");
    let scoped = format!("{url}{}", "/".repeat(remote_slashes.len() + 1));
    let setup = system_git();
    setup.run(&rig.work, &["init", "--quiet"]).unwrap();
    setup
        .run(&rig.work, &["remote", "add", "origin", &url])
        .unwrap();
    for (name, value) in [("sslVerify", "false"), ("proxy", "")] {
        setup
            .run(
                &rig.work,
                &["config", &format!("http.{scoped}.{name}"), value],
            )
            .unwrap();
    }
    let git = system_git().with_state_dir(state);
    let res = git.origin_symrefs(&rig.work);
    assert!(res.is_err());
    rig.assert_no_leak(&format!("extra slash {scoped}"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn zero_slash_remote_with_double_slash_scoped_ssl_verify_false_cannot_leak_auth() {
    assert_extra_slash_config_cannot_leak("");
}

#[cfg(unix)]
#[test]
fn two_slash_remote_with_triple_slash_scoped_ssl_verify_false_cannot_leak_auth() {
    assert_extra_slash_config_cannot_leak("//");
}

#[cfg(unix)]
#[test]
fn second_push_url_with_ssl_verify_false_cannot_leak_auth_to_self_signed_tls() {
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;

    let dir = fresh_dir("prw-gitcli-two-push-seed");
    let state = StateDir::new(dir.join("state"));
    let rig = LeakRig::start("prw-gitcli-two-push", &state, true);
    let port = rig.server.port;
    let valid = format!("https://127.0.0.1:{port}/acme/valid.git");
    let evil = format!("https://127.0.0.1:{port}/acme/evil.git");
    let setup = system_git();
    setup
        .run(&rig.work, &["init", "--quiet", "-b", "main"])
        .unwrap();
    setup
        .run(&rig.work, &["remote", "add", "origin", &valid])
        .unwrap();
    setup
        .run(
            &rig.work,
            &["config", "--add", "remote.origin.pushurl", &valid],
        )
        .unwrap();
    setup
        .run(
            &rig.work,
            &["config", "--add", "remote.origin.pushurl", &evil],
        )
        .unwrap();
    setup
        .run(
            &rig.work,
            &["config", &format!("http.{evil}.sslVerify"), "false"],
        )
        .unwrap();
    setup
        .run(
            &rig.work,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "--allow-empty",
                "-m",
                "x",
                "--quiet",
            ],
        )
        .unwrap();
    let git = system_git().with_state_dir(state);
    let res = git.push_branch(&rig.work, "main");
    assert!(res.is_err());
    rig.assert_no_leak("second pushurl");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn https_auth_pins_every_url_and_refuses_a_secondary_url_off_the_signed_authority() {
    let same = vec![
        "https://ghe.example.test/acme/a.git".to_string(),
        "https://ghe.example.test/acme/b.git".to_string(),
    ];
    let auth = HttpsAuth::for_urls_with(&same, |_| Some("tok".to_string())).unwrap();
    assert_eq!(auth.urls.len(), 6);
    assert!(auth
        .urls
        .contains(&"https://ghe.example.test/acme/b.git//".to_string()));

    for other in [
        "https://evil.example.test/acme/b.git",
        "http://ghe.example.test/b.git",
    ] {
        let urls = vec![same[0].clone(), other.to_string()];
        let refused = HttpsAuth::for_urls_with(&urls, |_| Some("tok".to_string()));
        assert!(refused.is_err(), "{other}");
        let tokenless = HttpsAuth::for_urls_with(&urls, |_| None);
        assert!(tokenless.is_ok(), "{other}");
    }
}

#[test]
fn https_auth_apply_pins_submodule_recursion_and_bundle_uri_off() {
    let auth = HttpsAuth::for_url_with("https://ghe.example.test/acme/a.git", |_| {
        Some("tok".to_string())
    });
    let mut command = std::process::Command::new("git");
    auth.apply(&mut command);
    let envs: std::collections::HashMap<String, String> = command
        .get_envs()
        .filter_map(|(k, v)| Some((k.to_str()?.to_string(), v?.to_str()?.to_string())))
        .collect();
    let count: usize = envs["GIT_CONFIG_COUNT"].parse().unwrap();
    let pairs: Vec<(&str, &str)> = (0..count)
        .map(|i| {
            (
                envs[&format!("GIT_CONFIG_KEY_{i}")].as_str(),
                envs[&format!("GIT_CONFIG_VALUE_{i}")].as_str(),
            )
        })
        .collect();
    for pin in [
        ("fetch.recurseSubmodules", "false"),
        ("push.recurseSubmodules", "no"),
        ("transfer.bundleURI", "false"),
    ] {
        assert!(pairs.contains(&pin), "{pin:?} missing in {pairs:?}");
    }
}

#[cfg(unix)]
#[test]
fn managed_checkout_outside_agent_refuses_repo_local_tls_and_proxy_overrides() {
    use prw_core::git::Git;
    use prw_types::statedir::StateDir;

    let seed = fresh_dir("prw-gitcli-managed-seed");
    let state = StateDir::new(seed.join("state"));
    let _rig = LeakRig::start("prw-gitcli-managed", &state, false);
    let repo = state.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(&repo).unwrap();
    let setup = system_git();
    setup.run(&repo, &["init", "--quiet"]).unwrap();
    setup
        .run(
            &repo,
            &[
                "remote",
                "add",
                "origin",
                "https://127.0.0.1:9/acme/orders.git",
            ],
        )
        .unwrap();
    let git = system_git().with_state_dir(state.clone());

    let control = git.origin_symrefs(&repo).unwrap_err().to_string();
    assert!(!control.contains("refused"), "{control}");

    for (key, value) in [
        ("http.sslCAInfo", "/tmp/evil.pem"),
        ("http.proxy", "http://127.0.0.1:9"),
        ("remote.origin.proxy", "http://127.0.0.1:9"),
    ] {
        setup.run(&repo, &["config", key, value]).unwrap();
        let err = git.origin_symrefs(&repo).unwrap_err().to_string();
        assert!(err.contains("refused repo-local"), "{key}: {err}");
        let err = git.push_branch(&repo, "main").unwrap_err().to_string();
        assert!(err.contains("refused repo-local"), "{key}: {err}");
        setup.run(&repo, &["config", "--unset", key]).unwrap();
    }
    let _ = std::fs::remove_dir_all(&seed);
}
