use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_types::statedir::StateDir;

use super::Card;
use crate::onecard::card;
use crate::turn::Turn;

const OFF: &str = r#"{"repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}]}"#;
const ON: &str = r#"{"repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
const RULED: &str = r#"{"repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}],
    "rules": [{"author": "bob", "review_level": "full"}]}"#;
const HEAD: &str = "abc1234";

fn teammates(config: &str, state: Pr) -> Card {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("prw-card-turn-{}-{next}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.json"), config).unwrap();
    let pic = Picture {
        author: "bob".into(),
        head: HEAD.parse().ok(),
        ..Picture::default()
    };
    let mut card = card(state, "", pic);
    card.take_level(&StateDir::new(dir.clone()));
    let _ = std::fs::remove_dir_all(dir);
    card
}

#[test]
fn a_new_pr_in_a_repo_with_auto_review_off_is_not_reviewed() {
    let card = teammates(OFF, Pr::InReview);
    let turn = Turn::new(&card);
    assert_eq!(turn.word(), "skipped");
    assert_eq!(turn.base(), "skipped");
    assert_eq!(turn.reason("skipped"), "Not reviewed (orders)");
}

#[test]
fn a_pass_or_a_review_now_places_it_as_before() {
    let mut ended = teammates(OFF, Pr::InReview);
    ended.review.pass_head = HEAD.into();
    assert_eq!(Turn::new(&ended).word(), "me");
    let mut stopped = teammates(OFF, Pr::InReview);
    stopped.review.stopped = Some(HEAD.into());
    assert_eq!(Turn::new(&stopped).word(), "me");
    let mut asked = teammates(OFF, Pr::InReview);
    asked.review.pass_state = Some(("queued".into(), 0));
    assert_eq!(Turn::new(&asked).word(), "me");
    asked.review.note = serde_json::json!({"queued": {}});
    assert_eq!(Turn::new(&asked).word(), "queued");
}

#[test]
fn auto_review_on_a_rule_a_draft_and_quiet_are_placed_as_before() {
    assert_eq!(Turn::new(&teammates(ON, Pr::InReview)).word(), "me");
    assert_eq!(Turn::new(&teammates(RULED, Pr::InReview)).word(), "me");
    assert_eq!(Turn::new(&teammates(OFF, Pr::Draft)).word(), "done");
    assert_eq!(Turn::new(&teammates(OFF, Pr::Held)).word(), "done");
}

#[test]
fn move_to_quiet_is_offered_in_not_reviewed_and_your_turn() {
    for config in [OFF, ON] {
        let card = teammates(config, Pr::InReview);
        assert_eq!(Turn::new(&card).quiet_by_hand(), Some("move"), "{config}");
    }
}
