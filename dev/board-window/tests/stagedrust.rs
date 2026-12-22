use prw_dev::stagedrust::*;
use std::path::{Path, PathBuf};
use std::process::Command;

struct StagedRepo {
    root: PathBuf,
}

impl StagedRepo {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("prw-hook-staged-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("dev")).unwrap();
        let repo = StagedRepo { root };
        repo.git(&["init", "-q"]);
        repo
    }

    fn git(&self, args: &[&str]) {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&self.root).args(args);
        for (name, _) in std::env::vars() {
            if name.starts_with("GIT_") {
                cmd.env_remove(name);
            }
        }
        assert!(cmd.status().unwrap().success());
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.root.join(file), text).unwrap();
    }

    fn stage(&self, file: &str, text: &str) {
        self.write(file, text);
        self.git(&["add", "--", file]);
    }

    fn commit(&self) {
        self.git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "-m",
            "t",
        ]);
    }

    fn bin(&self) -> PathBuf {
        PathBuf::from(format!("{}-bin", self.root.display()))
    }

    fn counted(&self, name: &str, real: &str) -> PathBuf {
        let script = self.bin().join(name);
        std::fs::create_dir_all(self.bin()).unwrap();
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\necho x >> '{}.log'\nexec {real} \"$@\"\n",
                script.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        script
    }

    fn starts(script: &Path) -> usize {
        std::fs::read_to_string(format!("{}.log", script.display()))
            .map_or(0, |log| log.lines().count())
    }
}

impl Drop for StagedRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
        let _ = std::fs::remove_dir_all(self.bin());
    }
}

#[test]
fn an_unformatted_staged_text_is_refused_though_the_file_on_disk_was_formatted_after() {
    let repo = StagedRepo::new("disk-formatted");
    repo.stage("dev/a.rs", "fn  a( ) {}\n");
    repo.write("dev/a.rs", "fn a() {}\n");
    assert!(!StagedRust::here(&repo.root).formatted());
}

#[test]
fn a_formatted_staged_text_passes_though_the_file_on_disk_was_unformatted_after() {
    let repo = StagedRepo::new("disk-unformatted");
    repo.stage("dev/a.rs", "fn a() {}\n");
    repo.write("dev/a.rs", "fn  a( ) {}\n");
    assert!(StagedRust::here(&repo.root).formatted());
}

#[test]
fn a_staged_file_declaring_a_module_with_no_file_is_judged_by_its_own_text() {
    let repo = StagedRepo::new("missing-mod");
    repo.stage("dev/a.rs", "mod b;\nfn a() {}\n");
    assert!(StagedRust::here(&repo.root).formatted());
}

#[test]
fn one_unformatted_file_among_two_staged_refuses_the_commit() {
    let repo = StagedRepo::new("two-files");
    repo.stage("dev/a.rs", "fn a() {}\n");
    repo.stage("dev/b c.rs", "fn  b( ) {}\n");
    assert!(!StagedRust::here(&repo.root).formatted());
}

#[test]
fn an_unformatted_staged_file_declaring_a_module_with_no_file_is_refused() {
    let repo = StagedRepo::new("missing-mod-unformatted");
    repo.stage("dev/a.rs", "mod b;\nfn  a( ) {}\n");
    assert!(!StagedRust::here(&repo.root).formatted());
}

#[test]
fn twenty_staged_files_are_read_by_two_git_starts_and_checked_by_one_rustfmt() {
    let repo = StagedRepo::new("twenty");
    for i in 0..20 {
        let text = if i == 7 {
            format!("fn  f{i}( ) {{}}\n")
        } else {
            format!("fn f{i}() {{}}\n")
        };
        repo.stage(&format!("dev/f{i}.rs"), &text);
    }
    let git = repo.counted("git", "git");
    let rustfmt = repo.counted("rustfmt", "rustfmt");
    assert!(!StagedRust::with(&repo.root, &git, &rustfmt).formatted());
    assert!(StagedRepo::starts(&git) <= 2);
    assert_eq!(StagedRepo::starts(&rustfmt), 1);
}

#[test]
fn a_staged_name_with_a_space_and_a_non_ascii_letter_is_checked() {
    let repo = StagedRepo::new("non-ascii");
    repo.stage("dev/\u{e4} b.rs", "fn  a( ) {}\n");
    assert!(!StagedRust::here(&repo.root).formatted());
}

#[test]
fn a_renamed_file_is_judged_by_its_staged_text_under_the_new_name() {
    let repo = StagedRepo::new("renamed");
    repo.stage("dev/a.rs", "fn a() {}\n");
    repo.commit();
    repo.git(&["mv", "dev/a.rs", "dev/z.rs"]);
    assert!(StagedRust::here(&repo.root).formatted());
    repo.stage("dev/z.rs", "fn  a( ) {}\n");
    assert!(!StagedRust::here(&repo.root).formatted());
}

#[test]
fn a_commit_that_only_deletes_a_rust_file_starts_no_rustfmt() {
    let repo = StagedRepo::new("deleted");
    repo.stage("dev/a.rs", "fn  a( ) {}\n");
    repo.commit();
    repo.git(&["rm", "-q", "dev/a.rs"]);
    let rustfmt = repo.counted("rustfmt", "rustfmt");
    assert!(StagedRust::with(&repo.root, Path::new("git"), &rustfmt).formatted());
    assert_eq!(StagedRepo::starts(&rustfmt), 0);
}

#[test]
fn a_staged_file_rustfmt_cannot_parse_does_not_refuse_the_commit() {
    let repo = StagedRepo::new("unparsable");
    repo.stage("dev/a.rs", "fn a( {\n");
    assert!(StagedRust::here(&repo.root).formatted());
}
