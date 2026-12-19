use prw_core::githost::{MergedReview, MockGitHost, Wrote};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use crate::world::World;

use super::*;

const NOW: i64 = 20_000 * 86_400;

#[test]
fn ask_shell_rotates_and_requests_once_per_pr() {
    let mut world = World::new("ask-shell");
    world.ticket_session("ORD-5");
    let pic = Picture {
        head: "a000167".parse().ok(),
        ticket: "ORD-5".parse().ok(),
        ..Picture::default()
    };
    world.pr("orders#167", Pr::InReview, pic);
    let mut host = MockGitHost::new();
    host.expect_login().returning(|_| Ok("me".parse().unwrap()));
    host.expect_merged_reviews().returning(|_, _| {
        Ok(vec![MergedReview {
            author: "carl".parse().ok(),
            reviewers: ["bob", "ann", "ci[bot]", "me", "carl"]
                .map(|s| s.parse().unwrap())
                .to_vec(),
        }])
    });
    host.expect_request_reviewers()
        .withf(|_, asked, logins| {
            *asked == prw_types::PrNumber::new(167) && logins == ["ann".parse().unwrap()]
        })
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    Ask::run(&mut world.ctx(NOW), &host).unwrap();
    Ask::run(&mut world.ctx(NOW), &host).unwrap();
}
