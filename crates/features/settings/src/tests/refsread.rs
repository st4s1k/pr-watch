use std::fs;
use std::path::Path;

use mockall::predicate::eq;
use prw_action::action::Refs;
use prw_core::git::{Failed, MockGit};
use serde_json::json;

use super::RefRead;
use crate::refworld::RefWorld;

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
            "fetchedAt": "2026-12-05T00:00:00Z",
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
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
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
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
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
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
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
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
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
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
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

    let mut git = MockGit::new();
    git.expect_prefix()
        .returning(|_| Err(Failed::Said("not a git repository".into())));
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
    let mut git = MockGit::new();
    git.expect_prefix().returning(|_| Ok(String::new()));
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
    let mut no_origin = MockGit::new();
    no_origin.expect_prefix().returning(|_| Ok(String::new()));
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

    let mut with_origin = MockGit::new();
    with_origin.expect_prefix().returning(|_| Ok(String::new()));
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
