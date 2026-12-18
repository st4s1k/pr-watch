use std::panic::{catch_unwind, AssertUnwindSafe};

use prw_core::git::MockGit;
use prw_core::githost::{MockGitHost, PrState, ThreadTalk, Wrote};
use prw_pr::pr::Pr;
use prw_store::keep::{self, Say};

use crate::note::PushNote;
use crate::post::Post;
use crate::pushworld::{no_local_branch, picture, Mocks, World, KEY, NOW};

fn pushes() -> MockGit {
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    git.expect_push_leased().returning(|_, _, _| Ok(()));
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    no_local_branch(&mut git);
    git
}

fn run(world: &mut World, git: MockGit, host: MockGitHost) {
    let job = world.job(KEY);
    let state_dir = world.state_dir.clone();
    let mocks = Mocks {
        git,
        host,
        ..Mocks::default()
    };
    mocks
        .parts()
        .push()
        .run(&mut world.ctx(NOW), &state_dir, KEY, &job)
        .unwrap();
}

fn quiet(host: &mut MockGitHost) {
    host.expect_state().return_const(PrState::Open);
    host.expect_thread_talk()
        .returning(|_, _| Ok(Some(ThreadTalk::default())));
}

#[test]
fn replies_still_go_out_when_the_app_is_killed_while_it_posts_the_push_s_note() {
    let mut world = World::new("hunt-killed");
    world.pr(KEY, Pr::Pushing, picture("aaaa111"));
    world.staged(KEY, "aaaa111", "aaaa111");
    world.reply(KEY, "t-1", "Renamed.");
    let id = world.written(KEY)[0].id;
    PushNote::keep_for(&mut world.ctx(NOW), KEY, "1. Renamed the helper.").unwrap();

    let mut killed = MockGitHost::new();
    quiet(&mut killed);
    killed
        .expect_comment_once()
        .returning(|_, _, _| panic!("killed"));
    let died = catch_unwind(AssertUnwindSafe(|| {
        run(&mut world, pushes(), killed);
    }));
    assert!(died.is_err());
    assert_eq!(world.state(KEY), Pr::Pushing);

    let mut host = MockGitHost::new();
    quiet(&mut host);
    host.expect_comment_once()
        .returning(|_, _, _| Wrote::Done(String::new()));
    host.expect_reply()
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    run(&mut world, pushes(), host);
    assert_eq!(world.state(KEY), Pr::InReview);
    let repo = world.repo();
    let mut post_host = MockGitHost::new();
    quiet(&mut post_host);
    post_host
        .expect_reply()
        .returning(|_, _, _, _| Wrote::Done(String::new()));
    Post::of(&post_host).due(&mut world.ctx(NOW + 3600), &repo, KEY);

    let state = keep::Replies::on(&world.conn).state(id).unwrap();
    assert_eq!(state, Some(Say::Posted));
}
