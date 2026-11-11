//! `bin/release.sh` without Python (the maintainer, 2026-11-02: "The Python goes"): it cuts a release from a clone of a
//! local bare remote with a stub `gh` that records its calls, and it refuses a version or a changelog that is not
//! ready before it pushes anything. Unix only: the script is bash and the dev runner cuts releases on this Mac.
#![cfg(unix)]
use crate::common::PRW;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use testkit::Sandbox;

const CHANGES: &str = "# Changelog\n\n## Unreleased\n\n### A new thing\n\n- **Added** The thing.\n\n## v1.0.0 · 2026-01-01\n\n### Before\n\n- **Added** Before.\n";

fn git(folder: &Path, args: &[&str]) -> Output {
    let out = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

/// An executable bash script at `path`.
fn program(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/bash\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Everything a run printed, stdout then stderr.
fn printed(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A clone of a bare remote, level with it: `bin/release.sh` as it is in the repo, CHANGELOG.md `changes`, the tag
/// `v1.0.0`. Beside it a `gh` that answers `auth status` and records every call in `gh.log`.
struct World {
    s: Sandbox,
    work: PathBuf,
    remote: PathBuf,
}

impl World {
    fn new(changes: &str) -> World {
        let s = Sandbox::new(PRW);
        let remote = s.root().join("remote.git");
        let work = s.root().join("work");
        git(
            s.root(),
            &["init", "-q", "--bare", "-b", "main", "remote.git"],
        );
        git(s.root(), &["clone", "-q", "remote.git", "work"]);
        fs::create_dir_all(work.join("bin")).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh"),
            work.join("bin/release.sh"),
        )
        .unwrap();
        // the desktop app's build, as far as the cut looks: the four files the updater takes
        program(
            &work.join("bin/build-app.sh"),
            "v=$2 out=$4\nfor f in PR-Watch-$v.dmg PR-Watch-$v.zip PR-Watch-$v.zip.sha256 prw-$v; do \
             echo built > \"$out/$f\"; done\n",
        );
        fs::write(work.join("CHANGELOG.md"), changes).unwrap();
        git(&work, &["checkout", "-q", "-B", "main"]);
        git(&work, &["add", "."]);
        git(&work, &["commit", "-q", "-m", "first"]);
        git(&work, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);
        git(&work, &["push", "-q", "-u", "origin", "main", "v1.0.0"]);
        let stub = s.root().join("stub");
        fs::create_dir_all(&stub).unwrap();
        // gh fails its call `$GH_FAIL` ("release upload") the first `$GH_FAIL_TIMES` times, as when GitHub drops
        program(
            &stub.join("gh"),
            &format!(
                "echo \"$*\" >> \"{log}\"\n[ \"$1 $2\" = \"release create\" ] && for a in \"$@\"; do \
                 [ \"$prev\" = --notes-file ] && cat \"$a\" >> \"{log}\"; prev=$a; done\n\
                 [ \"$1 $2\" = \"${{GH_FAIL:-}}\" ] || exit 0\nn=$(cat \"{count}\" 2>/dev/null || echo 0)\n\
                 [ \"$n\" -lt \"${{GH_FAIL_TIMES:-0}}\" ] || exit 0\necho $((n + 1)) > \"{count}\"\n\
                 echo 'no such host' >&2\nexit 1\n",
                log = s.root().join("gh.log").display(),
                count = s.root().join("gh.failed").display()
            ),
        );
        // `prw report` is recorded, so a failing cut never writes to the real app's Errors
        program(
            &stub.join("prw"),
            &format!(
                "echo \"$*\" >> \"{}\"\n",
                s.root().join("prw.log").display()
            ),
        );
        for tool in ["swiftc", "cargo"] {
            program(&stub.join(tool), "exit 0\n"); // the DMG cut only asks that they exist
        }
        World { s, work, remote }
    }

    fn release(&self, args: &[&str]) -> Output {
        self.release_with(args, &[])
    }

    /// A cut with the stub `gh` told what to fail (`GH_FAIL`, `GH_FAIL_TIMES`) and the probe replaced
    /// (`RELEASE_REACH`); it never waits a real minute.
    fn release_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let path = format!(
            "{}:{}",
            self.s.root().join("stub").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Command::new("bash")
            .arg("bin/release.sh")
            .args(args)
            .current_dir(&self.work)
            .env("PATH", path)
            .env("RELEASE_TESTS", "true")
            .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
            .env("PRW", self.s.root().join("stub/prw"))
            .env("RELEASE_WAIT", "0")
            .envs(env.iter().copied())
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .output()
            .expect("bash runs")
    }

    fn gh_log(&self) -> String {
        fs::read_to_string(self.s.root().join("gh.log")).unwrap_or_default()
    }

    /// How many of gh's calls started with `call`.
    fn gh_calls(&self, call: &str) -> usize {
        let log = self.gh_log();
        log.lines().filter(|line| line.starts_with(call)).count()
    }

    fn remote_tags(&self) -> String {
        said(&git(&self.remote, &["tag", "-l"]))
    }
}

#[test]
fn a_release_turns_unreleased_into_the_version_and_is_pushed_tagged_and_published() {
    let w = World::new(CHANGES);
    let out = w.release(&["v1.1.0", "--no-dmg"]);
    let log = printed(&out);
    assert!(out.status.success(), "{log}");
    assert_eq!(w.remote_tags(), "v1.0.0\nv1.1.0");
    // the pushed commit has the version's heading and still holds the change
    let pushed = said(&git(&w.remote, &["show", "v1.1.0:CHANGELOG.md"]));
    let top = pushed.lines().find(|line| line.starts_with("## ")).unwrap();
    assert!(top.starts_with("## v1.1.0 · 20"), "{top}");
    assert!(pushed.contains("### A new thing") && !pushed.contains("## Unreleased"));
    assert_eq!(
        said(&git(&w.remote, &["log", "-1", "--format=%s", "main"])),
        "Release v1.1.0"
    );
    // GitHub got the release, with the section as its notes
    let calls = w.gh_log();
    assert!(
        calls.contains("release create v1.1.0 --title v1.1.0 --notes-file"),
        "{calls}"
    );
    assert!(
        calls.contains("### A new thing") && !calls.contains("## Unreleased"),
        "{calls}"
    );
}

#[test]
fn an_upload_that_fails_while_github_is_not_reachable_is_tried_again_until_it_passes() {
    let w = World::new(CHANGES);
    let out = w.release_with(
        &["v1.1.0"],
        &[
            ("GH_FAIL", "release upload"),
            ("GH_FAIL_TIMES", "2"),
            ("RELEASE_REACH", "false"),
        ],
    );
    let log = printed(&out);
    assert!(out.status.success(), "{log}");
    let calls = w.gh_log();
    let uploads: Vec<&str> = calls
        .lines()
        .filter(|line| line.starts_with("release upload"))
        .collect();
    assert_eq!(uploads.len(), 3, "{calls}");
    assert!(
        uploads.iter().all(|line| line.contains("--clobber")),
        "{calls}"
    );
    assert_eq!(
        w.gh_calls("release edit v1.1.0 --draft=false"),
        1,
        "{calls}"
    );
    // the log says it waits once, not once per try
    let waits = log.matches("GitHub is not reachable: trying again every 1 min");
    assert_eq!(waits.count(), 1, "{log}");
}

#[test]
fn an_upload_that_fails_while_github_is_reachable_fails_the_cut_after_one_try() {
    let w = World::new(CHANGES);
    let out = w.release_with(
        &["v1.1.0"],
        &[
            ("GH_FAIL", "release upload"),
            ("GH_FAIL_TIMES", "9"),
            ("RELEASE_REACH", "true"),
        ],
    );
    let log = printed(&out);
    assert!(!out.status.success(), "{log}");
    assert!(
        log.contains("the DMG was not attached, so v1.1.0 is still a draft"),
        "{log}"
    );
    let calls = w.gh_log();
    assert_eq!(w.gh_calls("release upload"), 1, "{calls}");
    assert_eq!(w.gh_calls("release edit"), 0, "{calls}");
    let reported = fs::read_to_string(w.s.root().join("prw.log")).unwrap_or_default();
    assert!(
        reported
            .contains("report Release v1.1.0: the DMG was not attached, so it is still a draft"),
        "{reported}"
    );
}

#[test]
fn a_create_whose_answer_was_lost_is_not_sent_again_and_the_upload_follows() {
    let w = World::new(CHANGES);
    let out = w.release_with(
        &["v1.1.0"],
        &[
            ("GH_FAIL", "release create"),
            ("GH_FAIL_TIMES", "1"),
            ("RELEASE_REACH", "false"),
        ],
    );
    let log = printed(&out);
    assert!(out.status.success(), "{log}");
    let calls = w.gh_log();
    assert_eq!(w.gh_calls("release create"), 1, "{calls}");
    assert_eq!(w.gh_calls("release view v1.1.0"), 1, "{calls}");
    assert_eq!(w.gh_calls("release upload"), 1, "{calls}");
    assert_eq!(
        w.gh_calls("release edit v1.1.0 --draft=false"),
        1,
        "{calls}"
    );
}

#[test]
fn a_dry_run_changes_nothing() {
    let w = World::new(CHANGES);
    let out = w.release(&["v1.1.0", "--no-dmg", "--dry-run"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(w.remote_tags(), "v1.0.0");
    assert_eq!(
        fs::read_to_string(w.work.join("CHANGELOG.md")).unwrap(),
        CHANGES
    );
    assert!(!w.gh_log().contains("release create"), "{}", w.gh_log());
}

#[test]
fn a_version_that_is_not_new_or_a_changelog_that_is_not_ready_stops_before_anything_is_pushed() {
    let w = World::new(CHANGES);
    for (version, why) in [
        ("v1.0.0", "exists already"),
        ("v0.9.0", "is not newer than v1.0.0"),
        ("1.2", "a release is named like v1.2.0"),
    ] {
        let out = w.release(&[version, "--no-dmg"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(why),
            "{version}: {err}"
        );
    }
    for (changes, why) in [
        (
            "# Changelog\n\n## v1.0.0 · 2026-01-01\n\n- **Added** Before.\n",
            "does not start with a \"## Unreleased\"",
        ),
        (
            "# Changelog\n\n## Unreleased\n\n## v1.0.0 · 2026-01-01\n\n- **Added** Before.\n",
            "is empty",
        ),
    ] {
        fs::write(w.work.join("CHANGELOG.md"), changes).unwrap();
        git(&w.work, &["commit", "-q", "-a", "-m", "changes"]);
        git(&w.work, &["push", "-q"]);
        let out = w.release(&["v1.1.0", "--no-dmg"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && err.contains(why), "{err}");
    }
    assert_eq!(w.remote_tags(), "v1.0.0");
    assert!(!w.gh_log().contains("release create"));
}

#[test]
fn the_host_and_repo_of_a_remote_come_from_its_address() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh");
    let place = |address: &str| {
        let out = Command::new("bash")
            .arg("-c")
            .arg(format!(
                "eval \"$(sed -n '/^place()/,/^}}/p' '{}')\"; place '{address}'",
                script.display()
            ))
            .output()
            .unwrap();
        out.status.success().then(|| said(&out))
    };
    assert_eq!(
        place("git@github.com:owner/repo.git").as_deref(),
        Some("github.com/owner/repo")
    );
    assert_eq!(
        place("https://ghe.example/owner/repo").as_deref(),
        Some("ghe.example/owner/repo")
    );
    assert_eq!(
        place("ssh://git@ghe.example:2222/owner/repo.git").as_deref(),
        Some("ghe.example/owner/repo")
    );
    assert_eq!(place("/some/folder/repo.git"), None);
}
