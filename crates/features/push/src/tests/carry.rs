use prw_pr::engine::{Ctx, PrivateHead};
use prw_pr::picture::Picture;
use prw_store::check::FailedRepo;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Carry;
use prw_types::fresh_dir;

#[test]
fn carry_skips_unread_repos_and_carries_moved_head_in_read_repo() {
    let dir = fresh_dir("prw-carry-unread");
    let state_dir = StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({
            "me": "me",
            "repos": [
                {"repo": "acme/orders", "name": "orders", "host": "github.com"},
                {"repo": "corp/tools", "name": "tools", "host": "git.corp.test"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let repos = prw_core::config::Settings::of(&state_dir).watched();

    let clone_orders = state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(clone_orders.join(".git")).unwrap();

    let old_head = "1111111111111111111111111111111111111111";
    let new_head = "2222222222222222222222222222222222222222";
    PrivateHead::set(&conn, "orders#1", old_head).unwrap();
    PrivateHead::set(&conn, "tools#2", old_head).unwrap();

    let mut found = vec![
        Picture {
            key: "orders#1".into(),
            mine: true,
            head: Some(new_head.parse().unwrap()),
            base: "main".into(),
            main: "main".into(),
            ..Picture::default()
        },
        Picture {
            key: "tools#2".into(),
            mine: true,
            head: Some(new_head.parse().unwrap()),
            base: "main".into(),
            main: "main".into(),
            ..Picture::default()
        },
    ];
    let failed = vec![FailedRepo {
        repo: "tools".into(),
        why: "could not reach git.corp.test".into(),
        network: true,
    }];

    let mut mocks = crate::pushworld::Mocks::default();
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_is_ancestor().returning(|_, _, _| false);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "3333333333333333333333333333333333333333".parse().ok());
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("3333333333333333333333333333333333333333".parse().unwrap()));
    mocks
        .git
        .expect_cherry()
        .returning(|_, _, _, _| Ok(Vec::new()));
    mocks
        .git
        .expect_changed()
        .returning(|_, _, _| Ok(Vec::new()));
    mocks.git.expect_has_merge().returning(|_, _, _| Ok(false));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Ok("1:  1111111 = 1:  2222222 fix\n".into()));

    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 1_800_000_000);
    Carry::run(
        &mut ctx.round(&repos, &failed, &mut found),
        Some(&mocks.git),
        Some(&mocks.host),
    );

    assert_eq!(
        PrivateHead::get(ctx.conn, "orders#1").unwrap().as_deref(),
        Some(new_head)
    );
    assert_eq!(
        PrivateHead::get(ctx.conn, "tools#2").unwrap().as_deref(),
        Some(old_head)
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn carry_qualifies_untrusted_base_branch_when_fetching() {
    let dir = fresh_dir("prw-carry-flag-base");
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);

    let old_head = "1111111111111111111111111111111111111111";
    let new_head = "2222222222222222222222222222222222222222";
    let mut mocks = crate::pushworld::Mocks::default();
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_is_ancestor().returning(|_, _, _| false);
    mocks.git.expect_resolve().returning(|_, _| None);
    mocks
        .git
        .expect_fetch()
        .times(1)
        .withf(|_, refs| refs == ["refs/heads/--upload-pack=sh"])
        .returning(|_, _| Ok(()));
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Err(prw_core::git::Failed::Said("stop".into())));

    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, 1_800_000_000);
    let heads = super::Heads {
        key: "orders#1",
        base: "--upload-pack=sh",
        old: old_head,
        new: new_head,
    };
    let _ = Carry::compare_on(&super::DirectCtx::on(&mut ctx), &mocks.git, &dir, &heads);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}
