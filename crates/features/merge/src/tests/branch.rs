use prw_core::githost::MockGitHost;
use prw_core::githost::Wrote;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use crate::world::World;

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

fn delete(world: &mut World, branches: &MockGitHost, key: &str) -> (u16, Value) {
    Branch { branches }.delete_one(&mut world.ctx(NOW), key)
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
