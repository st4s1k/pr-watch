use std::fs;
use std::path::PathBuf;

use mockall::Sequence;

use crate::CheckoutsError;
use prw_core::filelock::FileLock;
use prw_core::git::{Failed, Files, MockGit};
use prw_core::githost::MockGitHost;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use super::*;

const NOW: i64 = 1_000_000;

struct Home {
    folder: PathBuf,
    state: StateDir,
}

impl Home {
    fn new(name: &str) -> Home {
        let folder =
            std::env::temp_dir().join(format!("prw-checkouts-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        Home {
            state: StateDir::new(&folder),
            folder,
        }
    }

    fn repo() -> Repo {
        Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: "me".parse().ok(),
            folder: String::new(),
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

    fn worktree_at(&self) -> PathBuf {
        self.state.pr_worktree(&Self::pr())
    }

    fn worktree(&self) -> PathBuf {
        Self::git_folder(self.worktree_at())
    }

    fn checkouts<'a>(&'a self, git: &'a MockGit, branches: &'a MockGitHost) -> Checkouts<'a> {
        Checkouts::new(&self.state, git, branches)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn fetched() -> MockGit {
    let mut git = MockGit::new();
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
    let branches = MockGitHost::new();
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
    let target = clone.to_string_lossy().into_owned();
    branches
        .expect_clone_repo()
        .withf(move |repo, to| repo.name.as_str() == "orders" && to == target)
        .times(1)
        .returning(|_, _| Ok(()));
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
        .returning(move |_, _| {
            assert!(cloning(), "a second job can clone into the same folder");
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
    let branches = MockGitHost::new();
    let why = home
        .checkouts(&git, &branches)
        .clone_fetch(&Home::repo(), &["main"])
        .unwrap_err();
    assert_eq!(why.to_string(), "orders: authentication failed");
}

#[test]
fn keep_moves_the_changes_onto_the_head_and_stages_them() {
    let home = Home::new("keep");
    home.cloned();
    let place = home.worktree();
    let mut git = held();
    let at = place.clone();
    git.expect_stash()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let at = place.clone();
    git.expect_detach()
        .withf(move |dir, target| dir == at && target == "aaaa111")
        .times(1)
        .returning(|_, _| Ok(()));
    let at = place.clone();
    git.expect_stash_pop()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let at = place.clone();
    git.expect_add_all()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let branches = MockGitHost::new();
    let head = "aaaa111".parse().unwrap();
    let found =
        home.checkouts(&git, &branches)
            .keep(&Home::repo(), &Home::pr(), "topic", Some(&head));
    assert_eq!(found.unwrap(), place);
}

#[test]
fn keep_that_clashes_puts_the_changes_back_on_the_old_head() {
    let home = Home::new("clash");
    home.cloned();
    let place = home.worktree();
    let mut git = held();
    git.expect_stash().returning(|_| Ok(()));
    git.expect_detach()
        .withf(|_, target| target == "aaaa111")
        .returning(|_, _| Ok(()));
    git.expect_stash_pop()
        .returning(|_| Err(Failed::Said("conflict".into())));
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
    git.expect_stash_pop_index()
        .withf(move |dir| dir == at)
        .times(1)
        .returning(|_| Ok(()));
    let branches = MockGitHost::new();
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
    git.expect_stash_as()
        .withf(move |dir, as_name| dir == at && as_name == name)
        .times(1)
        .returning(|_, _| Ok(()));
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
    let branches = MockGitHost::new();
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
    git.expect_stashes().returning(|_| {
        let stash = |name: &str, subject: &str| (name.to_string(), subject.to_string());
        Ok(vec![
            stash("stash@{0}", "On main: pr-watch: orders#167 leftovers 2026"),
            stash("stash@{1}", "On main: mine"),
            stash("stash@{2}", "On main: pr-watch: orders#167 leftovers 2025"),
            stash("stash@{3}", "On main: pr-watch: orders#16 leftovers 2025"),
        ])
    });
    let mut order = Sequence::new();
    for named in ["stash@{2}", "stash@{0}"] {
        let at = clone.clone();
        git.expect_drop_stash()
            .withf(move |dir, stash| dir == at && stash == named)
            .times(1)
            .in_sequence(&mut order)
            .returning(|_, _| Ok(()));
    }
    git.expect_remove_worktree()
        .withf(move |dir, at| dir == clone && at == place)
        .times(1)
        .returning(|_, _| Ok(()));
    let branches = MockGitHost::new();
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
    let branches = MockGitHost::new();
    let checkouts = home.checkouts(&git, &branches);
    let head = "aaaa111".parse().unwrap();
    let old = "bbbb222".parse().unwrap();
    assert_eq!(
        checkouts.leftovers(&Home::pr(), Some(&head)),
        ["b.txt", "notes.txt"]
    );
    assert_eq!(
        checkouts.leftovers(&Home::pr(), Some(&old)),
        Vec::<String>::new()
    );
}
