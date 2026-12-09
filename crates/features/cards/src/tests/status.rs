use prw_core::githost::MockGitHost;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::clock;
use serde_json::json;

use super::{Shown, Status};
use crate::onecard::card;

#[test]
fn merged_by_you_uses_gh_login_without_me_in_config() {
    let dir = std::env::temp_dir().join(format!("prw-cards-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = prw_types::statedir::StateDir::new(&dir);
    std::fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();

    let mut conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let now = clock::parse("2026-12-06T12:00:00Z").unwrap();

    for (key, merger) in [("orders#1", "me"), ("orders#2", "sam")] {
        let pic = Picture {
            key: key.into(),
            mine: true,
            merged: true,
            merged_by: merger.into(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now,
            auto_work: prw_store::check::AutoWork::default(),
            auto_branch: prw_store::check::AutoBranch::default(),
        };
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
            .unwrap();
    }

    let mut account = MockGitHost::new();
    account
        .expect_login()
        .withf(|host| host == "github.com")
        .times(1)
        .returning(|_| Ok("me".parse().unwrap()));

    let out = Status::of(&state_dir, &conn, &reg)
        .json(now, Some(&account), &|_| Vec::new())
        .unwrap();
    let mine = out["merged"]["mine"].as_array().unwrap();
    let first = mine.iter().find(|one| one["number"] == 1).unwrap();
    let second = mine.iter().find(|one| one["number"] == 2).unwrap();
    assert_eq!(first["byYou"], json!(true), "{first}");
    assert_eq!(second["byYou"], json!(false), "{second}");

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pr_with_no_head_yet_shows_an_empty_head() {
    let card = card(Pr::YourCall, "", Picture::default());
    let facts = Shown::new(&card, "github.com", "acme/orders").facts();
    assert_eq!(facts["head"], "", "{facts}");
}

#[test]
fn a_pr_never_reviewed_sends_no_review() {
    let card = card(Pr::InReview, "", Picture::default());
    let shown = Shown::new(&card, "github.com", "acme/orders");
    assert_eq!(shown.review_part(&[]), serde_json::Value::Null);
}

#[test]
fn a_reviewed_pr_sends_its_stored_summary() {
    let pic = Picture {
        private_head: Some("abc1234".parse().unwrap()),
        ..Picture::default()
    };
    let mut card = card(Pr::InReview, "", pic);
    card.review.summary = "S".into();
    let shown = Shown::new(&card, "github.com", "acme/orders");
    assert_eq!(shown.review_part(&[])["summary"], "S");
}
