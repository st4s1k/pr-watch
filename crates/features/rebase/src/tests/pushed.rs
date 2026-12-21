use prw_core::git::Failed;
use prw_core::githost::Wrote;
use prw_pr::lane::DirectCtx;
use prw_types::prkey::PrKey;

use crate::note::MARKER;
use crate::world::{Mocks, World, KEY, NOW, UPSTREAM};

use super::*;

const AI: &str = "🤖 Written by AI. It can be wrong.";

fn comment_after_a_rebase_on_main(name: &str, wanted: fn(&str) -> bool) {
    let mut world = World::behind(name);
    let mut mocks = Mocks::default();
    mocks.checked_out("0000111");
    mocks
        .git
        .expect_merge_base()
        .returning(|_, _, _| Ok("ffff111".parse().unwrap()));
    mocks
        .git
        .expect_range_diff()
        .returning(|_, _, _, _, _| Err(Failed::Said("no pairs".into())));
    mocks
        .host
        .expect_comment_once()
        .withf(move |_, number, body| *number == prw_types::PrNumber::new(167) && wanted(body))
        .times(1)
        .returning(|_, _, _| Wrote::Done(String::new()));
    let state_dir = world.state_dir.clone();
    let repo = world.repo();
    let pr: PrKey = KEY.parse().unwrap();
    let picture = world.pictured(KEY);
    let folder = world.worktree();
    let rebase = Rebase {
        rebases: mocks.rebases(&state_dir),
        repo: &repo,
        pr: &pr,
        folder: &folder,
        picture: &picture,
    };
    let told = Pushed {
        why: Why::Main,
        base: ("main", UPSTREAM),
        since: None,
    };
    told.after_in(&DirectCtx::on(&mut world.ctx(NOW)), &rebase)
        .unwrap();
}

#[test]
fn a_rebase_on_main_gets_one_comment_with_one_footer() {
    comment_after_a_rebase_on_main("one-comment", |body| {
        body.contains("Rebased on main") && body.matches(AI).count() == 1
    });
}

#[test]
fn the_comment_carries_the_hidden_marker_line_and_nothing_else_of_pr_watch() {
    comment_after_a_rebase_on_main("marker", |body| {
        body.starts_with(&format!("{MARKER}\nRebased on main"))
            && !body.to_lowercase().contains("pr watch")
    });
}
