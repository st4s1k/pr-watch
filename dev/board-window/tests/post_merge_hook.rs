use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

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

    fn pull(&self, messages: &[&str], at: &Path) {
        let files: Vec<String> = (0..messages.len()).map(|n| format!("f{n}")).collect();
        let commits: Vec<(&str, &str)> = messages
            .iter()
            .copied()
            .zip(files.iter().map(String::as_str))
            .collect();
        self.pull_files(&commits, at);
    }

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
        let path = self.repo.join("dev/state/ran.txt");
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if text.contains('\n') || Instant::now() >= end {
                return text.lines().map(String::from).collect();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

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
fn a_setup_part_change_with_no_line_runs_that_part() {
    let c = Clone::new("setup-part");
    c.pull_files(
        &[(
            "update launch agent",
            "dev/board-window/src/cmds/devsetup/agent.rs",
        )],
        &c.repo,
    );
    assert_eq!(c.ran(), [format!("run live-after {} agent", c.short())]);
}

#[test]
fn an_unsafe_or_test_devsetup_change_with_no_line_runs_no_part() {
    let c = Clone::new("unsafe-setup");
    c.pull_files(
        &[
            (
                "state change",
                "dev/board-window/src/cmds/devsetup/folders.rs",
            ),
            (
                "agent test",
                "dev/board-window/src/cmds/devsetup/tests/agent.rs",
            ),
        ],
        &c.repo,
    );
    assert_eq!(
        c.ran(),
        [format!("run live-after {}", c.short())],
        "unsafe state part and test files do not auto-run setup"
    );
}

#[test]
fn a_live_after_line_and_changed_part_run_each_part_once() {
    let c = Clone::new("live-after-and-part");
    c.pull_files(
        &[(
            "update agent\n\nLive after prw-dev run setup hooks agent",
            "dev/board-window/src/cmds/devsetup/agent.rs",
        )],
        &c.repo,
    );
    assert_eq!(
        c.ran(),
        [format!("run live-after {} hooks agent", c.short())]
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

fn live_after(c: &Clone, cargo: i32, words: &[&str]) -> (Option<i32>, String) {
    let home = c.repo.join("home");
    std::fs::create_dir_all(home.join(".cargo/bin")).unwrap();
    std::fs::write(
        home.join(".cargo/bin/cargo"),
        format!("#!/bin/sh\necho 'cargo says wrapper='$RUSTC_WRAPPER >&2\nexit {cargo}\n"),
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
        .env_remove("RUSTC_WRAPPER")
        .env_remove("CARGO_HOME")
        .env_remove("PR_WATCH_DEV_HOME")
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
        said.contains(" abc1234: build ==") && !said.contains(", then prw-dev run setup"),
        "{said}"
    );
    assert!(
        !c.repo.join("dev/state/ran.txt").exists(),
        "no part: the build alone"
    );
    assert_eq!(live_after(&c, 0, &["board", "hooks"]).0, Some(0));
    assert_eq!(c.ran(), ["run setup board hooks"]);
}

#[test]
fn live_after_builds_with_the_compiler_wrapper_only_when_it_is_installed() {
    let c = Clone::new("live-after-wrapper");
    let (_, said) = live_after(&c, 1, &[]);
    assert!(said.contains("cargo says wrapper=\n"), "{said}");
    let program = prw_dev::cmds::devsetup::compilers::CompilerLimit::installed(&c.repo.join("dev"));
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, "").unwrap();
    let (_, said) = live_after(&c, 1, &[]);
    assert!(
        said.contains(&format!("cargo says wrapper={}\n", program.display())),
        "{said}"
    );
}

#[test]
fn a_change_to_the_wrapper_crate_runs_the_board_part() {
    let c = Clone::new("wrapper-part");
    c.pull_files(&[("slot count", "dev/cargo-slot/src/slots.rs")], &c.repo);
    assert_eq!(c.ran(), [format!("run live-after {} board", c.short())]);
}

#[test]
fn live_after_names_no_part_to_set_up_with_or_without_the_sweeper() {
    let c = Clone::new("live-after-sweeper");
    let (_, without) = live_after(&c, 0, &[]);
    assert!(
        without.contains("cargo-sweep is not installed")
            && !without.contains(", then prw-dev run setup"),
        "{without}"
    );
    let sweeper = c.repo.join("home/.cargo/bin/cargo-sweep");
    std::fs::write(&sweeper, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(
        &sweeper,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let (code, with) = live_after(&c, 0, &[]);
    assert_eq!(code, Some(0), "{with}");
    assert!(
        !with.contains("cargo-sweep is not installed")
            && !with.contains(", then prw-dev run setup"),
        "{with}"
    );
}
