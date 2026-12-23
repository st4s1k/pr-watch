use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use mockall::predicate::eq;
use mockall::Sequence;

use crate::CheckoutsError;
use prw_core::filelock::FileLock;
use prw_core::git::{Aside, Failed, Files, MockGit, SetAside};
use prw_core::githost::MockGitHost;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use super::*;

const NOW: i64 = 1_000_000;

pub(crate) struct Home {
    folder: PathBuf,
    state: StateDir,
}

impl Home {
    pub(crate) fn new(name: &str) -> Home {
        let folder =
            std::env::temp_dir().join(format!("prw-checkouts-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        Home {
            state: StateDir::new(&folder),
            folder,
        }
    }

    pub(crate) fn repo() -> Repo {
        Repo {
            me: "me".parse().ok(),
            ..Repo::at("", "acme/orders".parse().unwrap())
        }
    }

    fn pr() -> PrKey {
        PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(167))
    }

    fn git_folder(place: PathBuf) -> PathBuf {
        fs::create_dir_all(place.join(".git")).unwrap();
        place
    }

    fn clone_at(&self) -> PathBuf {
        self.state.checkouts().join(".repos").join("orders")
    }

    fn cloned(&self) -> PathBuf {
        Self::git_folder(self.clone_at())
    }

    pub(crate) fn worktree_at(&self) -> PathBuf {
        self.state.pr_worktree(&Self::pr())
    }

    fn worktree(&self) -> PathBuf {
        Self::git_folder(self.worktree_at())
    }

    pub(crate) fn checkouts<'a>(
        &'a self,
        git: &'a MockGit,
        branches: &'a MockGitHost,
    ) -> Checkouts<'a> {
        Checkouts::new(&self.state, git, branches)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

pub(crate) fn no_host() -> MockGitHost {
    MockGitHost::new()
}

fn no_git() -> MockGit {
    MockGit::new()
}

pub(crate) fn fetched() -> MockGit {
    let mut git = no_git();
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit().returning(|_, _| true);
    git
}

fn held() -> MockGit {
    let mut git = fetched();
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    git
}

#[test]
fn a_missing_worktree_is_added_detached_at_the_head() {
    let home = Home::new("add");
    let clone = home.cloned();
    let place = home.worktree_at();
    let mut git = fetched();
    git.expect_prune_worktrees().returning(|_| ());
    let expected = place.clone();
    git.expect_add_worktree()
        .withf(move |dir, at, target| dir == clone && at == expected && target == "aaaa111")
        .times(1)
        .returning(|_, _, _| Ok(()));
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let found = home.checkouts(&git, &branches).ensure(
        &Home::repo(),
        &Home::pr(),
        "topic",
        Some(&head),
        false,
    );
    assert_eq!(found.unwrap(), place);
}

#[test]
fn a_missing_clone_is_cloned_once() {
    let home = Home::new("clone");
    let clone = home.clone_at();
    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    let mut branches = MockGitHost::new();
    let beside = clone.parent().unwrap().to_path_buf();
    branches
        .expect_clone_repo()
        .withf(move |repo, to| {
            let to = Path::new(to);
            repo.name.as_str() == "orders"
                && to.parent() == Some(beside.as_path())
                && to
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("orders#new-")
        })
        .times(1)
        .returning(|_, to| {
            fs::create_dir_all(to).unwrap();
            Ok(())
        });
    let found = home
        .checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"]);
    assert_eq!(found.unwrap(), clone);
}

#[test]
fn one_job_at_a_time_clones_and_fetches_a_repo() {
    let home = Home::new("alone");
    fs::create_dir_all(home.clone_at().parent().unwrap()).unwrap();
    let lock = home.clone_at().with_extension("lock");
    let alone = |lock: PathBuf| move || FileLock::try_take(&lock).unwrap().is_none();
    let (cloning, fetching) = (alone(lock.clone()), alone(lock.clone()));
    let mut branches = MockGitHost::new();
    branches
        .expect_clone_repo()
        .times(1)
        .returning(move |_, to| {
            assert!(cloning(), "a second job can clone into the same folder");
            fs::create_dir_all(to).unwrap();
            Ok(())
        });
    let mut git = MockGit::new();
    git.expect_fetch().times(1).returning(move |_, _| {
        assert!(fetching(), "a second job can fetch into the same clone");
        Ok(())
    });
    home.checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"])
        .unwrap();
    assert!(FileLock::try_take(&lock).unwrap().is_some());
}

#[test]
fn a_failed_fetch_is_not_tried_again() {
    let home = Home::new("failed-fetch");
    home.cloned();
    let mut git = MockGit::new();
    git.expect_fetch()
        .times(1)
        .returning(|_, _| Err(Failed::Said("authentication failed".into())));
    git.expect_expanded_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    let branches = no_host();
    let why = home
        .checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"])
        .unwrap_err();
    assert_eq!(why.to_string(), "orders: authentication failed");
}

fn older(home: &Home, seconds: u64) {
    let before = SystemTime::now() - Duration::from_secs(seconds);
    for stamp in fs::read_dir(home.clone_at().join(".git/prw-fetched")).unwrap() {
        let stamp = stamp.unwrap().path();
        if !stamp.ends_with("pushed") {
            fs::File::options()
                .write(true)
                .open(stamp)
                .unwrap()
                .set_modified(before)
                .unwrap();
        }
    }
}

fn reading(times: usize) -> MockGit {
    let mut git = MockGit::new();
    git.expect_fetch().times(times).returning(|_, _| Ok(()));
    git.expect_resolve()
        .returning(|_, _| Some("aaaa111".parse().unwrap()));
    git
}

#[test]
fn two_reads_of_one_branch_in_a_row_fetch_once() {
    let home = Home::new("read-twice");
    let clone = home.cloned();
    let git = reading(1);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    assert_eq!(
        checkouts.clone_read(&Home::repo(), &["main"]).unwrap(),
        clone
    );
    assert_eq!(
        checkouts.clone_read(&Home::repo(), &["main"]).unwrap(),
        clone
    );
}

#[test]
fn a_stamp_older_than_30_seconds_fetches_again() {
    let home = Home::new("read-old");
    home.cloned();
    let git = reading(2);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    older(&home, 31);
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    older(&home, 29);
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
}

#[test]
fn a_stamp_dated_in_the_future_is_not_fresh() {
    let home = Home::new("read-future");
    home.cloned();
    let git = reading(2);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    for stamp in fs::read_dir(home.clone_at().join(".git/prw-fetched")).unwrap() {
        fs::File::options()
            .write(true)
            .open(stamp.unwrap().path())
            .unwrap()
            .set_modified(SystemTime::now() + Duration::from_secs(3600))
            .unwrap();
    }
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
}

#[test]
fn each_ref_has_its_own_stamp() {
    let home = Home::new("read-refs");
    home.cloned();
    let git = reading(2);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    let (repo, pr) = (Home::repo(), prw_types::PrNumber::new(7));
    checkouts.clone_read_pr(&repo, pr).unwrap();
    checkouts.clone_read(&repo, &["main"]).unwrap();
    checkouts.clone_read_pr(&repo, pr).unwrap();
}

#[test]
fn eight_reads_at_once_fetch_once() {
    let home = Home::new("read-eight");
    home.cloned();
    let mut git = MockGit::new();
    git.expect_fetch().times(1).returning(|_, _| {
        std::thread::sleep(Duration::from_millis(60));
        Ok(())
    });
    git.expect_resolve()
        .returning(|_, _| Some("aaaa111".parse().unwrap()));
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| checkouts.clone_read(&Home::repo(), &["main"]).unwrap());
        }
    });
}

#[test]
fn a_fetch_that_must_be_exact_always_fetches_and_warms_the_reads() {
    let home = Home::new("read-exact");
    home.cloned();
    let git = reading(2);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    checkouts.clone_fetch(&Home::repo(), &["main"]).unwrap();
    checkouts.clone_fetch(&Home::repo(), &["main"]).unwrap();
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
}

#[test]
fn a_read_right_after_a_push_fetches_and_so_does_the_next_one() {
    let home = Home::new("read-pushed");
    home.cloned();
    let git = reading(3);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    checkouts.pushed(&Home::repo());
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
}

#[test]
fn a_push_marker_older_than_30_seconds_lets_the_stamps_count() {
    let home = Home::new("read-pushed-old");
    home.cloned();
    let git = reading(1);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    checkouts.pushed(&Home::repo());
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    fs::File::options()
        .write(true)
        .open(home.clone_at().join(".git/prw-fetched/pushed"))
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(31))
        .unwrap();
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
}

#[test]
fn a_failed_fetch_leaves_no_stamp_and_the_next_read_fetches() {
    let home = Home::new("read-failed");
    home.cloned();
    let mut git = MockGit::new();
    let mut order = Sequence::new();
    git.expect_fetch()
        .times(1)
        .in_sequence(&mut order)
        .returning(|_, _| Err(Failed::Said("authentication failed".into())));
    git.expect_expanded_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    git.expect_fetch()
        .times(1)
        .in_sequence(&mut order)
        .returning(|_, _| Ok(()));
    git.expect_resolve()
        .returning(|_, _| Some("aaaa111".parse().unwrap()));
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    let why = checkouts.clone_read(&Home::repo(), &["main"]).unwrap_err();
    assert_eq!(why.to_string(), "orders: authentication failed");
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
}

#[test]
fn a_fresh_stamp_for_a_ref_that_is_gone_fetches() {
    let home = Home::new("read-gone");
    home.cloned();
    let mut git = MockGit::new();
    git.expect_fetch().times(2).returning(|_, _| Ok(()));
    git.expect_resolve().returning(|_, _| None);
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
}

#[test]
fn a_stamp_never_makes_a_git_folder() {
    let home = Home::new("read-no-git");
    let clone = home.clone_at();
    let mut git = MockGit::new();
    git.expect_fetch().times(2).returning(|_, _| Ok(()));
    let mut branches = MockGitHost::new();
    branches.expect_clone_repo().returning(|_, to| {
        fs::create_dir_all(to).unwrap();
        Ok(())
    });
    let checkouts = home.checkouts(&git, &branches);
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    checkouts.clone_read(&Home::repo(), &["main"]).unwrap();
    checkouts.pushed(&Home::repo());
    assert!(!clone.join(".git").exists());
}

#[test]
fn keep_moves_the_changes_onto_the_head_and_stages_them() {
    let home = Home::new("keep");
    home.cloned();
    let place = home.worktree();
    let mut git = held();
    let aside = Aside::new("1111111".parse().unwrap());
    let returned = aside.clone();
    let at = place.clone();
    git.expect_set_aside()
        .withf(move |dir, what| dir == at && *what == SetAside::All)
        .times(1)
        .returning(move |_, _| Ok(Some(returned.clone())));
    let at = place.clone();
    git.expect_detach()
        .withf(move |dir, target| dir == at && target == "aaaa111")
        .times(1)
        .returning(|_, _| Ok(()));
    let at = place.clone();
    let expected = aside.clone();
    git.expect_bring_back()
        .withf(move |dir, back, with_index| dir == at && *back == expected && !with_index)
        .times(1)
        .returning(|_, _, _| Ok(()));
    let at = place.clone();
    git.expect_add_all()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let found =
        home.checkouts(&git, &branches)
            .keep(&Home::repo(), &Home::pr(), "topic", Some(&head));
    assert_eq!(found.unwrap(), place);
}

#[test]
fn keep_with_nothing_to_stash_refuses_before_detaching() {
    let home = Home::new("keep-clean");
    home.cloned();
    let place = home.worktree();
    let mut git = held();
    let at = place.clone();
    git.expect_set_aside()
        .withf(move |dir, what| dir == at && *what == SetAside::All)
        .times(1)
        .returning(|_, _| Ok(None));
    git.expect_detach().never();
    git.expect_bring_back().never();
    git.expect_add_all().never();
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let found =
        home.checkouts(&git, &branches)
            .keep(&Home::repo(), &Home::pr(), "topic", Some(&head));
    assert!(matches!(found, Err(CheckoutsError::NothingToKeep(repo)) if repo == "orders"));
}

#[test]
fn keep_that_clashes_puts_the_changes_back_on_the_old_head() {
    let home = Home::new("clash");
    home.cloned();
    let place = home.worktree();
    let mut git = held();
    let aside = Aside::new("2222222".parse().unwrap());
    let returned = aside.clone();
    git.expect_set_aside()
        .returning(move |_, _| Ok(Some(returned.clone())));
    git.expect_detach()
        .withf(|_, target| target == "aaaa111")
        .returning(|_, _| Ok(()));
    let expected = aside.clone();
    git.expect_bring_back()
        .withf(move |_, back, with_index| *back == expected && !with_index)
        .times(1)
        .returning(|_, _, _| Err(Failed::Said("conflict".into())));
    let at = place.clone();
    git.expect_reset_hard()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let at = place.clone();
    git.expect_remove_untracked()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let at = place.clone();
    git.expect_detach()
        .withf(move |dir, target| dir == at && target == "bbbb222")
        .times(1)
        .returning(|_, _| Ok(()));
    let at = place.clone();
    git.expect_bring_back()
        .withf(move |dir, back, with_index| dir == at && *back == aside && *with_index)
        .times(1)
        .returning(|_, _, _| Ok(()));
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let found =
        home.checkouts(&git, &branches)
            .keep(&Home::repo(), &Home::pr(), "topic", Some(&head));
    assert!(matches!(found, Err(CheckoutsError::Clash(repo)) if repo == "orders"));
}

#[test]
fn throw_away_stashes_under_the_prs_mark_and_cleans_at_the_head() {
    let home = Home::new("throw");
    home.cloned();
    let place = home.worktree();
    let mut git = fetched();
    let name = format!("pr-watch: orders#167 leftovers {}", clock::stamp(NOW));
    let at = place.clone();
    git.expect_set_aside()
        .withf(move |dir, what| dir == at && *what == SetAside::Named(name.clone()))
        .times(1)
        .returning(|_, _| Ok(None));
    let at = place.clone();
    git.expect_force_detach()
        .withf(move |dir, target| dir == at && target == "aaaa111")
        .times(1)
        .returning(|_, _| Ok(()));
    let at = place.clone();
    git.expect_remove_untracked()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let found = home.checkouts(&git, &branches).throw_away(
        &Home::repo(),
        &Home::pr(),
        "topic",
        Some(&head),
        NOW,
    );
    assert_eq!(found.unwrap(), place);
}

#[test]
fn remove_drops_only_the_prs_stashes() {
    let home = Home::new("remove");
    let clone = home.cloned();
    let place = home.worktree();
    let mut git = MockGit::new();
    let aside = |sha: &str| Aside::new(sha.parse().unwrap());
    let (s0, s1, s2, s3) = (
        aside("aaaa000"),
        aside("bbbb111"),
        aside("cccc222"),
        aside("dddd333"),
    );
    let listed = vec![
        (
            s0.clone(),
            "On main: pr-watch: orders#167 leftovers 2026".to_string(),
        ),
        (s1, "On main: mine".to_string()),
        (
            s2.clone(),
            "On main: pr-watch: orders#167 leftovers 2025".to_string(),
        ),
        (
            s3,
            "On main: pr-watch: orders#16 leftovers 2025".to_string(),
        ),
    ];
    git.expect_stashes().returning(move |_| Ok(listed.clone()));
    let mut order = Sequence::new();
    for named in [s2, s0] {
        let at = clone.clone();
        git.expect_drop_stash()
            .withf(move |dir, stash| dir == at && *stash == named)
            .times(1)
            .in_sequence(&mut order)
            .returning(|_, _| Ok(()));
    }
    git.expect_remove_worktree()
        .withf(move |dir, at| dir == clone && at == place)
        .times(1)
        .returning(|_, _| Ok(()));
    let branches = no_host();
    home.checkouts(&git, &branches)
        .remove(&Home::repo(), &Home::pr())
        .unwrap();
}

#[test]
fn the_leftovers_are_the_changed_files_off_the_head() {
    let home = Home::new("leftovers");
    let place = home.worktree();
    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("bbbb222".parse().unwrap()));
    git.expect_files()
        .withf(move |dir, which| dir == place && *which == Files::Changed)
        .returning(|_, _| Ok(vec!["b.txt".into(), "notes.txt".into()]));
    let branches = no_host();
    let checkouts = home.checkouts(&git, &branches);
    let head = "aaaa111".parse().unwrap();
    let old = "bbbb222".parse().unwrap();
    assert_eq!(
        checkouts.leftovers(&Home::pr(), Some(&head), Leftovers::OffHead),
        ["b.txt", "notes.txt"]
    );
    assert_eq!(
        checkouts.leftovers(&Home::pr(), Some(&old), Leftovers::OffHead),
        Vec::<String>::new()
    );
    assert_eq!(
        checkouts.leftovers(&Home::pr(), Some(&old), Leftovers::AnyHead),
        ["b.txt", "notes.txt"]
    );
}

#[test]
fn ensure_at_the_own_head_keeps_staged_files() {
    let home = Home::new("ensure-own-head");
    home.cloned();
    let place = home.worktree();
    let mut git = MockGit::new();
    git.expect_fetch().returning(|_, _| Ok(()));
    git.expect_has_commit().returning(|_, _| true);
    git.expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    git.expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    git.expect_files().never();
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let found = home
        .checkouts(&git, &branches)
        .ensure(&Home::repo(), &Home::pr(), "topic", Some(&head), false)
        .unwrap();
    assert_eq!(found, place);
}

fn unwatched() -> Repo {
    Repo::unwatched("github.com", "acme/money-lib".parse().unwrap())
}

fn clone_that_makes_git_folder(branches: &mut MockGitHost) {
    branches.expect_clone_repo().times(1).returning(|_, to| {
        fs::create_dir_all(format!("{to}/.git")).unwrap();
        Ok(())
    });
}

fn default_is(git: &mut MockGit, branch: &'static str) {
    git.expect_default_branch()
        .returning(move |_| branch.into());
    git.expect_resolve()
        .returning(|_, _| Some("aaaa111".parse().unwrap()));
}

#[test]
fn an_unwatched_repo_is_cloned_once_by_owner_and_read_at_its_default_branch() {
    let home = Home::new("unwatched-default");
    let (mut git, mut branches) = (MockGit::new(), MockGitHost::new());
    clone_that_makes_git_folder(&mut branches);
    git.expect_fetch().times(1).returning(|_, _| Ok(()));
    default_is(&mut git, "master");
    let checkouts = home.checkouts(&git, &branches);

    let (clone, branch) = checkouts.clone_read_default(&unwatched()).unwrap();
    assert_eq!(
        clone,
        home.state
            .checkouts()
            .join(".repos")
            .join("acme__money-lib")
    );
    assert_eq!(branch, "master");
    let again = checkouts.clone_read_default(&unwatched()).unwrap();
    assert_eq!(again, (clone, branch));
}

#[test]
fn an_unwatched_clone_is_marked_with_its_last_read() {
    let home = Home::new("unwatched-mark");
    let (mut git, mut branches) = (MockGit::new(), MockGitHost::new());
    clone_that_makes_git_folder(&mut branches);
    git.expect_fetch().returning(|_, _| Ok(()));
    default_is(&mut git, "main");
    let (clone, _) = home
        .checkouts(&git, &branches)
        .clone_read_default(&unwatched())
        .unwrap();
    assert!(clone.join(".git/prw-fetched/ondemand").exists());
    assert!(!home.clone_at().join(".git/prw-fetched/ondemand").exists());
}

#[test]
fn an_unreadable_repo_says_so_in_one_line_and_leaves_no_clone() {
    let home = Home::new("unwatched-gone");
    let git = MockGit::new();
    let mut branches = MockGitHost::new();
    branches
        .expect_clone_repo()
        .returning(|_, _| Err(Failed::Said("repository not found".into())));
    branches.expect_unreadable().returning(|_, _| {
        Some(prw_core::githost::Unread {
            why: "not found".into(),
            reach: prw_core::reach::Reach::Answered,
        })
    });
    let repo = Repo::unwatched("github.com", "acme/billing".parse().unwrap());
    let why = home
        .checkouts(&git, &branches)
        .clone_read_default(&repo)
        .unwrap_err();
    assert_eq!(
        why.to_string(),
        "acme/billing: not found, or your token cannot read it"
    );
    assert!(!home.state.checkouts().join(".repos/acme__billing").exists());
}

#[test]
fn a_clone_that_fails_for_the_net_keeps_its_own_words() {
    let home = Home::new("unwatched-net");
    let git = MockGit::new();
    let mut branches = MockGitHost::new();
    branches
        .expect_clone_repo()
        .returning(|_, _| Err(Failed::Said("could not resolve host".into())));
    branches.expect_unreadable().returning(|_, _| None);
    let why = home
        .checkouts(&git, &branches)
        .clone_read_default(&unwatched())
        .unwrap_err();
    assert_eq!(why.to_string(), "acme/money-lib: could not resolve host");
}

fn clone_with_a_file(branches: &mut MockGitHost) {
    branches.expect_clone_repo().times(1).returning(|_, to| {
        fs::create_dir_all(format!("{to}/.git")).unwrap();
        fs::write(format!("{to}/whole"), "x").unwrap();
        Ok(())
    });
}

fn nothing_half_made_beside(home: &Home) -> bool {
    fs::read_dir(home.clone_at().parent().unwrap())
        .unwrap()
        .all(|entry| {
            !entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("#new-")
        })
}

#[test]
fn a_clone_that_has_no_origin_is_cloned_again_after_a_failed_fetch() {
    let home = Home::new("broken-clone");
    let clone = home.cloned();
    let mut git = MockGit::new();
    let mut order = Sequence::new();
    git.expect_fetch()
        .times(1)
        .in_sequence(&mut order)
        .returning(|_, _| Err(Failed::Said("fatal: 'origin' does not appear".into())));
    git.expect_expanded_url().times(1).returning(|_| None);
    git.expect_fetch()
        .times(1)
        .in_sequence(&mut order)
        .returning(|_, _| Ok(()));
    let mut branches = MockGitHost::new();
    clone_with_a_file(&mut branches);
    let found = home
        .checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"])
        .unwrap();
    assert_eq!(found, clone);
    assert!(clone.join("whole").exists());
    assert!(nothing_half_made_beside(&home));
}

#[test]
fn a_clone_with_an_origin_is_not_cloned_again_when_the_fetch_fails() {
    let home = Home::new("good-clone-net-down");
    let clone = home.cloned();
    fs::write(clone.join("kept"), "x").unwrap();
    let mut git = MockGit::new();
    git.expect_fetch()
        .times(1)
        .returning(|_, _| Err(Failed::Said("could not resolve host".into())));
    git.expect_expanded_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    let branches = no_host();
    let why = home
        .checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"])
        .unwrap_err();
    assert_eq!(why.to_string(), "orders: could not resolve host");
    assert!(clone.join("kept").exists());
}

#[test]
fn a_clone_that_fails_leaves_no_git_folder_and_no_half_made_folder() {
    let home = Home::new("clone-fails");
    let git = MockGit::new();
    let mut branches = MockGitHost::new();
    branches.expect_clone_repo().times(1).returning(|_, to| {
        fs::create_dir_all(format!("{to}/.git")).unwrap();
        Err(Failed::Said("early EOF".into()))
    });
    let why = home
        .checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"])
        .unwrap_err();
    assert_eq!(why.to_string(), "orders: early EOF");
    assert!(!home.clone_at().join(".git").exists());
    assert!(nothing_half_made_beside(&home));
}

#[test]
fn a_half_made_folder_from_an_earlier_run_is_removed_at_the_next_call() {
    let home = Home::new("half-made");
    home.cloned();
    let cut = home.clone_at().with_file_name("orders#new-999");
    fs::create_dir_all(cut.join(".git")).unwrap();
    let other = home.clone_at().with_file_name("billing#new-999");
    fs::create_dir_all(&other).unwrap();
    let git = fetched();
    let branches = no_host();
    home.checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"])
        .unwrap();
    assert!(!cut.exists());
    assert!(other.exists());
}

fn adding_where_nothing_is(git: &mut MockGit) {
    git.expect_prune_worktrees().returning(|_| ());
    git.expect_add_worktree().returning(|_, at, _| {
        if at.exists() {
            Err(Failed::Said(format!(
                "fatal: '{}' already exists",
                at.display()
            )))
        } else {
            Ok(())
        }
    });
}

#[test]
fn ensure_makes_the_worktree_again_where_an_empty_folder_without_git_stands() {
    let home = Home::new("ensure-empty-place");
    home.cloned();
    let place = home.worktree_at();
    fs::create_dir_all(place.join("src/deep")).unwrap();
    let mut git = fetched();
    adding_where_nothing_is(&mut git);
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let found = home.checkouts(&git, &branches).ensure(
        &Home::repo(),
        &Home::pr(),
        "topic",
        Some(&head),
        false,
    );
    assert_eq!(found.unwrap(), place);
}

#[test]
fn ensure_names_a_folder_without_git_that_holds_a_file_and_keeps_the_file() {
    let home = Home::new("ensure-file-in-place");
    home.cloned();
    let place = home.worktree_at();
    fs::create_dir_all(place.join("src")).unwrap();
    fs::write(place.join("src/notes.txt"), "mine").unwrap();
    let mut git = fetched();
    git.expect_prune_worktrees().returning(|_| ());
    git.expect_add_worktree().never();
    let branches = no_host();
    let head = "aaaa111".parse().unwrap();
    let why = home
        .checkouts(&git, &branches)
        .ensure(&Home::repo(), &Home::pr(), "topic", Some(&head), false)
        .unwrap_err();
    assert_eq!(
        why.to_string(),
        format!(
            "{} is in the way: it holds files and no git folder",
            place.display()
        )
    );
    assert!(place.join("src/notes.txt").exists());
}

#[test]
fn for_ticket_makes_the_worktree_again_where_an_empty_folder_without_git_stands() {
    let home = Home::new("ticket-empty-place");
    home.cloned();
    let key: TicketKey = "ORD-12".parse().unwrap();
    let place = home.state.ticket_worktree(&Home::repo().name, &key);
    fs::create_dir_all(place.join("sub")).unwrap();
    let mut git = fetched();
    git.expect_default_branch().returning(|_| "main".into());
    adding_where_nothing_is(&mut git);
    let branches = no_host();
    let found = home
        .checkouts(&git, &branches)
        .turn(&Home::repo())
        .unwrap()
        .for_ticket(&key);
    assert_eq!(found.unwrap(), place);
}

#[test]
fn a_ticket_folder_without_git_goes_only_when_it_holds_no_file() {
    let home = Home::new("ticket-no-git");
    let key: TicketKey = "ORD-12".parse().unwrap();
    let place = home.state.ticket_worktree(&Home::repo().name, &key);
    fs::create_dir_all(place.join("sub")).unwrap();
    fs::write(place.join("sub/notes.txt"), "mine").unwrap();
    let (git, branches) = (fetched(), no_host());
    let ended = |goes: bool| {
        home.checkouts(&git, &branches)
            .remove_ticket(&Home::repo(), &key, || Ok::<_, CheckoutsError>(goes))
            .unwrap()
    };

    assert_eq!(ended(true), TicketCheckout::Holds(OnlyHere::Change));
    assert!(place.join("sub/notes.txt").is_file());

    fs::remove_file(place.join("sub/notes.txt")).unwrap();
    assert_eq!(ended(false), TicketCheckout::InUse);
    assert!(place.is_dir());
    assert_eq!(ended(true), TicketCheckout::Removed);
    assert!(!place.exists());
}

#[test]
fn a_ticket_checkout_git_refuses_to_remove_stays_with_its_files() {
    let home = Home::new("ticket-refused");
    let clone = home.cloned();
    let key: TicketKey = "ORD-12".parse().unwrap();
    let place = Home::git_folder(home.state.ticket_worktree(&Home::repo().name, &key));
    fs::write(place.join("notes.txt"), "mine").unwrap();
    let mut git = no_git();
    git.expect_files().returning(|_, _| Ok(Vec::new()));
    git.expect_unbranched().returning(|_| Ok(false));
    git.expect_rebase_open().returning(|_| Ok(false));
    git.expect_drop_clean_worktree()
        .times(1)
        .with(eq(clone), eq(place.clone()))
        .returning(|_, _| Err(Failed::Said("it is locked".into())));
    let branches = no_host();

    let refused = home
        .checkouts(&git, &branches)
        .remove_ticket(&Home::repo(), &key, || Ok::<_, CheckoutsError>(true));

    assert_eq!(
        refused.unwrap_err().to_string(),
        "git would not remove it (it is locked)"
    );
    assert!(place.join("notes.txt").is_file());
}
