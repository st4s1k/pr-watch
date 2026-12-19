use mockall::predicate::{always, eq};
use prw_core::git::{Failed, MockGit};
use prw_core::githost::MockGitHost;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

static RUN: AtomicU32 = AtomicU32::new(0);

struct World {
    dir: PathBuf,
    git: MockGit,
    branches: MockGitHost,
}

impl World {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-rv-rebaseline-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("checkouts/.repos/orders/.git")).unwrap();
        let mut git = MockGit::new();
        git.expect_fetch().returning(|_, _| Ok(()));
        git.expect_has_commit().returning(|_, _| true);
        Self {
            dir,
            git,
            branches: MockGitHost::new(),
        }
    }

    fn pr_ref_at(&mut self, head: &'static str) {
        self.git
            .expect_resolve()
            .with(always(), eq("refs/remotes/pr/301"))
            .returning(move |_, _| head.parse().ok());
    }

    fn ancestors(&mut self, pairs: &'static [(&'static str, &'static str)]) {
        self.git
            .expect_is_ancestor()
            .returning(move |_, one, other| pairs.contains(&(one, other)));
    }

    fn bases(&mut self) {
        self.git.expect_merge_base().returning(|_, head, _| {
            Ok(if head == "0000111" {
                "bbbb000"
            } else {
                "bbbb111"
            }
            .parse()
            .unwrap())
        });
    }

    fn line(&self) -> Option<String> {
        let state_dir = StateDir::new(&self.dir);
        RebaseLine::of(&state_dir, &self.git, &self.branches).line(
            &orders(),
            prw_types::PrNumber::new(301),
            &facts(),
            "0000111",
        )
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn orders() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn facts() -> Facts {
    Facts {
        open: true,
        head: "aaaa111".parse().unwrap(),
        author: "ann".parse().unwrap(),
        base: "main".into(),
        default_branch: "main".into(),
    }
}

#[test]
fn a_head_that_only_added_commits_has_no_rebase_line() {
    let mut w = World::new();
    w.pr_ref_at("aaaa111");
    w.ancestors(&[("0000111", "aaaa111")]);
    assert_eq!(w.line(), None);
}

#[test]
fn a_rebase_with_no_patch_change_prints_every_pair() {
    let mut w = World::new();
    w.pr_ref_at("aaaa111");
    w.ancestors(&[]);
    w.bases();
    w.git
        .expect_range_diff()
        .with(
            always(),
            eq("bbbb000"),
            eq("0000111"),
            eq("bbbb111"),
            eq("aaaa111"),
        )
        .returning(|_, _, _, _, _| Ok("1:  aaa = 1:  bbb one\n2:  ccc = 2:  ddd two\n".into()));
    assert_eq!(
        w.line().as_deref(),
        Some("after the rebase: no patch changed\n  1:  aaa = 1:  bbb one\n  2:  ccc = 2:  ddd two\n")
    );
}

#[test]
fn a_rebase_that_changes_a_patch_prints_only_the_changed_pair() {
    let mut w = World::new();
    w.pr_ref_at("aaaa111");
    w.ancestors(&[]);
    w.bases();
    w.git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Ok("1:  aaa = 1:  bbb one\n2:  ccc ! 2:  ddd two\n".into()));
    assert_eq!(
        w.line().as_deref(),
        Some("after the rebase: these patches changed\n  2:  ccc ! 2:  ddd two\n")
    );
}

#[test]
fn a_head_that_moved_past_the_locked_one_says_end_the_pass() {
    let mut w = World::new();
    w.pr_ref_at("bbbb222");
    w.ancestors(&[]);
    let line = w.line().unwrap();
    assert_eq!(
        line,
        "the head moved to bbbb222: stop reading and end this pass now with `pr-watch review end-pass orders 301 \
         --head aaaa111 --no-mark`; the next pass reads the new head\n"
    );
}

#[test]
fn a_commit_the_clone_lacks_is_fetched_once_by_its_sha() {
    let mut w = World::new();
    w.git = MockGit::new();
    w.git
        .expect_fetch()
        .with(
            always(),
            eq(vec!["+refs/heads/main:refs/remotes/origin/main".to_string()]),
        )
        .returning(|_, _| Ok(()));
    w.git
        .expect_fetch()
        .with(
            always(),
            eq(vec!["+refs/pull/301/head:refs/remotes/pr/301".to_string()]),
        )
        .returning(|_, _| Ok(()));
    w.git
        .expect_has_commit()
        .returning(|_, sha| sha.as_str() != "0000111");
    w.git
        .expect_fetch()
        .with(always(), eq(vec!["0000111".to_string()]))
        .times(1)
        .returning(|_, _| Ok(()));
    w.pr_ref_at("aaaa111");
    w.ancestors(&[("0000111", "aaaa111")]);
    assert_eq!(w.line(), None);
}

#[test]
fn a_fetch_that_fails_is_not_compared_with_its_words() {
    let mut w = World::new();
    w.git = MockGit::new();
    w.git
        .expect_fetch()
        .returning(|_, _| Err(Failed::Said("could not read from remote".into())));
    w.git.expect_remote_url().returning(|_| None);
    w.git
        .expect_expanded_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    let line = w.line().unwrap();
    assert!(
        line.starts_with("after the rebase: not compared (orders: could not read from remote"),
        "{line}"
    );
}

#[test]
fn no_merge_base_is_not_compared() {
    let mut w = World::new();
    w.pr_ref_at("aaaa111");
    w.ancestors(&[]);
    w.git
        .expect_merge_base()
        .returning(|_, _, _| Err(Failed::Said("no merge base".into())));
    assert_eq!(
        w.line().as_deref(),
        Some("after the rebase: not compared (no merge base)\n")
    );
}
