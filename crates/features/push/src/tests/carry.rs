use prw_pr::engine::{Ctx, PrivateHead};
use prw_pr::picture::Picture;
use prw_store::check::{AutoBranch, AutoWork, FailedRepo, Round};
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Carry;

#[test]
fn carry_skips_unread_repos_and_carries_moved_head_in_read_repo() {
    let dir = std::env::temp_dir().join(format!("prw-carry-unread-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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
    let settings = prw_core::config::Settings::of(&state_dir);
    let repos = settings.watched();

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

    let mut round = Round {
        state_dir: &state_dir,
        conn: &mut conn,
        registry: &reg,
        now: 1_800_000_000,
        settings,
        auto_work: AutoWork::default(),
        auto_branch: AutoBranch::default(),
        repos: &repos,
        failed: &failed,
        main_shas: Round::no_shas(),
        jira_me: None,
        jira_updated: None,
        pictures: Round::no_pictures(),
        found: &mut found,
    };

    Carry::run(&mut round, Some(&mocks.git), Some(&mocks.host));

    let ctx = Ctx::of(&mut round);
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
