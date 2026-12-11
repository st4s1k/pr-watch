use prw_core::config::Settings;
use prw_core::git::MockGit;
use prw_pr::autofix;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Held;

#[test]
fn marked_reuses_one_session_scan_across_open_prs() {
    let root = std::env::temp_dir().join(format!("prw-holder-mark-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let claude = root.join("claude");
    std::fs::create_dir_all(claude.join("sessions")).unwrap();
    let dir = StateDir::from(root.join("state"));
    std::fs::create_dir_all(&*dir).unwrap();
    std::fs::write(
        dir.config(),
        r#"{"repos":[{"name":"orders","repo":"acme/orders"}]}"#,
    )
    .unwrap();
    let listed = json!({
        "pid": std::process::id(),
        "sessionId": "c1",
        "cwd": "/w",
        "name": "hand"
    });
    std::fs::write(claude.join("sessions/1.json"), listed.to_string()).unwrap();
    std::env::set_var("CLAUDE_CONFIG_DIR", &claude);

    let mut conn = store::open(&dir.db()).unwrap();
    let mut registry = Registry::default();
    prw_pr::register(&mut registry);
    let settings = Settings::of(&dir);

    for (key, branch) in [("orders#1", "feat"), ("orders#2", "other")] {
        let picture = Picture {
            key: key.to_string(),
            branch: branch.to_string(),
            ..Picture::default()
        };
        let facts = serde_json::to_string(&picture).unwrap();
        keep::Keep::on(&conn)
            .put_picture(PR, key, 100, &facts)
            .unwrap();
        let mut ctx = Ctx::new(&mut conn, &registry, &dir, &settings);
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    }

    let mut git = MockGit::new();
    git.expect_expanded_url()
        .times(1)
        .return_const(Some("git@github.com:acme/orders.git".to_string()));
    git.expect_current_branch()
        .times(1)
        .return_const(Some("feat".to_string()));

    let mut ctx = Ctx::new(&mut conn, &registry, &dir, &settings);
    Held::marked(&mut ctx, &dir, Some(&git)).unwrap();

    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(autofix::HELD_BY, "orders#1")
            .unwrap()
            .as_deref(),
        Some("hand")
    );
    assert_eq!(
        keep::Keep::on(&conn)
            .note_get(autofix::HELD_BY, "orders#2")
            .unwrap(),
        None
    );

    let _ = std::fs::remove_dir_all(&root);
}
