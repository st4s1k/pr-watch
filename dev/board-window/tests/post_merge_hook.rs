// dev-git-hook as post-merge (githooks.rs): a pull that brings commits saying "Live after prw-dev run setup <parts>" runs those
// parts by itself, once, in the main checkout only (2026-11-02 and 2026-11-07 the parts ran 54 and 24 minutes late), and
// one that changes dev/board-window builds the program. The real hook runs inside real merges of a temp clone whose
// prw-dev is a script that only writes down its arguments.
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// da902b426's message with the mark of today (it said "Live after dev/setup.sh"): the line sits in the middle of a paragraph
const DA902: &str = "The dev tools move to Rust: the runner, run-queue.sh, setup and the git hooks become Rust commands, with no TypeScript or shell left\n\n\
Part 1 of 8. The three git hooks and the two SonarQube scripts are Rust now, with the same words, exit codes and files.\n\n\
Live after prw-dev run setup board githooks. Until it runs, git finds no hook. A commit then keeps its attribution line, and a push to main is not held. DECISIONS.md and WORK.md still name the old paths, and both are outside dev/\n\n\
Sonar: skipped, scan failed on the plugin-types tsconfig\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A temp clone on main with the hook linked as post-merge, a fake program at its place, and a branch `topic` to merge
struct Clone {
    repo: PathBuf,
}

impl Clone {
    fn new(name: &str) -> Clone {
        let repo = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("post-merge-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("dev/state/git-hooks")).unwrap();
        std::os::unix::fs::symlink(
            env!("CARGO_BIN_EXE_dev-git-hook"),
            repo.join("dev/state/git-hooks/post-merge"),
        )
        .unwrap();
        let program = repo.join("dev/board-window/target/release/prw-dev");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(
            &program,
            format!(
                "#!/bin/sh\necho \"$@\" | tee -a '{}'\n",
                repo.join("dev/state/ran.txt").display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(
            &repo,
            &[
                "config",
                "core.hooksPath",
                repo.join("dev/state/git-hooks").to_str().unwrap(),
            ],
        );
        std::fs::write(
            repo.join(".gitignore"),
            "dev/state/\ndev/board-window/target/\n",
        )
        .unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "first"]);
        git(&repo, &["branch", "topic"]);
        Clone { repo }
    }

    /// Commits on `topic` (one per message, each a new file f<n>), then fast-forwards `at` to it
    fn pull(&self, messages: &[&str], at: &Path) {
        let files: Vec<String> = (0..messages.len()).map(|n| format!("f{n}")).collect();
        let commits: Vec<(&str, &str)> = messages
            .iter()
            .copied()
            .zip(files.iter().map(String::as_str))
            .collect();
        self.pull_files(&commits, at);
    }

    /// The same with each commit's file named
    fn pull_files(&self, commits: &[(&str, &str)], at: &Path) {
        for (message, file) in commits {
            let on = self.repo.join(".git/topic-work");
            let _ = std::fs::remove_dir_all(&on);
            git(
                &self.repo,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "--detach",
                    on.to_str().unwrap(),
                    "topic",
                ],
            );
            std::fs::create_dir_all(on.join(file).parent().unwrap()).unwrap();
            std::fs::write(on.join(file), "x").unwrap();
            git(&on, &["add", "."]);
            git(&on, &["commit", "-q", "-m", message]);
            let sha = git(&on, &["rev-parse", "HEAD"]);
            git(&self.repo, &["branch", "-f", "topic", &sha]);
            git(
                &self.repo,
                &["worktree", "remove", "--force", on.to_str().unwrap()],
            );
        }
        git(at, &["merge", "--ff-only", "-q", "topic"]);
    }

    fn short(&self) -> String {
        git(&self.repo, &["rev-parse", "--short", "HEAD"])
    }

    fn ran(&self) -> Vec<String> {
        // the parts start detached: wait for the log of a run, then a moment for its last line
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && !self.repo.join("dev/state/ran.txt").exists() {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::fs::read_to_string(self.repo.join("dev/state/ran.txt"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    /// No run, after giving a wrong one time to show up
    fn never_ran(&self) -> bool {
        std::thread::sleep(Duration::from_millis(700));
        !self.repo.join("dev/state/ran.txt").exists()
            && !self.repo.join("dev/state/live-after.log").exists()
    }
}

#[test]
fn a_mark_in_the_middle_of_a_paragraph_runs_board_and_githooks() {
    let c = Clone::new("real");
    c.pull(&[DA902], &c.repo);
    assert_eq!(
        c.ran(),
        [format!("run live-after {} board githooks", c.short())]
    );
    let log = std::fs::read_to_string(c.repo.join("dev/state/live-after.log")).unwrap();
    assert!(log.contains("board githooks"), "{log}");
}

#[test]
fn two_commits_naming_one_part_run_it_once_in_order() {
    let c = Clone::new("twice");
    c.pull(
        &[
            "one\n\nLive after prw-dev run setup githooks",
            "two\n\nLive after prw-dev run setup board githooks",
        ],
        &c.repo,
    );
    assert_eq!(
        c.ran(),
        [format!("run live-after {} githooks board", c.short())]
    );
}

#[test]
fn no_line_runs_nothing() {
    let c = Clone::new("none");
    c.pull(
        &["a plain commit\n\nLive after nothing at all", "another"],
        &c.repo,
    );
    assert!(c.never_ran());
}

#[test]
fn a_window_change_with_no_line_builds() {
    let c = Clone::new("window");
    c.pull_files(&[("a plain commit", "dev/board-window/x")], &c.repo);
    assert_eq!(
        c.ran(),
        [format!("run live-after {}", c.short())],
        "no parts: the program is built, no setup"
    );
}

#[test]
fn a_worktree_runs_nothing() {
    let c = Clone::new("worktree");
    let wt = c.repo.join(".git/other-work");
    git(
        &c.repo,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            wt.to_str().unwrap(),
            "main",
        ],
    );
    c.pull(&["x\n\nLive after prw-dev run setup board"], &wt);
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
    git(
        &c.repo,
        &[
            "commit",
            "-q",
            "-m",
            "m\n\nLive after prw-dev run setup board",
        ],
    );
    let short = git(&c.repo, &["rev-parse", "--short", "HEAD"]);
    let out = Command::new(env!("CARGO_BIN_EXE_dev-git-hook"))
        .arg0("post-merge")
        .current_dir(&c.repo)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let log = c.repo.join("dev/state/live-after.log");
    assert_eq!(
        said.trim_end(),
        format!(
            "live-after: running prw-dev run setup board ({short}), output in {}",
            log.display()
        )
    );
    assert_eq!(c.ran(), [format!("run live-after {short} board")]);
}

#[test]
fn the_hook_starts_the_program_for_its_own_tools_folder() {
    let c = Clone::new("own-folder");
    let program = c.repo.join("dev/board-window/target/release/prw-dev");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\necho \"$PR_WATCH_TOOLS\" > '{}'\n",
            c.repo.join("dev/state/ran.txt").display()
        ),
    )
    .unwrap();
    let on = c.repo.join(".git/topic-work");
    git(
        &c.repo,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            on.to_str().unwrap(),
            "topic",
        ],
    );
    std::fs::write(on.join("f"), "x").unwrap();
    git(&on, &["add", "."]);
    git(
        &on,
        &[
            "commit",
            "-q",
            "-m",
            "x\n\nLive after prw-dev run setup board",
        ],
    );
    git(
        &c.repo,
        &["branch", "-f", "topic", &git(&on, &["rev-parse", "HEAD"])],
    );
    git(
        &c.repo,
        &["worktree", "remove", "--force", on.to_str().unwrap()],
    );
    let merged = Command::new("git")
        .arg("-C")
        .arg(&c.repo)
        .args(["merge", "--ff-only", "-q", "topic"])
        .env("PR_WATCH_TOOLS", "/another/dev")
        .status()
        .unwrap();
    assert!(merged.success());
    assert_eq!(
        c.ran(),
        [c.repo.join("dev").display().to_string()],
        "a pull from a process that names another folder"
    );
}

/// `prw-dev run live-after` in a made-up home: its cargo ends with `cargo`'s code, and the built program is the Clone's fake
fn live_after(c: &Clone, cargo: i32, words: &[&str]) -> (Option<i32>, String) {
    let home = c.repo.join("home");
    std::fs::create_dir_all(home.join(".cargo/bin")).unwrap();
    std::fs::write(
        home.join(".cargo/bin/cargo"),
        format!("#!/bin/sh\necho 'cargo says' >&2\nexit {cargo}\n"),
    )
    .unwrap();
    std::fs::set_permissions(
        home.join(".cargo/bin/cargo"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let mut program = Command::new(env!("CARGO_BIN_EXE_prw-dev"));
    program
        .args(["run", "live-after", "abc1234"])
        .args(words)
        .env("HOME", &home)
        .env("PR_WATCH_TOOLS", c.repo.join("dev"));
    let out = program.output().unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

#[test]
fn live_after_builds_first_and_a_failed_build_runs_no_setup() {
    let c = Clone::new("live-after");
    let (code, said) = live_after(&c, 1, &["board"]);
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("cargo says")
            && said.contains(" abc1234: build, then prw-dev run setup board =="),
        "{said}"
    );
    assert!(
        !c.repo.join("dev/state/ran.txt").exists(),
        "no setup by the old program"
    );
    let (code, said) = live_after(&c, 0, &[]);
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains(" abc1234: build ==") && !said.contains("setup"),
        "{said}"
    );
    assert!(
        !c.repo.join("dev/state/ran.txt").exists(),
        "no part: the build alone"
    );
    assert_eq!(live_after(&c, 0, &["board", "hooks"]).0, Some(0));
    assert_eq!(c.ran(), ["run setup board hooks"]);
}
