use std::collections::HashMap;

use prw_pr::picture::{MergeFacts, Review};
use prw_types::CommitSha;

use crate::world::{picture, Mocks, World, KEY};

use super::*;

const OLD: &str = "aaaa001";
const NEW: &str = "bbbb002";

#[test]
fn approved_shell_records_rebased_same_and_skips_repeat_compare() {
    let world = World::new("hand-same");
    let mut mocks = Mocks::default();
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks.git.expect_is_ancestor().returning(|_, _, _| false);
    mocks.git.expect_merge_base().returning(|_, head, _| {
        let base = if head == OLD { "cccc003" } else { "dddd004" };
        Ok(base.parse().unwrap())
    });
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
        .times(1)
        .returning(|_, _, _, _, _| Ok("1:  aaaa001 = 1:  bbbb002 Add the field".into()));

    let picture = Picture {
        key: KEY.into(),
        mine: true,
        reviews: vec![Review {
            by: "ann".into(),
            state: "APPROVED".into(),
            head: OLD.parse().ok(),
            by_a_person: true,
            ..Review::default()
        }],
        merge_facts: MergeFacts {
            review_decision: "APPROVED".into(),
            ..MergeFacts::default()
        },
        ..picture(NEW)
    };
    let main_shas = HashMap::<String, CommitSha>::new();
    let trial = Trial {
        state_dir: &world.state_dir,
        git: &mocks.git,
        branches: &mocks.host,
        main_shas: &main_shas,
    };
    let approved = Approved {
        trial: &trial,
        conn: &world.conn,
    };
    let settings = Settings::of(&world.state_dir);

    assert!(!picture.approved());
    for _ in 0..2 {
        approved.compare(&settings, &picture).unwrap();
        let same = Picture::same_heads_of(&world.conn, KEY, NEW).unwrap();
        let read = Picture {
            same_heads: same,
            ..picture.clone()
        };
        assert!(read.approved());
    }
}
