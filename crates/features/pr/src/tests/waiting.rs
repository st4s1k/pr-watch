use crate::engine::PR;
use prw_core::config::Settings;
use prw_core::table::Who;
use prw_store::registry::Registry;
use prw_store::{keep, store};
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::event::PrEvent;
use crate::picture::{Picture, Thread};
use crate::pr::Pr;
use crate::request::PullRequest;

use super::*;

#[test]
fn a_not_changed_reply_with_no_push_due_says_it_posts_at_the_next_check() {
    const KEY: &str = "orders#167";
    const NOW: i64 = 1_000_000;
    let folder = std::env::temp_dir().join(format!("prw-pr-waiting-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(&folder);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let config = json!({
        "me": "me",
        "notifications": false,
        "repos": [{"repo": "acme/orders", "name": "orders", "folder": folder}],
    });
    std::fs::write(state_dir.config(), config.to_string()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);

    let pic = Picture {
        key: KEY.into(),
        head: "head".parse().ok(),
        branch: "ORD-5-the-thing".into(),
        base: "main".into(),
        main: "main".into(),
        mine: true,
        threads: vec![Thread {
            id: "t-1".into(),
            by: "ann".into(),
            body: "why?".into(),
            ..Thread::default()
        }],
        ..Picture::default()
    };
    keep::Keep::on(&conn)
        .put_picture(PR, KEY, NOW, &serde_json::to_string(&pic).unwrap())
        .unwrap();
    {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: NOW,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: prw_store::check::AutoWork {
                fix: false,
                push: false,
            },
            auto_branch: prw_store::check::AutoBranch {
                merge: false,
                rebase: false,
            },
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        PullRequest::first_seen(&mut ctx, KEY, PrEvent::SeenDraft, Pr::Draft).unwrap();
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.enter(&mut ctx, Pr::InReview, Who::App, "set up")
            .unwrap();
        let pr = PullRequest::load(&ctx, KEY).unwrap();
        pr.enter(&mut ctx, Pr::Fixing, Who::App, "set up").unwrap();
    }
    keep::Keep::on(&conn)
        .note_put(
            "said",
            &format!("{KEY}/t-1"),
            "not changed: outside the ticket",
        )
        .unwrap();
    keep::Replies::on(&conn)
        .put(&reg, KEY, "t-1", "Not in this PR.", NOW)
        .unwrap();

    let ctx = Ctx::new(&mut conn, &reg, &state_dir, &Settings::of(&state_dir));
    let lines = Tally::lines(&ctx, &state_dir, KEY).unwrap();

    assert!(
        lines.contains(&"reply in t-1: written, posts at the next check".to_string()),
        "{lines:?}"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(folder);
}
