use super::*;

#[test]
fn attribution_lines_go_in_any_case_and_the_end_is_trimmed() {
    let text = "Subject\n\nBody\n\nco-AUTHORED-by: x\n  \n\u{1F916} Generated with [Claude Code](u)\nGenerated with Claude Code\n\n";
    assert_eq!(GitHooks::strip_attribution(text), "Subject\n\nBody\n");
    assert_eq!(GitHooks::strip_attribution("only\n"), "only\n");
}

#[test]
fn only_a_push_to_main_counts() {
    assert!(pushes_main("refs/heads/x a refs/heads/main b\n"));
    assert!(!pushes_main(
        "refs/heads/x a refs/heads/queue b\nrefs/heads/main a refs/runner/lock b\n"
    ));
}

#[test]
fn the_parts_come_from_the_live_after_lines_in_order_without_repeats() {
    let real = "Part 1.\n\nLive after prw-dev run setup board githooks. Until it runs, git finds no hook.\n";
    assert_eq!(live_after_parts(real), ["board", "githooks"]);
    assert_eq!(live_after_parts("x\nLive after prw-dev run setup githooks board\nLive after prw-dev run setup board memory"), ["githooks", "board", "memory"]);
    assert_eq!(
        live_after_parts("Live after prw-dev run setup hooks, then more"),
        ["hooks"]
    );
    assert_eq!(live_after_parts("Live after nothing\nlive after prw-dev run setup board\n  see Live after prw-dev run setup x"), Vec::<String>::new());
}

#[test]
fn the_mark_after_a_sentence_end_counts_but_a_quoted_one_does_not() {
    let real = "Part 4 of 6. It adds the clock and the Slack links. The maintainer sees no change yet, because no hook calls the word until part 5. Live after prw-dev run setup ticketboard.\n\nSonar: clean\n";
    assert_eq!(live_after_parts(real), ["ticketboard"]);
    assert_eq!(
        live_after_parts("Done! Live after prw-dev run setup board githooks. More"),
        ["board", "githooks"]
    );
    assert_eq!(
        live_after_parts("Done? Live after prw-dev run setup board"),
        ["board"]
    );
    assert_eq!(
        live_after_parts(
            "see Live after prw-dev run setup x, and Done.Live after prw-dev run setup y"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_staged_devboard_file_rustfmt_would_change_is_not_formatted() {
    let root = std::env::temp_dir().join(format!("prw-hook-format-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("dev")).unwrap();
    let git = |args: &[&str]| {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&root).args(args);
        for (name, _) in std::env::vars() {
            if name.starts_with("GIT_") {
                cmd.env_remove(name);
            }
        }
        assert!(cmd.status().unwrap().success());
    };
    let stage = |text: &str| {
        std::fs::write(root.join("dev/a.rs"), text).unwrap();
        git(&["add", "dev/a.rs"]);
    };
    git(&["init", "-q"]);
    stage("fn  a( ) {}\n");
    assert!(!formatted(&root));
    stage("fn a() {}\n");
    assert!(formatted(&root));
    std::fs::remove_dir_all(&root).unwrap();
}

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
    assert!(!formatted(&repo.root));
}

#[test]
fn a_formatted_staged_text_passes_though_the_file_on_disk_was_unformatted_after() {
    let repo = StagedRepo::new("disk-unformatted");
    repo.stage("dev/a.rs", "fn a() {}\n");
    repo.write("dev/a.rs", "fn  a( ) {}\n");
    assert!(formatted(&repo.root));
}

#[test]
fn a_staged_file_declaring_a_module_with_no_file_is_judged_by_its_own_text() {
    let repo = StagedRepo::new("missing-mod");
    repo.stage("dev/a.rs", "mod b;\nfn a() {}\n");
    assert!(formatted(&repo.root));
}

#[test]
fn one_unformatted_file_among_two_staged_refuses_the_commit() {
    let repo = StagedRepo::new("two-files");
    repo.stage("dev/a.rs", "fn a() {}\n");
    repo.stage("dev/b c.rs", "fn  b( ) {}\n");
    assert!(!formatted(&repo.root));
}

#[test]
fn an_unformatted_staged_file_declaring_a_module_with_no_file_is_refused() {
    let repo = StagedRepo::new("missing-mod-unformatted");
    repo.stage("dev/a.rs", "mod b;\nfn  a( ) {}\n");
    assert!(!formatted(&repo.root));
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
    assert!(!formatted_with(&repo.root, &git, &rustfmt));
    assert!(StagedRepo::starts(&git) <= 2);
    assert_eq!(StagedRepo::starts(&rustfmt), 1);
}

#[test]
fn a_staged_name_with_a_space_and_a_non_ascii_letter_is_checked() {
    let repo = StagedRepo::new("non-ascii");
    repo.stage("dev/\u{e4} b.rs", "fn  a( ) {}\n");
    assert!(!formatted(&repo.root));
}

#[test]
fn a_renamed_file_is_judged_by_its_staged_text_under_the_new_name() {
    let repo = StagedRepo::new("renamed");
    repo.stage("dev/a.rs", "fn a() {}\n");
    repo.commit();
    repo.git(&["mv", "dev/a.rs", "dev/z.rs"]);
    assert!(formatted(&repo.root));
    repo.stage("dev/z.rs", "fn  a( ) {}\n");
    assert!(!formatted(&repo.root));
}

#[test]
fn a_commit_that_only_deletes_a_rust_file_starts_no_rustfmt() {
    let repo = StagedRepo::new("deleted");
    repo.stage("dev/a.rs", "fn  a( ) {}\n");
    repo.commit();
    repo.git(&["rm", "-q", "dev/a.rs"]);
    let rustfmt = repo.counted("rustfmt", "rustfmt");
    assert!(formatted_with(&repo.root, Path::new("git"), &rustfmt));
    assert_eq!(StagedRepo::starts(&rustfmt), 0);
}

#[test]
fn merge_parts_combines_live_after_and_changed_safe_setup_files() {
    assert_eq!(
        merge_parts(
            "plain commit",
            &["dev/board-window/src/cmds/devsetup/agent.rs"]
        ),
        ["agent"]
    );
    assert_eq!(
        merge_parts(
            "plain commit",
            &[
                "dev/board-window/src/cmds/devsetup/folders.rs",
                "dev/board-window/src/cmds/devsetup/tests/agent.rs",
                "dev/board-window/src/panes.rs",
            ]
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        merge_parts(
            "Live after prw-dev run setup state agent",
            &[
                "dev/board-window/src/cmds/devsetup/agent.rs",
                "dev/board-window/src/cmds/devsetup/hooks.rs",
            ]
        ),
        ["state", "agent", "hooks"]
    );
}

#[test]
fn strings_check_text_matches_case_insensitively_and_skips_numeric_patterns() {
    let dir = std::env::temp_dir().join(format!("prw-strings-text-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("strings.txt");
    std::fs::write(&file, "# comment\n\nSecretCorp\n12345\n").unwrap();
    let strings = Strings::at(&file);

    assert!(strings.check_text("clean commit message").is_ok());
    assert!(strings.check_text("fix issue 12345").is_ok());
    assert!(strings.check_text("mention secretcorp in body").is_err());
    assert!(strings.check_text("mention SECRETCORP in body").is_err());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn commit_msg_rejects_matching_strings_except_on_queue_branch() {
    let dir = std::env::temp_dir().join(format!("prw-commit-msg-strings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let strings_file = dir.join("strings.txt");
    std::fs::write(&strings_file, "SecretCorp\n9999\n").unwrap();
    let strings = Strings::at(&strings_file);

    let msg_file = dir.join("COMMIT_EDITMSG");
    std::fs::write(&msg_file, "Mention secretcorp here\n").unwrap();
    assert_eq!(GitHooks::commit_msg_with(&msg_file, &strings, false), 1);
    assert_eq!(GitHooks::commit_msg_with(&msg_file, &strings, true), 0);

    std::fs::write(&msg_file, "Clean message 9999\n").unwrap();
    assert_eq!(GitHooks::commit_msg_with(&msg_file, &strings, false), 0);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn commit_msg_rejects_a_real_title_or_number_without_telling_it() {
    let dir = std::env::temp_dir().join(format!("prw-commit-msg-titles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = dir.join("app");
    std::fs::create_dir_all(app.join("tickets")).unwrap();
    std::fs::write(
        app.join("config.json"),
        serde_json::json!({"tickets_dir": app.join("tickets")}).to_string(),
    )
    .unwrap();
    std::fs::write(
        app.join("tickets/SHOP-8123.xml"),
        "<title>[SHOP-8123] Purple water bottle refill</title><key id=\"1\">SHOP-8123</key>",
    )
    .unwrap();
    let words = dir.join("strings.txt");
    std::fs::write(&words, "secretcorp\n").unwrap();
    let strings = Strings::at(&words).with_tickets(&app);

    assert!(strings.check_text("Purple water and a bottle").is_ok());
    assert!(strings
        .check_text(&format!("Call +999{}", "12345678"))
        .is_err());
    let title = strings
        .check_text("Fix the purple water bottle refill")
        .unwrap_err();
    let number = strings.check_text("Fix ABC-8123").unwrap_err();
    assert_eq!(
        title.to_string(),
        "words of a real ticket title in commit message, line 1 (prw-dev run strings)."
    );
    assert_eq!(
        number.to_string(),
        "a real ticket number in commit message, line 1 (prw-dev run strings)."
    );

    let message = dir.join("COMMIT_EDITMSG");
    std::fs::write(&message, "Fix ABC-8123\n").unwrap();
    assert_eq!(GitHooks::commit_msg_with(&message, &strings, false), 1);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_commits_output_rejects_matching_strings() {
    let dir = std::env::temp_dir().join(format!("prw-push-strings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let strings_file = dir.join("strings.txt");
    std::fs::write(&strings_file, "SecretCorp\n4242\n").unwrap();
    let strings = Strings::at(&strings_file);

    let bad = "abcdef1234567\x1fme@example.com\x1fme@example.com\x1fFix for SecretCorp\n\x1e";
    let err = check_commits_output(bad, Some("me@example.com"), &strings).unwrap_err();
    assert!(err.to_string().contains("Push refused: commit abcdef1"));

    let ok = "abcdef1234567\x1fme@example.com\x1fme@example.com\x1fFix for 4242\n\x1e";
    assert!(check_commits_output(ok, Some("me@example.com"), &strings).is_ok());

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn commit_msg_refuses_maintainer_quote_except_on_queue_branch() {
    let dir = std::env::temp_dir().join(format!("prw-commit-msg-quotes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let strings_file = dir.join("strings.txt");
    std::fs::write(&strings_file, "SecretCorp\n").unwrap();
    let strings = Strings::at(&strings_file);

    let msg_file = dir.join("COMMIT_EDITMSG");
    std::fs::write(
        &msg_file,
        "Short title\n\nThe maintainer (2026-01-02): \"never commit this\".\n",
    )
    .unwrap();
    assert_eq!(GitHooks::commit_msg_with(&msg_file, &strings, false), 1);
    assert_eq!(GitHooks::commit_msg_with(&msg_file, &strings, true), 0);

    std::fs::write(
        &msg_file,
        "Short title\n\nThe maintainer asked for this on 2026-01-02.\n",
    )
    .unwrap();
    assert_eq!(GitHooks::commit_msg_with(&msg_file, &strings, false), 0);

    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_staged_file_rustfmt_cannot_parse_does_not_refuse_the_commit() {
    let repo = StagedRepo::new("unparsable");
    repo.stage("dev/a.rs", "fn a( {\n");
    assert!(formatted(&repo.root));
}
