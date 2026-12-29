use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mockall::predicate::eq;
use prw_action::action::Refs;
use prw_core::git::{Failed, MockGit};
use serde_json::json;

use super::RefRead;
use crate::refworld::RefWorld;

fn repo_git() -> MockGit {
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
    git
}

fn non_git() -> MockGit {
    let mut git = MockGit::new();
    git.expect_prefix()
        .returning(|_| Err(Failed::Said("not a git repository".into())));
    git
}

fn stale_fetch_git(dir: PathBuf) -> MockGit {
    let fetched = Arc::new(AtomicBool::new(false));
    let (set, read) = (Arc::clone(&fetched), Arc::clone(&fetched));
    let mut git = repo_git();
    git.expect_origin_symrefs()
        .times(1)
        .returning(|_| Ok("ref: refs/heads/main\tHEAD\n22222223333333\trefs/heads/main\n".into()));
    git.expect_fetch_ref()
        .with(eq(dir), eq("main"))
        .times(1)
        .returning(move |_, _| {
            set.store(true, Ordering::SeqCst);
            Ok(())
        });
    git.expect_resolve().returning(move |_, _| {
        if read.load(Ordering::SeqCst) {
            "22222223333333".parse().ok()
        } else {
            "11111112222222".parse().ok()
        }
    });
    git.expect_remote_url()
        .returning(|_| Some("git@github.com:acme/orders-lib.git".into()));
    git.expect_has_commit().returning(|_, _| true);
    git
}

fn git_world(name: &str) -> (RefWorld, String) {
    let world = RefWorld::new(name);
    let folder = world.folder("platform");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {
            "name": "platform",
            "path": &folder,
            "kind": "git",
            "branch": "main",
            "sha": "11111112222222",
            "fetchedAt": prw_types::clock::stamp(prw_types::clock::now()),
        }
    }));
    (world, folder)
}

#[test]
fn a_github_remote_becomes_its_web_address() {
    for remote in [
        "git@github.com:o/r.git",
        "https://github.com/o/r.git",
        "https://github.com/o/r",
        "https://user@github.com/o/r/\n",
    ] {
        assert_eq!(
            RefRead::github_web_url(remote).as_deref(),
            Some("https://github.com/o/r"),
            "{remote}"
        );
    }
}

#[test]
fn another_host_or_no_remote_has_no_address() {
    for remote in [
        "git@gitlab.com:o/r.git",
        "https://git.example.com/o/r",
        "",
        "/tmp/o/r",
    ] {
        assert_eq!(RefRead::github_web_url(remote), None, "{remote}");
    }
}

#[test]
fn show_reads_the_file_at_the_read_commit() {
    let (world, folder) = git_world("read-show");
    let dir = Path::new(&folder).to_path_buf();
    let mut git = repo_git();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_show()
        .with(eq(dir), eq("11111112222222"), eq("docs/guide.md"))
        .returning(|_, _, _| Ok("hello\n".into()));

    let out = RefRead::of(&world.state_dir, Some(&git))
        .run(
            false,
            &Refs::Show {
                repo: "platform",
                path: "/docs/guide.md/",
            },
        )
        .unwrap();
    assert_eq!(out, "hello\n");
}

#[test]
fn ls_marks_a_folder_with_a_slash_and_lists_under_a_folder() {
    let (world, folder) = git_world("read-ls");
    let dir = Path::new(&folder).to_path_buf();
    let mut git = repo_git();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_ls_tree()
        .with(eq(dir.clone()), eq("11111112222222"))
        .returning(|_, _| Ok(vec![("README.md".into(), false), ("docs".into(), true)]));
    git.expect_ls_tree()
        .with(eq(dir), eq("11111112222222:docs"))
        .returning(|_, _| Ok(vec![("guide.md".into(), false)]));

    let read = RefRead::of(&world.state_dir, Some(&git));
    assert_eq!(
        read.run(
            false,
            &Refs::Ls {
                repo: "platform",
                dir: None
            }
        )
        .unwrap(),
        "README.md\ndocs/\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Ls {
                repo: "platform",
                dir: Some("/docs/")
            }
        )
        .unwrap(),
        "guide.md\n"
    );
}

#[test]
fn diff_asks_for_the_named_paths_between_the_two_commits() {
    let (world, folder) = git_world("read-diff");
    let dir = Path::new(&folder).to_path_buf();
    let mut git = repo_git();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_diff_paths()
        .with(
            eq(dir),
            eq("0000000"),
            eq("11111112222222"),
            eq(vec!["a.md".to_string(), "b.md".to_string()]),
        )
        .returning(|_, _, _, _| Ok("diff --git a/a.md b/a.md\n".into()));

    let out = RefRead::of(&world.state_dir, Some(&git))
        .run(
            false,
            &Refs::Diff {
                repo: "platform",
                from: "0000000",
                paths: &["a.md", "b.md"],
            },
        )
        .unwrap();
    assert_eq!(out, "diff --git a/a.md b/a.md\n");
}

#[test]
fn a_diff_from_a_commit_that_is_gone_shows_the_files_whole() {
    let (world, _folder) = git_world("read-diff-gone");
    let mut git = repo_git();
    git.expect_has_commit()
        .returning(|_, sha| sha.as_str() == "11111112222222");
    git.expect_show().returning(|_, _, path| match path {
        "a.md" => Ok("whole a\n".into()),
        _ => Err(Failed::Said("missing".into())),
    });

    let out = RefRead::of(&world.state_dir, Some(&git))
        .run(
            false,
            &Refs::Diff {
                repo: "platform",
                from: "deadbeef",
                paths: &["a.md", "gone.md"],
            },
        )
        .unwrap();
    assert_eq!(out, "== a.md\nwhole a\n== gone.md\n");
}

#[test]
fn grep_puts_the_repos_name_for_the_commit_and_no_match_is_exit_1() {
    let (world, _folder) = git_world("read-grep");
    let mut git = repo_git();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_grep_at().returning(|_, words, _, _| {
        if words.iter().any(|word| word == "hit") {
            Ok((true, "11111112222222:docs/a.md:3:hit line\n".into()))
        } else {
            Ok((false, String::new()))
        }
    });
    git.expect_resolve()
        .returning(|_, _| "bbb0000".parse().ok());

    let read = RefRead::of(&world.state_dir, Some(&git));
    assert_eq!(
        read.run(false, &Refs::Grep(&["hit", "platform"])).unwrap(),
        "platform:docs/a.md:3:hit line\n"
    );
    assert_eq!(
        read.run(false, &Refs::Grep(&["miss", "platform"])),
        Err((1, "no match".into()))
    );
}

#[test]
fn every_read_of_the_repo_list_says_the_fault_of_a_config_json_that_does_not_read() {
    let (world, _) = git_world("read-broken-config");
    world.break_config();
    let read = RefRead::of(&world.state_dir, None);

    for asked in [
        Refs::Sync,
        Refs::Status,
        Refs::Grep(&["pattern"]),
        Refs::Ls {
            repo: "platform",
            dir: None,
        },
    ] {
        let (code, why) = read.run(false, &asked).unwrap_err();
        assert_eq!(code, 1);
        assert!(
            why.starts_with("config.json does not parse: line 1"),
            "{why}"
        );
    }
}

#[test]
fn grep_with_no_pattern_or_two_repos_is_a_usage_error() {
    let (world, _) = git_world("read-grep-usage");
    let read = RefRead::of(&world.state_dir, None);
    assert_eq!(read.run(false, &Refs::Grep(&[])).unwrap_err().0, 2);
    assert_eq!(
        read.run(false, &Refs::Grep(&["word", "one", "two"]))
            .unwrap_err()
            .0,
        2
    );
}

#[test]
fn grep_of_a_docs_folder_asks_for_no_index_the_folder_and_no_hidden_files() {
    let world = RefWorld::new("read-grep-docs");
    let folder = world.folder("team-notes");
    let dir = Path::new(&folder).to_path_buf();
    world.configure(&[&folder]);

    let mut git = non_git();
    git.expect_grep_at()
        .with(
            eq(dir),
            eq(vec!["-e".to_string(), "queue".to_string()]),
            eq(None),
            eq(vec![
                ".".to_string(),
                ":(exclude,glob)**/.*".to_string(),
                ":(exclude,glob)**/.*/**".to_string(),
            ]),
        )
        .returning(|_, _, _, _| Ok((true, "guides/onboarding.md:1:start with the queue\n".into())));

    let out = RefRead::of(&world.state_dir, Some(&git))
        .run(false, &Refs::Grep(&["queue", "team-notes"]))
        .unwrap();
    assert_eq!(
        out,
        "team-notes:guides/onboarding.md:1:start with the queue\n"
    );
}

#[test]
fn a_docs_folder_is_read_from_disk_for_ls_show_diff_and_permalink() {
    let world = RefWorld::new("read-docs-disk");
    let folder = world.folder("team-notes");
    let notes = world.root.join("team-notes");
    fs::create_dir_all(notes.join("guides")).unwrap();
    fs::write(
        notes.join("guides/onboarding.md"),
        "start with the queue, edited\n",
    )
    .unwrap();
    world.configure(&[&folder]);

    let read = RefRead::of(&world.state_dir, None);
    assert_eq!(
        read.run(
            false,
            &Refs::Ls {
                repo: "team-notes",
                dir: None
            }
        )
        .unwrap(),
        "guides/\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Ls {
                repo: "team-notes",
                dir: Some("guides")
            }
        )
        .unwrap(),
        "onboarding.md\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Show {
                repo: "team-notes",
                path: "guides/onboarding.md"
            }
        )
        .unwrap(),
        "start with the queue, edited\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Diff {
                repo: "team-notes",
                from: "abc",
                paths: &["guides/onboarding.md", "guides/removed.md"]
            }
        )
        .unwrap(),
        "== guides/onboarding.md\nstart with the queue, edited\n== guides/removed.md\n(not there)\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Permalink {
                repo: "team-notes",
                path: "guides/onboarding.md",
                lines: None
            }
        )
        .unwrap(),
        "team-notes/guides/onboarding.md\n"
    );
}

#[test]
fn permalink_links_a_file_as_blob_and_a_folder_as_tree_with_its_lines() {
    let (world, _folder) = git_world("read-permalink");
    let mut git = repo_git();
    git.expect_has_commit().returning(|_, _| true);
    git.expect_remote_url()
        .returning(|_| Some("git@github.com:acme/platform.git".into()));
    git.expect_object_kind().returning(|_, object| {
        if object.ends_with(":docs") {
            Ok("tree".into())
        } else {
            Ok("blob".into())
        }
    });

    let read = RefRead::of(&world.state_dir, Some(&git));
    assert_eq!(
        read.run(
            false,
            &Refs::Permalink {
                repo: "platform",
                path: "docs/guide.md",
                lines: Some("L10-L20"),
            }
        )
        .unwrap(),
        "https://github.com/acme/platform/blob/11111112222222/docs/guide.md#L10-L20\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Permalink {
                repo: "platform",
                path: "docs",
                lines: None,
            }
        )
        .unwrap(),
        "https://github.com/acme/platform/tree/11111112222222/docs\n"
    );
}

#[test]
fn a_permalink_with_no_github_origin_or_with_bad_lines_is_refused() {
    let (world, _folder) = git_world("read-permalink-bad");
    let mut no_origin = repo_git();
    no_origin.expect_has_commit().returning(|_, _| true);
    no_origin.expect_remote_url().returning(|_| None);

    let err = RefRead::of(&world.state_dir, Some(&no_origin))
        .run(
            false,
            &Refs::Permalink {
                repo: "platform",
                path: "docs/guide.md",
                lines: None,
            },
        )
        .unwrap_err();
    assert_eq!(err.0, 1);
    assert!(err.1.contains("is not a GitHub URL"), "{}", err.1);

    let mut with_origin = repo_git();
    with_origin.expect_has_commit().returning(|_, _| true);
    with_origin
        .expect_remote_url()
        .returning(|_| Some("https://github.com/acme/platform.git".into()));
    with_origin
        .expect_object_kind()
        .returning(|_, _| Ok("blob".into()));

    let bad = RefRead::of(&world.state_dir, Some(&with_origin))
        .run(
            false,
            &Refs::Permalink {
                repo: "platform",
                path: "docs/guide.md",
                lines: Some("top"),
            },
        )
        .unwrap_err();
    assert_eq!(bad.0, 1);
    assert!(
        bad.1.contains("not a line or a range of lines"),
        "{}",
        bad.1
    );
}

struct ClockReset;

impl Drop for ClockReset {
    fn drop(&mut self) {
        prw_types::clock::fix("");
    }
}

fn orders_world(name: &str, fetched_at: &str) -> (RefWorld, String) {
    let world = RefWorld::new(name);
    let folder = world.folder("orders-lib");
    world.configure(&[&folder]);
    world.save_refs(&json!({
        &folder: {
            "name": "orders-lib",
            "path": &folder,
            "kind": "git",
            "branch": "main",
            "sha": "11111112222222",
            "fetchedAt": fetched_at,
        }
    }));
    (world, folder)
}

#[test]
fn stale_show_fetches_latest_main() {
    let _reset = ClockReset;
    prw_types::clock::fix("2026-12-18T12:00:31Z");
    let (world, folder) = orders_world("stale-show", "2026-12-18T12:00:00Z");
    let dir = Path::new(&folder).to_path_buf();

    let mut git = stale_fetch_git(dir.clone());
    git.expect_show()
        .with(eq(dir), eq("22222223333333"), eq("docs/guide.md"))
        .returning(|_, _, _| Ok("new content\n".into()));

    let out = RefRead::of(&world.state_dir, Some(&git))
        .run(
            false,
            &Refs::Show {
                repo: "orders-lib",
                path: "docs/guide.md",
            },
        )
        .unwrap();
    assert_eq!(out, "new content\n");
}

#[test]
fn fresh_show_skips_fetch() {
    let _reset = ClockReset;
    prw_types::clock::fix("2026-12-18T12:00:05Z");
    let (world, folder) = orders_world("fresh-show", "2026-12-18T12:00:00Z");
    let dir = Path::new(&folder).to_path_buf();

    let mut git = repo_git();
    git.expect_origin_symrefs().times(0);
    git.expect_fetch_ref().times(0);
    git.expect_has_commit().returning(|_, _| true);
    git.expect_show()
        .with(eq(dir), eq("11111112222222"), eq("docs/guide.md"))
        .returning(|_, _, _| Ok("old content\n".into()));

    let out = RefRead::of(&world.state_dir, Some(&git))
        .run(
            false,
            &Refs::Show {
                repo: "orders-lib",
                path: "docs/guide.md",
            },
        )
        .unwrap();
    assert_eq!(out, "old content\n");
}

#[test]
fn failed_fetch_reads_last_commit_and_notes_error() {
    let _reset = ClockReset;
    prw_types::clock::fix("2026-12-18T12:00:45Z");
    let (world, folder) = orders_world("failed-fetch", "2026-12-18T12:00:00Z");
    let dir = Path::new(&folder).to_path_buf();

    let mut git = repo_git();
    git.expect_origin_symrefs()
        .times(1)
        .returning(|_| Err(Failed::Said("offline".into())));
    git.expect_has_commit().returning(|_, _| true);
    git.expect_show()
        .with(eq(dir), eq("11111112222222"), eq("docs/guide.md"))
        .returning(|_, _, _| Ok("old content\n".into()));

    let out = RefRead::of(&world.state_dir, Some(&git))
        .run(
            false,
            &Refs::Show {
                repo: "orders-lib",
                path: "docs/guide.md",
            },
        )
        .unwrap();
    assert_eq!(out, "old content\n");

    let saved = crate::refs::RefRepos::of(&world.state_dir).saved();
    let record = saved.get(&folder).expect("saved record");
    assert_eq!(record["sha"], json!("11111112222222"));
    assert!(
        record["error"]
            .as_str()
            .is_some_and(|err| err.contains("offline")),
        "{record}"
    );
    let note = RefRead::note(record, "11111112222222").expect("error note");
    assert_eq!(note.lines().count(), 1, "{note}");
    assert!(note.contains("offline"), "{note}");
    assert!(note.contains("1111111"), "{note}");
}

#[test]
fn sandboxed_stale_read_skips_fetch_and_keeps_refs_and_errors_clean() {
    let _reset = ClockReset;
    prw_types::clock::fix("2026-12-18T12:00:45Z");
    let (world, folder) = orders_world("sandboxed-stale", "2026-12-18T12:00:00Z");
    let dir = Path::new(&folder).to_path_buf();

    let mut git = repo_git();
    git.expect_origin_symrefs().times(0);
    git.expect_fetch_ref().times(0);
    git.expect_has_commit().returning(|_, _| true);
    git.expect_show()
        .with(eq(dir), eq("11111112222222"), eq("docs/guide.md"))
        .returning(|_, _, _| Ok("old content\n".into()));

    let out = RefRead::of(&world.state_dir, Some(&git))
        .with_sandboxed(true)
        .run(
            false,
            &Refs::Show {
                repo: "orders-lib",
                path: "docs/guide.md",
            },
        )
        .unwrap();
    assert_eq!(out, "old content\n");

    let saved = crate::refs::RefRepos::of(&world.state_dir).saved();
    let record = saved.get(&folder).expect("saved record");
    assert_eq!(record["sha"], json!("11111112222222"));
    assert!(record["error"].is_null(), "{record}");
    if world.state_dir.db().exists() {
        let conn = prw_store::store::open(&world.state_dir.db()).unwrap();
        let open = prw_errors::Record::list(&conn, false).unwrap();
        assert!(open.is_empty(), "{open:?}");
    }
}

#[test]
fn auto_fetch_updates_refs_json_for_changed() {
    let _reset = ClockReset;
    prw_types::clock::fix("2026-12-18T12:00:35Z");
    let (world, folder) = orders_world("auto-fetch-changed", "2026-12-18T12:00:00Z");
    let dir = Path::new(&folder).to_path_buf();

    let mut git = stale_fetch_git(dir.clone());
    git.expect_show()
        .with(eq(dir.clone()), eq("22222223333333"), eq("docs/guide.md"))
        .returning(|_, _, _| Ok("new content\n".into()));
    git.expect_changed()
        .with(eq(dir), eq("11111112222222"), eq("22222223333333"))
        .returning(|_, _, _| Ok(vec!["docs/guide.md".into()]));

    RefRead::of(&world.state_dir, Some(&git))
        .run(
            false,
            &Refs::Show {
                repo: "orders-lib",
                path: "docs/guide.md",
            },
        )
        .unwrap();

    let saved = crate::refs::RefRepos::of(&world.state_dir).saved();
    let record = saved.get(&folder).expect("saved record");
    assert_eq!(record["sha"], json!("22222223333333"));
    assert_eq!(record["fetchedAt"], json!("2026-12-18T12:00:35Z"));

    let moved = crate::refcommits::RefCommits::of(&world.state_dir, Some(&git)).changed(
        "orders-lib",
        "11111112222222",
        &["docs/guide.md".into()],
    );
    assert_eq!(moved, vec!["docs/guide.md".to_string()]);
}

#[test]
fn all_read_commands_fetch_once_when_stale() {
    let _reset = ClockReset;
    let commands: [(&str, Refs<'_>); 4] = [
        (
            "ls",
            Refs::Ls {
                repo: "orders-lib",
                dir: None,
            },
        ),
        ("grep", Refs::Grep(&["hit", "orders-lib"])),
        (
            "diff",
            Refs::Diff {
                repo: "orders-lib",
                from: "0000000",
                paths: &["docs/guide.md"],
            },
        ),
        (
            "permalink",
            Refs::Permalink {
                repo: "orders-lib",
                path: "docs/guide.md",
                lines: None,
            },
        ),
    ];

    for (label, cmd) in commands {
        prw_types::clock::fix("2026-12-18T12:00:35Z");
        let (world, folder) = orders_world(&format!("stale-{label}"), "2026-12-18T12:00:00Z");
        let dir = Path::new(&folder).to_path_buf();

        let mut git = stale_fetch_git(dir);
        git.expect_ls_tree()
            .returning(|_, _| Ok(vec![("README.md".into(), false)]));
        git.expect_grep_at()
            .returning(|_, _, _, _| Ok((true, "22222223333333:docs/guide.md:1:hit\n".into())));
        git.expect_diff_paths()
            .returning(|_, _, _, _| Ok("diff\n".into()));
        git.expect_object_kind().returning(|_, _| Ok("blob".into()));

        let read = RefRead::of(&world.state_dir, Some(&git));
        read.run(false, &cmd).unwrap();
        read.run(false, &cmd).unwrap();
    }
}

#[test]
fn docs_and_confluence_reads_never_fetch() {
    let _reset = ClockReset;
    prw_types::clock::fix("2026-12-18T12:05:00Z");
    let world = RefWorld::new("no-fetch-non-git");
    let docs = world.folder("team-notes");
    fs::write(world.root.join("team-notes/guide.md"), "hello docs\n").unwrap();
    let page_url = "https://acme.atlassian.net/wiki/spaces/ENG/pages/4242/Runbook";
    world.configure(&[&docs, page_url]);
    world.save_refs(&json!({
        page_url: {
            "name": "Runbook",
            "path": page_url,
            "kind": "confluence",
            "pageId": "4242",
            "sha": "3",
            "fetchedAt": "2026-12-18T12:00:00Z",
        }
    }));
    crate::refconfluence::RefConfluence::of(&world.state_dir)
        .save_text("4242", "hello page\n")
        .unwrap();

    let mut git = non_git();
    git.expect_origin_symrefs().times(0);
    git.expect_fetch_ref().times(0);

    let read = RefRead::of(&world.state_dir, Some(&git));
    assert_eq!(
        read.run(
            false,
            &Refs::Show {
                repo: "team-notes",
                path: "guide.md",
            }
        )
        .unwrap(),
        "hello docs\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Show {
                repo: "Runbook",
                path: "page.md",
            }
        )
        .unwrap(),
        "hello page\n"
    );
}

#[test]
fn grep_refuses_disallowed_flags_and_traversal_paths_and_allows_safe_flags() {
    let world = RefWorld::new("read-grep-harden");
    let folder = world.folder("team-notes");
    let notes = world.root.join("team-notes");
    fs::create_dir_all(notes.join("guides")).unwrap();
    fs::write(notes.join("guides/a.md"), "hit\n").unwrap();
    world.configure(&[&folder]);

    let git = non_git();
    let read = RefRead::of(&world.state_dir, Some(&git));
    for bad in [
        &["--open-files-in-pager=sh", "hit", "team-notes"][..],
        &["--ext-diff", "hit", "team-notes"],
        &["--textconv", "hit", "team-notes"],
        &["-O", "sh", "hit", "team-notes"],
        &["-f", "/etc/passwd", "hit", "team-notes"],
        &["hit", "team-notes", "--", "../outside"],
        &["hit", "team-notes", "--", "/etc/passwd"],
        &["hit", "team-notes", "--", "guides/../../outside"],
    ] {
        assert!(read.run(false, &Refs::Grep(bad)).is_err(), "{bad:?}");
    }

    let mut ok_git = non_git();
    ok_git
        .expect_grep_at()
        .with(
            eq(Path::new(&folder).to_path_buf()),
            eq(vec![
                "-i".to_string(),
                "-l".to_string(),
                "-c".to_string(),
                "-C".to_string(),
                "2".to_string(),
                "-e".to_string(),
                "hit".to_string(),
            ]),
            eq(None),
            eq(vec![
                "guides/a.md".to_string(),
                ":(exclude,glob)**/.*".to_string(),
                ":(exclude,glob)**/.*/**".to_string(),
            ]),
        )
        .returning(|_, _, _, _| Ok((true, "guides/a.md\n".into())));
    let out = RefRead::of(&world.state_dir, Some(&ok_git))
        .run(
            false,
            &Refs::Grep(&[
                "-i",
                "-l",
                "-c",
                "-C",
                "2",
                "hit",
                "team-notes",
                "--",
                "guides/a.md",
            ]),
        )
        .unwrap();
    assert_eq!(out, "team-notes:guides/a.md\n");
}
