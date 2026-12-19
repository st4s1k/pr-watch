use mockall::predicate::{always, eq};
use prw_core::git::MockGit;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::sessionworld::Mocks;

use super::*;

static RUN: AtomicU32 = AtomicU32::new(0);

#[test]
fn rebaseline_shell_fetches_missing_commit_and_formats_range_diff() {
    let dir = std::env::temp_dir().join(format!(
        "prw-rv-rebaseline-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("checkouts/.repos/orders/.git")).unwrap();

    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit()
        .returning(|_, sha| sha.as_str() != "0000111");
    git.expect_resolve()
        .with(always(), eq("refs/remotes/pr/301"))
        .returning(|_, _| "aaaa111".parse().ok());
    git.expect_is_ancestor().returning(|_, _, _| false);
    git.expect_merge_base().returning(|_, head, _| {
        Ok(if head == "0000111" {
            "bbbb000"
        } else {
            "bbbb111"
        }
        .parse()
        .unwrap())
    });
    git.expect_range_diff()
        .with(
            always(),
            eq("bbbb000"),
            eq("0000111"),
            eq("bbbb111"),
            eq("aaaa111"),
        )
        .returning(|_, _, _, _, _| Ok("1:  aaa = 1:  bbb one\n2:  ccc ! 2:  ddd two\n".into()));

    let state_dir = StateDir::new(&dir);
    let branches = Mocks::default().host;
    let repo = Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
    };
    let facts = Facts {
        open: true,
        head: "aaaa111".parse().unwrap(),
        author: "ann".parse().unwrap(),
        base: "main".into(),
        default_branch: "main".into(),
    };
    let out = RebaseLine::of(&state_dir, &git, &branches).line(
        &repo,
        prw_types::PrNumber::new(301),
        &facts,
        "0000111",
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        out.as_deref(),
        Some("after the rebase: these patches changed\n  2:  ccc ! 2:  ddd two\n")
    );
}
