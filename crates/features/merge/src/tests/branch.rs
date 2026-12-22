use prw_core::githost::MockGitHost;
use prw_core::githost::Wrote;
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use crate::world::{Mocks, World};

use super::*;

const KEY: &str = "orders#167";
const NOW: i64 = 20_000 * 86_400;

fn merged(name: &str) -> World {
    let mut world = World::new(name);
    let picture = Picture {
        branch: "feature/x-167".into(),
        ..Picture::default()
    };
    world.pr(KEY, Pr::Merged, picture);
    world
}

fn open_on_it(numbers: &'static [&'static str]) -> MockGitHost {
    let mut branches = MockGitHost::new();
    branches
        .expect_open_prs_on()
        .returning(|_, _| Ok(numbers.iter().map(ToString::to_string).collect()));
    branches
}

fn press(ctx: &mut Ctx, branch: &Branch, key: &str) -> (u16, Value) {
    let deleting = match Branch::plan(ctx, key) {
        Ok(deleting) => deleting,
        Err(answer) => return answer,
    };
    let verdict = match branch.call(&deleting) {
        Verdict::Stop(answer) => return answer,
        verdict => verdict,
    };
    Branch::keep_deleted(ctx, &deleting, verdict)
}

fn delete(world: &mut World, branches: &MockGitHost, key: &str) -> (u16, Value) {
    let (repo, pr) = PrKey::parts_of(key);
    let ctx = &mut world.ctx(NOW);
    Branch::branch_with(
        &json!({"repo": repo, "pr": pr}),
        Ok(branches),
        &mut |branch, key| press(ctx, branch, key),
    )
}

#[test]
fn delete_branch_deletes_a_merged_pr_s_branch_once() {
    let mut world = merged("delete");
    let mut branches = open_on_it(&[]);
    branches
        .expect_delete_branch()
        .withf(|repo, branch| repo.repo.as_str() == "acme/orders" && branch == "feature/x-167")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    for press in ["first", "second"] {
        let (status, said) = delete(&mut world, &branches, KEY);
        assert_eq!(status, 200, "{press}: {said}");
    }
}

#[test]
fn a_branch_with_an_open_pr_on_it_stays() {
    let mut world = merged("open-on-it");
    let branches = open_on_it(&["170"]);
    let (status, said) = delete(&mut world, &branches, KEY);
    assert_eq!(status, 409, "{said}");
}

#[test]
fn a_pr_with_no_known_branch_is_refused_and_github_is_not_asked() {
    let mut world = World::new("no-branch");
    world.pr(KEY, Pr::Merged, Picture::default());
    let branches = Mocks::default().host;
    for press in ["first", "second"] {
        let (status, said) = delete(&mut world, &branches, KEY);
        assert_eq!(status, 409, "{press}: {said}");
        assert_eq!(said["ok"], false, "{press}: {said}");
    }
    let note = keep::Keep::on(&world.conn).note_get(BRANCH_DELETED, KEY);
    assert_eq!(note.unwrap(), None);
}

#[test]
fn an_unreadable_picture_stops_the_press_and_github_is_not_asked() {
    let mut world = merged("unread-picture");
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE pictures SET facts = '{' WHERE tbl = ?1 AND key = ?2",
                [PR, KEY],
            )
        })
        .unwrap();
    assert!(Branch::merged(&world.ctx(NOW), KEY).is_ok());
    let (status, said) = delete(&mut world, &Mocks::default().host, KEY);
    assert_eq!(status, 500, "{said}");
    assert_eq!(said["ok"], false, "{said}");
    let told = said["message"].as_str().unwrap();
    assert!(told.contains("is not readable"), "{told}");
}

#[test]
fn an_unknown_pr_is_not_found() {
    let mut world = merged("unknown");
    let branches = MockGitHost::new();
    let (status, said) = delete(&mut world, &branches, "orders#999");
    assert_eq!(status, 404, "{said}");
}

#[test]
fn refused_note_put_failure_logs_and_still_returns_502() {
    let mut world = merged("note-put-fails");
    let mut branches = open_on_it(&[]);
    branches
        .expect_delete_branch()
        .returning(|_, _| Wrote::Refused(prw_core::githost::Why("branch protected".into())));
    world.conn = prw_store::store::Store::open_read(&world.state_dir.db()).unwrap();
    let ((status, said), lines) = prw_core::log::captured(|| delete(&mut world, &branches, KEY));
    assert_eq!(status, 502, "{said}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("save failed (refused note)")),
        "{lines:?}"
    );
}

#[test]
fn the_delete_branch_presses_delete_the_branch() {
    let mut world = merged("delete-presses");
    for (key, branch) in [
        ("orders#168", "feature/y-168"),
        ("orders#169", "feature/z-169"),
    ] {
        world.pr(
            key,
            Pr::Merged,
            Picture {
                branch: branch.into(),
                ..Picture::default()
            },
        );
    }
    let mut branches = open_on_it(&[]);
    branches
        .expect_delete_branch()
        .times(3)
        .returning(|_, _| Wrote::Done(String::new()));

    let ctx = &mut world.ctx(NOW);
    let (status, said) = Branch::branch_with(
        &serde_json::json!({"repo": "orders", "pr": 167}),
        Ok(&branches),
        &mut |branch, key| press(ctx, branch, key),
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["ok"], true, "{said}");

    let ctx = &mut world.ctx(NOW);
    let (status, said) = Branch::branches_with(
        &serde_json::json!({"prs": [
            {"repo": "orders", "pr": 168},
            {"repo": "orders", "pr": 169}
        ]}),
        Ok(&branches),
        &mut |branch, key| press(ctx, branch, key),
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["ok"], true, "{said}");
}

#[test]
fn a_press_with_no_way_to_github_says_not_deleted_once() {
    let one = serde_json::json!({"repo": "orders", "pr": 167});
    let (status, said) = Branch::branch_with(&one, Err("sign in to GitHub first"), &mut |_, _| {
        panic!("no host to ask")
    });
    assert_eq!(status, 502, "{said}");
    assert_eq!(said["message"], "Not deleted: sign in to GitHub first");
}
