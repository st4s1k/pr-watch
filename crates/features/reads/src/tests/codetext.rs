use std::path::PathBuf;

use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_store::checkouts::Checkouts;
use prw_store::sessionreads::SessionReads;
use prw_types::failure::Failure;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use super::CodeText;

struct World {
    folder: PathBuf,
    state_dir: StateDir,
    repo: Repo,
    git: MockGit,
    branches: MockGitHost,
    commit: Option<&'static str>,
    watched: bool,
}

impl World {
    fn new(name: &str) -> World {
        let folder = std::env::temp_dir().join(format!("prw-reads-{}-{name}", std::process::id()));
        World {
            state_dir: StateDir::new(&folder),
            folder,
            repo: Repo {
                repo: "acme/ledger".parse().unwrap(),
                name: "ledger".parse().unwrap(),
                host: String::new(),
                me: "me".parse().ok(),
                folder: String::new(),
            },
            git: MockGit::new(),
            branches: MockGitHost::new(),
            commit: None,
            watched: true,
        }
    }

    fn fetches(mut self) -> World {
        self.branches.expect_clone_repo().returning(|_, to| {
            std::fs::create_dir_all(to).unwrap();
            Ok(())
        });
        self.git.expect_fetch().returning(|_, _| Ok(()));
        self
    }

    fn fetches_pr_head(mut self, n: u64) -> World {
        let head = [format!("+refs/pull/{n}/head:refs/remotes/pr/{n}")];
        self.branches.expect_clone_repo().returning(|_, to| {
            std::fs::create_dir_all(to).unwrap();
            Ok(())
        });
        self.git
            .expect_fetch()
            .withf(move |_, refs| refs == head)
            .times(1)
            .returning(|_, _| Ok(()));
        self
    }

    fn read(&self, read: impl FnOnce(&CodeText) -> Result<String, Failure>) -> Result<String, u8> {
        let code = CodeText {
            repo: &self.repo,
            git: &self.git,
            checkouts: Checkouts::new(&self.state_dir, &self.git, &self.branches),
            commit: self.commit,
            watched: self.watched,
            reads: SessionReads::of(&self.state_dir),
        };
        read(&code).map_err(|why| why.code)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn the_log_and_a_search_start_with_the_repos_full_name() {
    let mut world = World::new("name").fetches();
    world
        .git
        .expect_log()
        .returning(|_, _, _, _| Ok("abc 2026-01-01 me one".into()));
    world
        .git
        .expect_grep()
        .returning(|_, _, _, _| Ok("origin/main:a.txt:1:one\n".into()));

    assert_eq!(
        world.read(|code| code.log(None)),
        Ok("acme/ledger\nabc 2026-01-01 me one\n".into())
    );
    assert_eq!(
        world.read(|code| code.code("no-such-text|one", None)),
        Ok("acme/ledger\na.txt:1:one\n".into())
    );
}

#[test]
fn a_code_search_under_a_path_passes_the_path_to_git() {
    let mut world = World::new("under").fetches();
    world
        .git
        .expect_grep()
        .withf(|_, rev, _, path| rev == "origin/main" && path.as_deref() == Some("src"))
        .returning(|_, _, _, _| Ok("origin/main:src/a.rs:1:one\n".into()));

    assert_eq!(
        world.read(|code| code.code("one", Some("src"))),
        Ok("acme/ledger\nsrc/a.rs:1:one\n".into())
    );
}

#[test]
fn on_an_enterprise_host_the_full_name_starts_with_the_host() {
    let mut world = World::new("host").fetches();
    world.repo.host = "ghe.test".into();
    world
        .git
        .expect_log()
        .returning(|_, _, _, _| Ok("abc 2026-01-01 me one".into()));

    let log = world.read(|code| code.log(None)).expect("the log");
    assert!(log.starts_with("ghe.test/acme/ledger\n"), "{log}");
}

#[test]
fn a_search_that_finds_nothing_says_no_match() {
    let mut world = World::new("nomatch").fetches();
    world
        .git
        .expect_grep()
        .returning(|_, _, _, _| Ok(String::new()));

    assert_eq!(
        world.read(|code| code.pr_grep("190", "nothing", None)),
        Ok("acme/ledger\nno match\n".into())
    );
}

#[test]
fn a_file_is_read_at_the_prs_head() {
    let mut world = World::new("file").fetches_pr_head(190);
    world
        .git
        .expect_show()
        .withf(|_, rev, path| rev == "refs/remotes/pr/190" && path == "b.txt")
        .returning(|_, _, _| Ok("the thing\n".into()));

    assert_eq!(
        world.read(|code| code.file("190", "b.txt", None)),
        Ok("the thing\n".into())
    );
}

#[test]
fn a_pass_reads_a_file_at_its_locked_head_after_the_pr_moves() {
    let mut world = World::new("lockedfile");
    world.git.expect_fetch().never();
    world.git.expect_has_commit().return_const(true);
    world
        .git
        .expect_show()
        .withf(|_, rev, path| rev == "aaaa111" && path == "b.txt")
        .returning(|_, _, _| Ok("the locked thing\n".into()));

    assert_eq!(
        world.read(|code| code.file("190", "b.txt", Some("aaaa111"))),
        Ok("the locked thing\n".into())
    );
}

#[test]
fn a_pass_searches_at_its_locked_head_after_the_pr_moves() {
    let mut world = World::new("lockedgrep");
    world.git.expect_fetch().never();
    world.git.expect_has_commit().return_const(true);
    world
        .git
        .expect_grep()
        .withf(|_, rev, _, _| rev == "aaaa111")
        .returning(|_, _, _, _| Ok("aaaa111:b.txt:3:x\n".into()));

    assert_eq!(
        world.read(|code| code.pr_grep("190", "x", Some("aaaa111"))),
        Ok("acme/ledger\nb.txt:3:x\n".into())
    );
}

#[test]
fn a_locked_head_missing_from_the_clone_is_fetched_by_its_sha() {
    let mut world = World::new("lockedfetch").fetches_pr_head(190);
    world.git.expect_has_commit().return_const(false);
    world
        .git
        .expect_fetch()
        .withf(|_, refs| refs == ["aaaa111".to_string()])
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .git
        .expect_show()
        .returning(|_, _, _| Ok("the thing\n".into()));

    assert_eq!(
        world.read(|code| code.file("190", "b.txt", Some("aaaa111"))),
        Ok("the thing\n".into())
    );
}

#[test]
fn a_range_is_the_diff_between_the_two_commits() {
    let mut world = World::new("range").fetches_pr_head(190);
    world
        .git
        .expect_diff_range()
        .withf(|_, old, new| old == "abc1" && new == "def2")
        .returning(|_, _, _| Ok("+later".into()));

    assert_eq!(
        world.read(|code| code.range("190", "abc1", "def2")),
        Ok("+later".into())
    );
}

#[test]
fn a_bad_path_pattern_or_commit_is_refused_before_any_fetch() {
    let world = World::new("refused");

    assert_eq!(world.read(|code| code.file("190", "../x", None)), Err(2));
    assert_eq!(world.read(|code| code.show("-x")), Err(2));
    assert_eq!(world.read(|code| code.log(Some("../x"))), Err(2));
    assert_eq!(world.read(|code| code.pr_grep("190", "-x", None)), Err(2));
    assert_eq!(world.read(|code| code.code("-x", None)), Err(2));
    assert_eq!(world.read(|code| code.code("one", Some("../x"))), Err(2));
    assert_eq!(
        world.read(|code| code.range("190", "--output=x", "def2")),
        Err(2)
    );
    assert_eq!(
        world.read(|code| code.diff_at("190", "aaaa111", "-x")),
        Err(2)
    );
}

#[test]
fn a_prs_picture_is_saved_from_the_prs_head_into_the_named_file() {
    let mut world = World::new("save").fetches_pr_head(190);
    world
        .git
        .expect_save()
        .withf(|_, rev, path, file| {
            rev == "refs/remotes/pr/190" && path == "docs/a.png" && file.ends_with("a.png")
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));

    assert_eq!(
        world.read(|code| code.save("190", "docs/a.png", "/pad/a.png", None)),
        Ok("acme/ledger\n/pad/a.png: saved docs/a.png\n".into())
    );
}

#[test]
fn a_pass_reads_its_diff_at_its_locked_head_after_the_pr_moves() {
    let mut world = World::new("lockeddiff");
    world.branches.expect_clone_repo().returning(|_, to| {
        std::fs::create_dir_all(to).unwrap();
        Ok(())
    });
    world
        .git
        .expect_fetch()
        .withf(|_, refs| refs == ["+refs/heads/main:refs/remotes/origin/main".to_string()])
        .times(1)
        .returning(|_, _| Ok(()));
    world.git.expect_has_commit().return_const(true);
    world
        .git
        .expect_merge_base()
        .withf(|_, one, two| one == "origin/main" && two == "aaaa111")
        .returning(|_, _, _| Ok("bbbb2222".parse().unwrap()));
    world
        .git
        .expect_diff_range()
        .withf(|_, old, new| old == "bbbb2222" && new == "aaaa111")
        .returning(|_, _, _| Ok("+locked\n".into()));

    assert_eq!(
        world.read(|code| code.diff_at("190", "aaaa111", "main")),
        Ok("+locked\n".into())
    );
}

#[test]
fn a_pass_saves_a_picture_from_its_locked_head() {
    let mut world = World::new("lockedsave");
    world.git.expect_fetch().never();
    world.git.expect_has_commit().return_const(true);
    world
        .git
        .expect_save()
        .withf(|_, rev, _, _| rev == "aaaa111")
        .times(1)
        .returning(|_, _, _, _| Ok(()));

    assert_eq!(
        world.read(|code| code.save("190", "docs/a.png", "/pad/a.png", Some("aaaa111"))),
        Ok("acme/ledger\n/pad/a.png: saved docs/a.png\n".into())
    );
}

#[test]
fn a_range_with_both_commits_in_the_clone_fetches_nothing() {
    let mut world = World::new("rangehere");
    world.git.expect_fetch().never();
    world.git.expect_has_commit().return_const(true);
    world
        .git
        .expect_diff_range()
        .withf(|_, old, new| old == "abc1234" && new == "def5678")
        .returning(|_, _, _| Ok("+later".into()));

    assert_eq!(
        world.read(|code| code.range("190", "abc1234", "def5678")),
        Ok("+later".into())
    );
}

#[test]
fn a_range_with_a_commit_missing_fetches_the_pr_head() {
    let mut world = World::new("rangemissing").fetches_pr_head(190);
    world
        .git
        .expect_has_commit()
        .withf(|_, sha| sha.to_string() == "abc1234")
        .return_const(true);
    world
        .git
        .expect_has_commit()
        .withf(|_, sha| sha.to_string() == "def5678")
        .return_const(false);
    world
        .git
        .expect_diff_range()
        .returning(|_, _, _| Ok("+later".into()));

    assert_eq!(
        world.read(|code| code.range("190", "abc1234", "def5678")),
        Ok("+later".into())
    );
}

impl World {
    fn unwatched(mut self, commit: Option<&'static str>) -> World {
        self.repo = Repo::unwatched("github.com", "acme/money-lib".parse().unwrap());
        self.watched = false;
        self.commit = commit;
        self.branches
            .expect_clone_repo()
            .times(1)
            .returning(|_, to| {
                std::fs::create_dir_all(format!("{to}/.git")).unwrap();
                Ok(())
            });
        self.git
            .expect_default_branch()
            .returning(|_| "master".into());
        self.git
            .expect_resolve()
            .returning(|_, _| Some("aaaa1111".parse().unwrap()));
        self
    }

    fn said(&self, read: impl FnOnce(&CodeText) -> Result<String, Failure>) -> String {
        let code = CodeText {
            repo: &self.repo,
            git: &self.git,
            checkouts: Checkouts::new(&self.state_dir, &self.git, &self.branches),
            commit: self.commit,
            watched: self.watched,
            reads: SessionReads::of(&self.state_dir),
        };
        read(&code).unwrap_or_else(|why| why.line)
    }
}

#[test]
fn a_file_of_an_unwatched_repo_is_read_at_the_commit_asked() {
    let mut world = World::new("pinned-show").unwatched(Some("abc1234"));
    world.git.expect_fetch().times(1).returning(|_, _| Ok(()));
    world.git.expect_has_commit().return_const(true);
    world
        .git
        .expect_show()
        .withf(|clone, rev, path| {
            clone.ends_with(".repos/acme__money-lib") && rev == "abc1234" && path == "src/lib.rs"
        })
        .returning(|_, _, _| Ok("pub fn add() {}\n".into()));

    assert_eq!(
        world.read(|code| code.show("src/lib.rs")),
        Ok("pub fn add() {}\n".into())
    );
}

#[test]
fn an_unwatched_search_without_a_commit_reads_the_default_branch_and_fetches_once() {
    let mut world = World::new("default-grep").unwatched(None);
    world.git.expect_fetch().times(1).returning(|_, _| Ok(()));
    world
        .git
        .expect_grep()
        .withf(|clone, rev, _, _| {
            clone.ends_with(".repos/acme__money-lib") && rev == "origin/master"
        })
        .times(2)
        .returning(|_, _, _, _| Ok("origin/master:src/lib.rs:1:add\n".into()));

    let found = Ok("acme/money-lib\nsrc/lib.rs:1:add\n".to_string());
    assert_eq!(world.read(|code| code.code("add", None)), found);
    assert_eq!(world.read(|code| code.code("add", None)), found);
}

#[test]
fn a_commit_the_clone_lacks_is_fetched_by_its_sha() {
    let mut world = World::new("pinned-fetch").unwatched(Some("abc1234"));
    world
        .git
        .expect_fetch()
        .withf(|_, refs| refs.is_empty())
        .times(1)
        .returning(|_, _| Ok(()));
    world.git.expect_has_commit().return_const(false);
    world
        .git
        .expect_fetch()
        .withf(|_, refs| refs == ["abc1234".to_string()])
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .git
        .expect_show()
        .returning(|_, _, _| Ok("pub fn add() {}\n".into()));

    assert!(world.read(|code| code.show("src/lib.rs")).is_ok());
}

#[test]
fn a_commit_the_repo_does_not_have_is_one_line_naming_the_repo_and_the_commit() {
    let mut world = World::new("pinned-gone").unwatched(Some("abc1234"));
    world
        .git
        .expect_fetch()
        .withf(|_, refs| refs.is_empty())
        .returning(|_, _| Ok(()));
    world.git.expect_has_commit().return_const(false);
    world
        .git
        .expect_fetch()
        .withf(|_, refs| refs == ["abc1234".to_string()])
        .returning(|_, _| Err(prw_core::git::Failed::Said("not our ref".into())));

    assert_eq!(
        world.said(|code| code.show("src/lib.rs")),
        "abc1234 is not in acme/money-lib: not our ref"
    );
}

#[test]
fn a_watched_repo_pinned_to_a_commit_reads_its_main_clone_at_that_commit() {
    let mut world = World::new("watched-pin").fetches();
    world.commit = Some("abc1234");
    world.git.expect_has_commit().return_const(true);
    world
        .git
        .expect_show()
        .withf(|_, rev, _| rev == "abc1234")
        .returning(|_, _, _| Ok("old\n".into()));

    assert_eq!(world.read(|code| code.show("a.txt")), Ok("old\n".into()));
}
