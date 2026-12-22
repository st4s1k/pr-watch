use prw_core::githost::{Keyed, MockGitHost, Wrote};
use prw_core::HostError;
use prw_pr::engine::PR;
use prw_pr::picture::{BranchState, Picture};
use prw_pr::pr::Pr;

use crate::world::{Mocks, World};

use super::*;

const KEY: &str = "orders#167";
const NOW: i64 = 20_000 * 86_400;
const TIP: &str = "a000167";
const PUSHED: &str = "b000167";

fn branch_at(name: &str, tip: Option<&str>) -> Picture {
    Picture {
        branch: name.into(),
        branch_state: BranchState {
            branch_there: true,
            branch_tip: tip.map(|tip| tip.parse().unwrap()),
            ..BranchState::default()
        },
        ..Picture::default()
    }
}

fn merged_with(name: &str, picture: Picture) -> World {
    let mut world = World::new(name);
    world.pr(KEY, Pr::Merged, picture);
    world
}

fn merged(name: &str) -> World {
    merged_with(name, branch_at("feature/x-167", Some(TIP)))
}

fn open_on_it(numbers: &'static [&'static str]) -> MockGitHost {
    let mut branches = MockGitHost::new();
    branches
        .expect_open_prs_on()
        .returning(|_, _| Ok(numbers.iter().map(ToString::to_string).collect()));
    branches
}

fn free_at(tip: fn(&str) -> Option<&'static str>) -> MockGitHost {
    let mut branches = open_on_it(&[]);
    branches.expect_branch_tips().returning(move |_, names, _| {
        Ok(names
            .iter()
            .map(|name| Keyed {
                key: name.clone(),
                result: Ok(tip(name).map(|tip| tip.parse().unwrap())),
            })
            .collect())
    });
    branches
}

fn is_noted_deleted(world: &World) -> bool {
    let note = keep::Keep::on(&world.conn).note_get(BRANCH_DELETED, KEY);
    note.unwrap().is_some()
}

fn press(ctx: &mut Ctx, branch: &Branch, asked: &AskedPr) -> (u16, Value) {
    let deleting = match Branch::plan(ctx, asked) {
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
    delete_asked_at(world, branches, key, Some(TIP))
}

fn delete_asked_at(
    world: &mut World,
    branches: &MockGitHost,
    key: &str,
    tip: Option<&str>,
) -> (u16, Value) {
    let (repo, pr) = PrKey::parts_of(key);
    let ctx = &mut world.ctx(NOW);
    Branch::branch_with(
        &json!({"repo": repo, "pr": pr, "tip": tip}),
        Ok(branches),
        &mut |branch, asked| press(ctx, branch, asked),
    )
}

#[test]
fn delete_branch_deletes_a_merged_pr_s_branch_once() {
    let mut world = merged("delete");
    let mut branches = free_at(|_| Some(TIP));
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
fn a_branch_with_commits_pushed_since_the_last_check_stays() {
    let mut world = merged("moved");
    let mut branches = free_at(|_| Some(PUSHED));
    branches.expect_delete_branch().times(0);
    for press in ["first", "second"] {
        let (status, said) = delete(&mut world, &branches, KEY);
        assert_eq!(status, 409, "{press}: {said}");
        assert_eq!(
            said["message"],
            "Not deleted: feature/x-167 got new commits since the last check. The next check names them, then press Delete branch again."
        );
        assert!(!is_noted_deleted(&world), "{press}");
    }
}

#[test]
fn a_branch_already_gone_on_github_is_noted_as_deleted() {
    let mut world = merged("gone");
    let mut branches = free_at(|_| None);
    branches.expect_delete_branch().times(0);
    let (status, said) = delete(&mut world, &branches, KEY);
    assert_eq!(status, 200, "{said}");
    assert_eq!(
        said["message"],
        "feature/x-167 was already deleted on GitHub"
    );
    assert!(is_noted_deleted(&world));
}

#[test]
fn a_branch_the_last_check_saw_gone_goes_only_when_it_is_still_gone() {
    let gone = Picture {
        branch: "feature/x-167".into(),
        ..Picture::default()
    };
    let mut world = merged_with("back", gone);
    let (status, said) = delete(&mut world, &free_at(|_| Some(PUSHED)), KEY);
    assert_eq!(status, 409, "{said}");
    let (status, said) = delete(&mut world, &free_at(|_| None), KEY);
    assert_eq!(status, 200, "{said}");
}

#[test]
fn a_branch_whose_tip_github_does_not_say_stays() {
    let mut unanswered = open_on_it(&[]);
    unanswered
        .expect_branch_tips()
        .returning(|_, _, _| Err(HostError::TimedOut));
    let mut unread = open_on_it(&[]);
    unread.expect_branch_tips().returning(|_, names, _| {
        Ok(vec![Keyed {
            key: names[0].clone(),
            result: Err(HostError::TimedOut),
        }])
    });
    for (case, branches) in [("unanswered", unanswered), ("unread", unread)] {
        let mut world = merged(&format!("tip-{case}"));
        let (status, said) = delete(&mut world, &branches, KEY);
        assert_eq!(status, 502, "{case}: {said}");
        assert_eq!(
            said["message"],
            "Not deleted: GitHub did not say where feature/x-167 stands: GitHub did not answer in time"
        );
        assert!(!is_noted_deleted(&world), "{case}");
    }
}

#[test]
fn a_branch_whose_tip_was_never_read_stays_and_github_is_not_asked() {
    let mut world = merged_with("no-tip", branch_at("feature/x-167", None));
    let (status, said) = delete(&mut world, &Mocks::default().host, KEY);
    assert_eq!(status, 409, "{said}");
    assert_eq!(
        said["message"],
        "Not deleted: PR Watch has not read where feature/x-167 stands: try again after the next check"
    );
}

#[test]
fn a_press_on_two_deletes_the_one_that_stands_and_names_the_one_that_moved() {
    let mut world = merged("two");
    world.pr(
        "orders#168",
        Pr::Merged,
        branch_at("feature/y-168", Some(TIP)),
    );
    let mut branches = free_at(|name| Some(if name == "feature/y-168" { PUSHED } else { TIP }));
    branches
        .expect_delete_branch()
        .withf(|_, branch| branch == "feature/x-167")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let ctx = &mut world.ctx(NOW);
    let (_, said) = Branch::branches_with(
        &json!({"prs": [{"repo": "orders", "pr": 167, "tip": TIP}, {"repo": "orders", "pr": 168, "tip": TIP}]}),
        Ok(&branches),
        &mut |branch, asked| press(ctx, branch, asked),
    );
    assert_eq!(
        said["message"],
        "Deleted 1 of 2 merged branches on GitHub; Not deleted: feature/y-168 got new commits since the last check. The next check names them, then press Delete branch again."
    );
}

#[test]
fn a_push_kept_while_the_question_was_open_stops_the_press_and_github_is_not_asked() {
    let mut world = merged_with("asked-before", branch_at("feature/x-167", Some(PUSHED)));
    let (status, said) = delete(&mut world, &Mocks::default().host, KEY);
    assert_eq!(status, 409, "{said}");
    assert_eq!(
        said["message"],
        "Not deleted: feature/x-167 got new commits since the question opened. Press Delete branch again: it names them now."
    );
    assert!(!is_noted_deleted(&world));

    let mut branches = free_at(|_| Some(PUSHED));
    branches
        .expect_delete_branch()
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let (status, said) = delete_asked_at(&mut world, &branches, KEY, Some(PUSHED));
    assert_eq!(status, 200, "the question names them now: {said}");
}

#[test]
fn a_press_on_two_leaves_the_one_pushed_to_while_the_question_was_open() {
    let mut world = merged("two-asked-before");
    world.pr(
        "orders#168",
        Pr::Merged,
        branch_at("feature/y-168", Some(PUSHED)),
    );
    let mut branches = free_at(|name| Some(if name == "feature/y-168" { PUSHED } else { TIP }));
    branches
        .expect_delete_branch()
        .withf(|_, branch| branch == "feature/x-167")
        .times(1)
        .returning(|_, _| Wrote::Done(String::new()));
    let ctx = &mut world.ctx(NOW);
    let (_, said) = Branch::branches_with(
        &json!({"prs": [{"repo": "orders", "pr": 167, "tip": TIP}, {"repo": "orders", "pr": 168, "tip": TIP}]}),
        Ok(&branches),
        &mut |branch, asked| press(ctx, branch, asked),
    );
    assert_eq!(
        said["message"],
        "Deleted 1 of 2 merged branches on GitHub; Not deleted: feature/y-168 got new commits since the question opened. Press Delete branch again: it names them now."
    );
}

#[test]
fn a_press_whose_question_knew_no_tip_stops_and_github_is_not_asked() {
    let mut world = merged("asked-no-tip");
    let (status, said) = delete_asked_at(&mut world, &Mocks::default().host, KEY, None);
    assert_eq!(status, 409, "{said}");
    assert_eq!(
        said["message"],
        "Not deleted: PR Watch has not read where feature/x-167 stands: try again after the next check"
    );
}

#[test]
fn a_press_with_a_tip_that_is_no_commit_is_refused() {
    let mut world = merged("asked-bad-tip");
    let (status, said) = delete_asked_at(&mut world, &Mocks::default().host, KEY, Some("no sha"));
    assert_eq!(status, 400, "{said}");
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
    assert!(!is_noted_deleted(&world));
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
    assert!(
        told.contains("cannot read what it stored about orders#167"),
        "{told}"
    );
    assert!(!told.contains("EOF") && !told.contains("column"), "{told}");
}

#[test]
fn an_unreadable_already_deleted_note_stops_the_press_and_github_is_not_asked() {
    let mut world = merged("unread-deleted-note");
    keep::Keep::on(&world.conn)
        .note_put(BRANCH_DELETED, KEY, "1")
        .unwrap();
    let damaged = world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE serve SET value = x'ff' WHERE name LIKE '%' || ?1 || '%' || ?2",
                [BRANCH_DELETED, KEY],
            )
        })
        .unwrap();
    assert_eq!(damaged, 1);
    assert!(world.ctx(NOW).picture(KEY).is_ok());
    let (status, said) = delete(&mut world, &Mocks::default().host, KEY);
    assert_eq!(status, 500, "{said}");
    assert_eq!(said["ok"], false, "{said}");
    assert_ne!(said["message"], "", "{said}");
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
    let mut branches = free_at(|_| Some(TIP));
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
        world.pr(key, Pr::Merged, branch_at(branch, Some(TIP)));
    }
    let mut branches = free_at(|_| Some(TIP));
    branches
        .expect_delete_branch()
        .times(3)
        .returning(|_, _| Wrote::Done(String::new()));

    let ctx = &mut world.ctx(NOW);
    let (status, said) = Branch::branch_with(
        &serde_json::json!({"repo": "orders", "pr": 167, "tip": TIP}),
        Ok(&branches),
        &mut |branch, asked| press(ctx, branch, asked),
    );
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["ok"], true, "{said}");

    let ctx = &mut world.ctx(NOW);
    let (status, said) = Branch::branches_with(
        &serde_json::json!({"prs": [
            {"repo": "orders", "pr": 168, "tip": TIP},
            {"repo": "orders", "pr": 169, "tip": TIP}
        ]}),
        Ok(&branches),
        &mut |branch, asked| press(ctx, branch, asked),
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
