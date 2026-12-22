use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use prw_core::config::Settings;
use prw_core::git::Failed;
use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_core::log;
use prw_pr::picture::Picture;

use crate::rebase::By;
use crate::world::{picture, Mocks, World, KEY};

use super::*;

fn card() -> Picture {
    Picture {
        key: KEY.into(),
        mine: true,
        ..picture("0000111")
    }
}

fn fetching() -> MockGit {
    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    git
}

fn clone_of_main() -> MockGit {
    let mut git = fetching();
    git.expect_default_branch().returning(|_| "main".into());
    git
}

fn merging(clean: bool) -> MockGit {
    let mut git = clone_of_main();
    git.expect_missing().returning(|_, _| Ok(Vec::new()));
    git.expect_count().returning(|_, _, _| Ok(0));
    git.expect_merges().returning(move |_, _, _| Ok(clean));
    git
}

fn filled_all(
    world: &World,
    git: &MockGit,
    main_shas: &HashMap<String, CommitSha>,
    pictures: Vec<&mut Picture>,
) {
    let branches = Mocks::default().host;
    let trial = Trial {
        state_dir: &world.state_dir,
        git,
        branches: &branches,
        main_shas,
    };
    trial.fill_all(&Settings::of(&world.state_dir), pictures);
}

fn world(name: &str) -> World {
    let world = World::new(name);
    world.worktree();
    world
}

#[test]
fn a_stopped_rebase_is_seen_while_the_rebase_of_another_pr_runs() {
    let world = world("another-runs");
    let mut git = merging(true);
    git.expect_rebasing_from()
        .returning(|_| Some("0000111".into()));
    let other = Turn::take(&world.state_dir, "orders#168", By::Job).unwrap();
    let mut seen = card();
    filled_all(&world, &git, &HashMap::new(), vec![&mut seen]);
    assert!(seen.main_diff.conflicts);
    drop(other);

    let own = Turn::take(&world.state_dir, KEY, By::Job).unwrap();
    let mut seen = card();
    filled_all(&world, &git, &HashMap::new(), vec![&mut seen]);
    assert!(!seen.main_diff.conflicts);
    drop(own);
}

fn counted<T>(calls: &Arc<AtomicUsize>, answer: T) -> T {
    calls.fetch_add(1, Ordering::SeqCst);
    answer
}

fn four_prs_checked(behind: bool) -> (usize, Vec<Picture>) {
    let world = world(if behind {
        "calls-behind"
    } else {
        "calls-level"
    });
    let main: CommitSha = "aaaa111122223333444455556666777788889999".parse().unwrap();
    let main_shas = HashMap::from([("orders".to_string(), main)]);
    let clashing = ["0002111", "0003111"];
    let calls = Arc::new(AtomicUsize::new(0));
    let mut git = MockGit::new();
    git.expect_fetch().times(0);
    let seen = Arc::clone(&calls);
    git.expect_default_branch()
        .returning(move |_| counted(&seen, "main".into()));
    let seen = Arc::clone(&calls);
    git.expect_has_commit()
        .returning(move |_, _| counted(&seen, true));
    let seen = Arc::clone(&calls);
    git.expect_missing()
        .returning(move |_, _| counted(&seen, Ok(Vec::new())));
    let seen = Arc::clone(&calls);
    git.expect_is_ancestor()
        .returning(move |_, _, _| counted(&seen, !behind));
    let seen = Arc::clone(&calls);
    git.expect_count()
        .returning(move |_, _, _| counted(&seen, Ok(if behind { 3 } else { 0 })));
    let seen = Arc::clone(&calls);
    git.expect_merge_base()
        .returning(move |_, _, _| counted(&seen, Ok("bbbb222233334444".parse().unwrap())));
    let seen = Arc::clone(&calls);
    git.expect_resolve()
        .returning(move |_, _| counted(&seen, None));
    let seen = Arc::clone(&calls);
    git.expect_merges()
        .returning(move |_, _, head| counted(&seen, Ok(!behind || !clashing.contains(&head))));
    git.expect_rebasing_from().returning(|_| None);
    let mut four: Vec<Picture> = (0..4)
        .map(|n| Picture {
            key: format!("orders#{}", 170 + n),
            branch: format!("PRJ-{n}-work"),
            head: format!("000{n}111").parse().ok(),
            ..card()
        })
        .collect();
    filled_all(&world, &git, &main_shas, four.iter_mut().collect());
    (calls.load(Ordering::SeqCst), four)
}

#[test]
fn the_trial_merge_asks_git_at_most_three_times_per_pr() {
    let (calls, level) = four_prs_checked(false);
    assert!(
        calls <= 3 * 4 + 2,
        "{calls} git calls for 4 PRs level with main"
    );
    for pr in &level {
        assert!(!pr.main_diff.behind_main, "{}", pr.key);
        assert!(!pr.main_diff.conflicts, "{}", pr.key);
    }

    let (calls, behind) = four_prs_checked(true);
    assert!(
        calls <= 3 * 4 + 2,
        "{calls} git calls for 4 PRs behind main"
    );
    let short = |sha: &str| sha.parse::<CommitSha>().ok();
    for (n, pr) in behind.iter().enumerate() {
        assert!(pr.main_diff.behind_main, "{}", pr.key);
        assert_eq!(pr.main_diff.conflicts, n >= 2, "{}", pr.key);
        assert_eq!(
            (pr.tip.clone(), pr.behind_by, pr.forked.clone()),
            (short("aaaa111"), 3, short("bbbb222")),
            "{}",
            pr.key
        );
    }
}

const MAIN: &str = "aaaa111122223333444455556666777788889999";
const NEXT_MAIN: &str = "dddd111122223333444455556666777788889999";

fn asking(calls: &Arc<AtomicUsize>, failing: usize) -> MockGit {
    let mut git = clone_of_main();
    git.expect_missing().returning(|_, _| Ok(Vec::new()));
    git.expect_rebasing_from().returning(|_| None);
    let seen = Arc::clone(calls);
    git.expect_count()
        .returning(move |_, _, _| counted(&seen, Ok(3)));
    let seen = Arc::clone(calls);
    let merged = AtomicUsize::new(0);
    git.expect_merges().returning(move |_, _, _| {
        let failed = merged.fetch_add(1, Ordering::SeqCst) < failing;
        counted(
            &seen,
            if failed {
                Err(prw_core::GitError::Git("merge-tree died".into()))
            } else {
                Ok(true)
            },
        )
    });
    let seen = Arc::clone(calls);
    git.expect_merge_base()
        .returning(move |_, _, _| counted(&seen, Ok("bbbb222233334444".parse().unwrap())));
    let seen = Arc::clone(calls);
    git.expect_resolve()
        .returning(move |_, _| counted(&seen, "cccc333344445555".parse().ok()));
    git
}

fn checked(world: &World, git: &MockGit, main: Option<&str>, head: &str) -> Picture {
    let main_shas: HashMap<String, CommitSha> = main
        .map(|sha| ("orders".to_string(), sha.parse().unwrap()))
        .into_iter()
        .collect();
    let mut seen = Picture {
        head: head.parse().ok(),
        ..card()
    };
    filled_all(world, git, &main_shas, vec![&mut seen]);
    seen
}

fn asked(calls: &Arc<AtomicUsize>) -> usize {
    calls.swap(0, Ordering::SeqCst)
}

fn merge_facts(pr: &Picture) -> (bool, bool, Option<CommitSha>, u32, Option<CommitSha>) {
    (
        pr.main_diff.behind_main,
        pr.main_diff.conflicts,
        pr.tip.clone(),
        pr.behind_by,
        pr.forked.clone(),
    )
}

#[test]
fn a_second_check_with_the_same_tips_runs_no_trial_merge_git() {
    let world = world("same-tips");
    let calls = Arc::new(AtomicUsize::new(0));
    let git = asking(&calls, 0);
    let first = checked(&world, &git, Some(MAIN), "0000111");
    let first_asked = asked(&calls);
    let second = checked(&world, &git, Some(MAIN), "0000111");
    assert_eq!((first_asked, asked(&calls)), (3, 0));
    let short = |sha: &str| sha.parse::<CommitSha>().ok();
    assert_eq!(
        merge_facts(&first),
        (true, false, short("aaaa111"), 3, short("bbbb222"))
    );
    assert_eq!(merge_facts(&second), merge_facts(&first));
}

#[test]
fn a_new_head_or_a_new_base_is_looked_at_again() {
    let world = world("new-tips");
    let calls = Arc::new(AtomicUsize::new(0));
    let git = asking(&calls, 0);
    let mut seen = Vec::new();
    for (main, head) in [
        (MAIN, "0000111"),
        (MAIN, "0000222"),
        (NEXT_MAIN, "0000222"),
        (NEXT_MAIN, "0000222"),
    ] {
        checked(&world, &git, Some(main), head);
        seen.push(asked(&calls));
    }
    assert_eq!(seen, [3, 3, 3, 0]);
}

#[test]
fn a_check_keeps_only_the_answers_it_used() {
    let world = world("used-tips");
    let calls = Arc::new(AtomicUsize::new(0));
    let git = asking(&calls, 0);
    let mut seen = Vec::new();
    for head in ["0000111", "0000222", "0000111"] {
        checked(&world, &git, Some(MAIN), head);
        seen.push(asked(&calls));
    }
    assert_eq!(seen, [3, 3, 3]);
}

#[test]
fn a_base_known_only_by_its_name_is_looked_at_every_time() {
    let world = world("named-base");
    let calls = Arc::new(AtomicUsize::new(0));
    let git = asking(&calls, 0);
    checked(&world, &git, None, "0000111");
    let first_asked = asked(&calls);
    checked(&world, &git, None, "0000111");
    assert_eq!((first_asked, asked(&calls)), (4, 4));
}

#[test]
fn a_failed_look_is_tried_again_in_the_next_check() {
    let world = world("failed-look");
    let calls = Arc::new(AtomicUsize::new(0));
    let git = asking(&calls, 1);
    let failed = checked(&world, &git, Some(MAIN), "0000111");
    let first_asked = asked(&calls);
    let again = checked(&world, &git, Some(MAIN), "0000111");
    assert_eq!((first_asked, asked(&calls)), (2, 3));
    assert_eq!(
        (
            failed.merge_facts.not_compared,
            again.merge_facts.not_compared
        ),
        (true, false)
    );
}

#[test]
fn two_clone_folders_with_the_same_shas_do_not_share_answers() {
    let calls = Arc::new(AtomicUsize::new(0));
    let git = asking(&calls, 0);
    let mut seen = Vec::new();
    for name in ["clone-one", "clone-two"] {
        let world = world(name);
        checked(&world, &git, Some(MAIN), "0000111");
        seen.push(asked(&calls));
    }
    assert_eq!(seen, [3, 3]);
}

#[derive(Default)]
struct CloneAsks {
    branches: AtomicUsize,
    missing: std::sync::Mutex<Vec<Vec<String>>>,
}

impl CloneAsks {
    fn round(&self) -> (usize, Vec<Vec<String>>) {
        let missing = std::mem::take(&mut *self.missing.lock().unwrap());
        (self.branches.swap(0, Ordering::SeqCst), missing)
    }
}

fn telling(asks: &Arc<CloneAsks>, failing: usize) -> MockGit {
    let mut git = fetching();
    let seen = Arc::clone(asks);
    git.expect_default_branch().returning(move |_| {
        seen.branches.fetch_add(1, Ordering::SeqCst);
        "main".into()
    });
    let seen = Arc::clone(asks);
    let told = AtomicUsize::new(0);
    git.expect_missing().returning(move |_, shas| {
        let mut asked = seen.missing.lock().unwrap();
        asked.push(shas.iter().map(ToString::to_string).collect());
        if told.fetch_add(1, Ordering::SeqCst) < failing {
            Err(Failed::Said("cat-file died".into()))
        } else {
            Ok(Vec::new())
        }
    });
    git.expect_count().returning(|_, _, _| Ok(0));
    git.expect_merges().returning(|_, _, _| Ok(true));
    git.expect_rebasing_from().returning(|_| None);
    git
}

fn shas(of: &[&str]) -> Vec<Vec<String>> {
    vec![of.iter().map(ToString::to_string).collect()]
}

#[test]
fn a_second_check_with_the_same_tips_asks_nothing_about_the_clone() {
    let world = world("same-clone");
    let asks = Arc::new(CloneAsks::default());
    let git = telling(&asks, 0);
    checked(&world, &git, Some(MAIN), "0000111");
    let first = asks.round();
    checked(&world, &git, Some(MAIN), "0000111");
    assert_eq!(
        (first, asks.round()),
        ((1, shas(&[MAIN, "0000111"])), (0, Vec::new()))
    );
}

#[test]
fn a_new_head_is_the_only_sha_asked_about() {
    let world = world("new-head-asked");
    let asks = Arc::new(CloneAsks::default());
    let git = telling(&asks, 0);
    let mut seen = Vec::new();
    for head in ["0000111", "0000222", "0000111"] {
        checked(&world, &git, Some(MAIN), head);
        seen.push(asks.round().1);
    }
    assert_eq!(
        seen,
        [
            shas(&[MAIN, "0000111"]),
            shas(&["0000222"]),
            shas(&["0000111"])
        ]
    );
}

#[test]
fn a_clone_made_again_is_asked_about_again() {
    let world = world("clone-again");
    let asks = Arc::new(CloneAsks::default());
    let git = telling(&asks, 0);
    checked(&world, &git, Some(MAIN), "0000111");
    asks.round();
    let made = world.state_dir.checkouts().join(".repos/orders/.git");
    let born = || std::fs::metadata(&made).unwrap().created().unwrap();
    let first = born();
    while born() == first {
        std::fs::remove_dir_all(&made).unwrap();
        std::fs::create_dir_all(&made).unwrap();
    }
    checked(&world, &git, Some(MAIN), "0000111");
    assert_eq!(asks.round(), (1, shas(&[MAIN, "0000111"])));
}

#[test]
fn a_failed_ask_about_the_clone_keeps_nothing() {
    let world = world("clone-ask-failed");
    let asks = Arc::new(CloneAsks::default());
    let git = telling(&asks, 2);
    let failed = checked(&world, &git, Some(MAIN), "0000111");
    asks.round();
    checked(&world, &git, Some(MAIN), "0000111");
    assert!(failed.merge_facts.not_compared);
    assert_eq!(asks.round(), (1, shas(&[MAIN, "0000111"])));
}

#[test]
fn a_repo_that_cannot_be_cloned_is_tried_once_and_each_pr_keeps_its_error() {
    let world = World::new("no-clone");
    let mut git = MockGit::new();
    git.expect_fetch().never();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_missing().returning(|_, _| Ok(Vec::new()));
    git.expect_rebasing_from().returning(|_| None);
    let mut host = MockGitHost::new();
    host.expect_clone_repo()
        .times(1)
        .returning(|_, _| Err(Failed::Said("no access to acme/orders".into())));
    let mut three: Vec<Picture> = (0..3)
        .map(|n| Picture {
            branch: format!("PRJ-{n}-work"),
            ..card()
        })
        .collect();
    let main_shas = HashMap::new();
    let trial = Trial {
        state_dir: &world.state_dir,
        git: &git,
        branches: &host,
        main_shas: &main_shas,
    };
    let ((), lines) = log::captured(|| {
        trial.fill_all(&Settings::of(&world.state_dir), three.iter_mut().collect());
    });
    let said = lines
        .iter()
        .filter(|line| line.contains("no trial merge") && line.contains("no access to acme/orders"))
        .count();
    assert_eq!(said, 3, "{lines:?}");
    assert!(three.iter().all(|one| one.merge_facts.not_compared));
}

fn watching_many(world: &World, repos: usize) {
    let entries: Vec<serde_json::Value> = (0..repos)
        .map(|n| serde_json::json!({"repo": format!("acme/shop{n}"), "name": format!("shop{n}")}))
        .collect();
    let config = serde_json::json!({"me": "me", "notifications": false, "repos": entries});
    std::fs::write(world.state_dir.config(), config.to_string()).unwrap();
}

fn owner_calls_per_picture(repos: usize) -> usize {
    let world = world("owner-calls");
    watching_many(&world, repos);
    let mut git = merging(true);
    git.expect_rebasing_from().returning(|_| None);
    let mut host = Mocks::default().host;
    host.expect_clone_repo().returning(|_, _| Ok(()));
    let mut pictures: Vec<Picture> = (0..repos)
        .flat_map(|n| {
            (0..2).map(move |m| Picture {
                key: format!("shop{n}#{}", 100 + m),
                branch: format!("SHOP-{m}-work"),
                ..card()
            })
        })
        .collect();
    let main_shas = HashMap::new();
    let trial = Trial {
        state_dir: &world.state_dir,
        git: &git,
        branches: &host,
        main_shas: &main_shas,
    };
    reset_owner_calls();
    trial.fill_all(
        &Settings::of(&world.state_dir),
        pictures.iter_mut().collect(),
    );
    owner_calls() / pictures.len()
}

#[test]
fn the_owner_of_a_pr_is_looked_up_once_whatever_the_number_of_repos() {
    assert_eq!(
        (owner_calls_per_picture(10), owner_calls_per_picture(40)),
        (1, 1)
    );
}
