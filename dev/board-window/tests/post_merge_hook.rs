// dev-git-hook as post-merge (githooks.rs): a pull that brings commits saying "Live after dev/setup.sh <parts>" runs those
// parts by itself, once, in the main checkout only (2026-11-02 and 2026-11-07 the parts ran 54 and 24 minutes late). The
// real program runs inside real merges of a temp clone whose dev/setup.sh only writes down its arguments.
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// da902b426's real message: the line sits in the middle of a paragraph
const DA902: &str = "The dev tools move to Rust: the runner, run-queue.sh, setup and the git hooks become Rust commands, with no TypeScript or shell left\n\n\
Part 1 of 8. The three git hooks and the two SonarQube scripts are Rust now, with the same words, exit codes and files.\n\n\
Live after dev/setup.sh board githooks. Until it runs, git finds no hook. A commit then keeps its attribution line, and a push to main is not held. DECISIONS.md and tests/strings.sh still name the old paths, and both are outside dev/.\n\n\
Sonar: skipped, scan failed on the plugin-types tsconfig\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A temp clone on main with the hook linked as post-merge, a fake dev/setup.sh, and a branch `topic` to merge
struct Clone {
    repo: PathBuf,
}

impl Clone {
    fn new(name: &str) -> Clone {
        let repo = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("post-merge-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("dev/state/git-hooks")).unwrap();
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_dev-git-hook"), repo.join("dev/state/git-hooks/post-merge")).unwrap();
        std::fs::write(repo.join("dev/setup.sh"), "#!/bin/sh\necho \"$@\" >> \"$(dirname \"$0\")/state/ran.txt\"\n").unwrap();
        std::fs::set_permissions(repo.join("dev/setup.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "core.hooksPath", repo.join("dev/state/git-hooks").to_str().unwrap()]);
        std::fs::write(repo.join(".gitignore"), "dev/state/\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "first"]);
        git(&repo, &["branch", "topic"]);
        Clone { repo }
    }

    /// Commits on `topic` (one per message), then fast-forwards `at` to it; the hook's stdout
    fn pull(&self, messages: &[&str], at: &Path) -> String {
        for (n, message) in messages.iter().enumerate() {
            let file = format!("f{n}");
            let on = self.repo.join(".git/topic-work");
            let _ = std::fs::remove_dir_all(&on);
            git(&self.repo, &["worktree", "add", "-q", "--detach", on.to_str().unwrap(), "topic"]);
            std::fs::write(on.join(&file), "x").unwrap();
            git(&on, &["add", "."]);
            git(&on, &["commit", "-q", "-m", message]);
            let sha = git(&on, &["rev-parse", "HEAD"]);
            git(&self.repo, &["branch", "-f", "topic", &sha]);
            git(&self.repo, &["worktree", "remove", "--force", on.to_str().unwrap()]);
        }
        git(at, &["merge", "--ff-only", "-q", "topic"]);
        String::new()
    }

    fn ran(&self) -> Vec<String> {
        // the parts start detached: wait for the log of a run, then a moment for its last line
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && !self.repo.join("dev/state/ran.txt").exists() {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::fs::read_to_string(self.repo.join("dev/state/ran.txt")).unwrap_or_default().lines().map(String::from).collect()
    }

    /// No run, after giving a wrong one time to show up
    fn never_ran(&self) -> bool {
        std::thread::sleep(Duration::from_millis(700));
        !self.repo.join("dev/state/ran.txt").exists() && !self.repo.join("dev/state/live-after.log").exists()
    }
}

#[test]
fn da902b426s_real_message_runs_board_and_githooks() {
    let c = Clone::new("real");
    c.pull(&[DA902], &c.repo);
    assert_eq!(c.ran(), ["board githooks"]);
    let log = std::fs::read_to_string(c.repo.join("dev/state/live-after.log")).unwrap();
    assert!(log.contains("board githooks"), "{log}");
}

#[test]
fn two_commits_naming_one_part_run_it_once_in_order() {
    let c = Clone::new("twice");
    c.pull(&["one\n\nLive after dev/setup.sh githooks", "two\n\nLive after dev/setup.sh board githooks"], &c.repo);
    assert_eq!(c.ran(), ["githooks board"]);
}

#[test]
fn no_line_runs_nothing() {
    let c = Clone::new("none");
    c.pull(&["a plain commit\n\nLive after nothing at all", "another"], &c.repo);
    assert!(c.never_ran());
}

#[test]
fn a_worktree_runs_nothing() {
    let c = Clone::new("worktree");
    let wt = c.repo.join(".git/other-work");
    git(&c.repo, &["worktree", "add", "-q", "--detach", wt.to_str().unwrap(), "main"]);
    c.pull(&["x\n\nLive after dev/setup.sh board"], &wt);
    assert!(c.never_ran());
}

#[test]
fn the_hook_says_the_parts_the_sha_and_the_log_in_one_line() {
    let c = Clone::new("said");
    let out = Command::new(env!("CARGO_BIN_EXE_dev-git-hook"))
        .arg0("post-merge")
        .current_dir(&c.repo)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(out.stdout.is_empty(), "no parts, no word");
    git(&c.repo, &["update-ref", "ORIG_HEAD", "HEAD"]);
    std::fs::write(c.repo.join("g"), "x").unwrap();
    git(&c.repo, &["add", "."]);
    git(&c.repo, &["commit", "-q", "-m", "m\n\nLive after dev/setup.sh board"]);
    let short = git(&c.repo, &["rev-parse", "--short", "HEAD"]);
    let out = Command::new(env!("CARGO_BIN_EXE_dev-git-hook")).arg0("post-merge").current_dir(&c.repo).output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let log = c.repo.join("dev/state/live-after.log");
    assert_eq!(said.trim_end(), format!("live-after: running dev/setup.sh board ({short}), output in {}", log.display()));
    assert_eq!(c.ran(), ["board"]);
}
