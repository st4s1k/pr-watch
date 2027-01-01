#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

use prw_adapters::gitcli::GitCli;
use prw_core::git::{Failed, Files, Git, OnlyHere, OwnWork};
use prw_types::CommitSha;
use serde_json::json;
use testkit::Sandbox;

struct Repos {
    s: Sandbox,
    git: GitCli,
    origin: PathBuf,
}

impl Repos {
    fn new() -> Repos {
        let s = testkit::Sandbox::answering(&json!([]));
        std::fs::write(
            s.home().join(".gitconfig"),
            "[user]\n\tname = me\n\temail = me@example.test\n",
        )
        .expect("a git config");
        let origin = testkit::git_remote(s.root());
        let git = GitCli::find().expect("git");
        let repos = Repos { s, git, origin };
        let work = repos.clone_to("work");
        repos.commit(&work, "a.txt", "one");
        repos.commit(&work, "b.txt", "one");
        repos.run(
            &work,
            &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
        );
        repos
    }

    fn work(&self) -> PathBuf {
        self.s.root().join("work")
    }

    fn clone_to(&self, name: &str) -> PathBuf {
        let origin = self.origin.to_str().expect("the origin's path");
        self.run(self.s.root(), &["clone", "--quiet", origin, name]);
        self.s.root().join(name)
    }

    fn run(&self, dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("HOME", self.s.home())
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .unwrap_or_else(|why| panic!("git {args:?}: {why}"));
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(&self, dir: &Path, file: &str, text: &str) -> CommitSha {
        std::fs::write(dir.join(file), text).expect("a file");
        self.run(dir, &["add", file]);
        self.run(dir, &["commit", "--quiet", "-m", text]);
        self.run(dir, &["rev-parse", "HEAD"]).parse().expect("sha")
    }
}

#[test]
fn a_leased_push_lands_on_the_head_it_read_and_is_refused_once_the_branch_moved() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let read = git.head(&work).expect("the head");
    let fixed = repos.commit(&work, "a.txt", "fixed");
    git.push_leased(&work, "main", &read)
        .expect("the push lands");
    assert_eq!(
        git.remote_head(&work, "main").expect("a read"),
        Some(fixed.clone())
    );

    let other = repos.clone_to("other");
    let moved = repos.commit(&other, "a.txt", "theirs");
    repos.run(
        &other,
        &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
    );
    repos.commit(&work, "a.txt", "again");
    assert!(git.push_leased(&work, "main", &fixed).is_err());
    assert_eq!(git.remote_head(&work, "main").expect("a read"), Some(moved));
}

#[test]
fn the_worktrees_name_the_branch_each_holds() {
    let repos = Repos::new();
    let work = repos.work();
    let side = repos.s.root().join("side");
    let loose = repos.s.root().join("loose");
    repos.run(
        &work,
        &["worktree", "add", "--quiet", "-b", "side", "../side"],
    );
    repos.run(
        &work,
        &["worktree", "add", "--quiet", "--detach", "../loose"],
    );
    let real = |place: &Path| prw_types::hostpath::HostPath::canonical(place).expect("a worktree");
    let found: Vec<(PathBuf, Option<String>)> = repos
        .git
        .worktrees(&work)
        .expect("the worktrees")
        .into_iter()
        .map(|(place, held)| (real(&place), held))
        .collect();
    assert_eq!(found.len(), 3, "{found:?}");
    for expected in [
        (real(&work), Some("refs/heads/main".to_string())),
        (real(&side), Some("refs/heads/side".to_string())),
        (real(&loose), None),
    ] {
        assert!(found.contains(&expected), "{expected:?} in {found:?}");
    }
}

#[test]
fn a_deleted_worktree_folder_is_omitted_from_worktrees() {
    let repos = Repos::new();
    let work = repos.work();
    let side = repos.s.root().join("side");
    let gone = repos.s.root().join("gone");
    repos.run(
        &work,
        &["worktree", "add", "--quiet", "-b", "side", "../side"],
    );
    repos.run(
        &work,
        &["worktree", "add", "--quiet", "-b", "gone", "../gone"],
    );
    std::fs::remove_dir_all(&gone).expect("remove gone worktree");
    let real = |place: &Path| prw_types::hostpath::HostPath::canonical(place).expect("a worktree");
    let found: Vec<(PathBuf, Option<String>)> = repos
        .git
        .worktrees(&work)
        .expect("the worktrees")
        .into_iter()
        .map(|(place, held)| (prw_types::hostpath::HostPath::canonical_or(&place), held))
        .collect();
    assert_eq!(found.len(), 2, "{found:?}");
    for expected in [
        (real(&work), Some("refs/heads/main".to_string())),
        (real(&side), Some("refs/heads/side".to_string())),
    ] {
        assert!(found.contains(&expected), "{expected:?} in {found:?}");
    }
}

#[test]
fn the_staged_and_unsaved_files_are_listed_apart() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    assert!(git.clean(&work) && !git.staged(&work).unwrap() && !git.unsaved(&work).unwrap());
    std::fs::write(work.join("a.txt"), "staged").expect("a file");
    repos.run(&work, &["add", "a.txt"]);
    std::fs::write(work.join("b.txt"), "unsaved").expect("a file");
    assert_eq!(
        git.files(&work, Files::Staged).expect("the staged"),
        ["a.txt"]
    );
    assert_eq!(
        git.files(&work, Files::Unsaved).expect("the unsaved"),
        ["b.txt"]
    );
    assert!(!git.clean(&work) && git.staged(&work).unwrap() && git.unsaved(&work).unwrap());
}

#[test]
fn a_branch_moves_only_from_the_old_head_it_names() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let old = git.head(&work).expect("the head");
    repos.run(&work, &["branch", "side"]);
    let new = repos.commit(&work, "a.txt", "two");
    assert!(!git.move_branch(&work, "side", &new, &new));
    assert_eq!(git.resolve(&work, "refs/heads/side"), Some(old.clone()));
    assert!(git.move_branch(&work, "side", &new, &old));
    assert_eq!(git.resolve(&work, "refs/heads/side"), Some(new));
}

#[test]
fn a_span_with_a_merge_commit_has_a_merge() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the head");
    repos.run(&work, &["checkout", "--quiet", "-b", "side"]);
    let side = repos.commit(&work, "a.txt", "on side");
    repos.run(&work, &["checkout", "--quiet", "main"]);
    repos.commit(&work, "b.txt", "on main");
    repos.run(&work, &["merge", "--quiet", "--no-ff", "--no-edit", "side"]);
    assert!(!git
        .has_merge(&work, base.as_str(), side.as_str())
        .expect("the side"));
    assert!(git
        .has_merge(&work, base.as_str(), "HEAD")
        .expect("the merged"));
}

#[test]
fn a_rebased_patch_pairs_with_its_old_self_in_the_range_diff() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the base");
    repos.run(&work, &["checkout", "--quiet", "-b", "topic"]);
    let old = repos.commit(&work, "c.txt", "the patch");
    repos.run(
        &work,
        &["checkout", "--quiet", "-b", "ahead", base.as_str()],
    );
    let moved = repos.commit(&work, "b.txt", "two");
    repos.run(&work, &["checkout", "--quiet", "topic"]);
    repos.run(&work, &["rebase", "--quiet", moved.as_str()]);
    let new = git.head(&work).expect("the rebased head");
    let said = git
        .range_diff(
            &work,
            base.as_str(),
            old.as_str(),
            moved.as_str(),
            new.as_str(),
        )
        .expect("a range diff");
    let pairs: Vec<&str> = said.lines().collect();
    assert_eq!(pairs.len(), 1, "{said}");
    assert!(pairs[0].contains(" = "), "{said}");
}

#[test]
fn a_stash_of_a_clean_folder_makes_no_stash() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let first = git
        .set_aside(
            &work,
            prw_core::git::SetAside::Named("pr-watch: orders#167 leftovers".into()),
        )
        .expect("a stash of nothing");
    assert_eq!(first, None);
    assert_eq!(git.stashes(&work).expect("the stashes"), []);

    std::fs::write(work.join("older.txt"), "older").expect("older");
    let older = git
        .set_aside(&work, prw_core::git::SetAside::All)
        .expect("older stash")
        .expect("an aside");
    let second = git
        .set_aside(&work, prw_core::git::SetAside::All)
        .expect("clean folder with older stash");
    assert_eq!(second, None);
    assert_eq!(git.stashes(&work).expect("still one").len(), 1);
    assert_eq!(git.stashes(&work).expect("same sha")[0].0, older);
}

#[test]
fn bring_back_takes_only_its_own_stash_even_under_a_newer_worktree_stash() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = work.parent().unwrap().join("other-wt");
    git.add_worktree(&work, &other, "HEAD").expect("worktree");

    std::fs::write(work.join("mine.txt"), "mine").expect("mine");
    let mine = git
        .set_aside(&work, prw_core::git::SetAside::All)
        .expect("mine stash")
        .expect("mine aside");

    std::fs::write(other.join("theirs.txt"), "theirs").expect("theirs");
    let theirs = git
        .set_aside(
            &other,
            prw_core::git::SetAside::Named("pr-watch: orders#10 leftovers".into()),
        )
        .expect("theirs stash")
        .expect("theirs aside");

    git.bring_back(&work, &mine, false).expect("bring back");
    assert_eq!(
        std::fs::read_to_string(work.join("mine.txt")).expect("mine back"),
        "mine"
    );
    assert!(!work.join("theirs.txt").exists());
    let left = git.stashes(&work).expect("remaining");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, theirs);
}

#[test]
fn bring_back_that_clashes_leaves_the_stash_entry_in_place() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::write(work.join("a.txt"), "from stash\n").expect("edit");
    let aside = git
        .set_aside(&work, prw_core::git::SetAside::All)
        .expect("stash")
        .expect("aside");
    repos.commit(&work, "a.txt", "from head\n");

    let clash = git.bring_back(&work, &aside, false);
    assert!(clash.is_err());
    let left = git.stashes(&work).expect("still there");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, aside);
}

#[test]
fn listing_the_changed_files_leaves_the_index_as_it_is() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::write(work.join("b.txt"), "changed").expect("a file");
    std::fs::write(work.join("notes.txt"), "new").expect("a file");
    let tracked = std::fs::File::options()
        .write(true)
        .open(work.join("a.txt"))
        .expect("the file");
    let written = tracked
        .metadata()
        .and_then(|data| data.modified())
        .expect("its time");
    tracked
        .set_modified(written + std::time::Duration::from_secs(10))
        .expect("a later time");
    let index = repos.run(
        &work,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    );
    let before = std::fs::read(&index).expect("the index");
    assert_eq!(
        git.files(&work, Files::Changed).expect("the changed"),
        ["b.txt", "notes.txt"]
    );
    assert_eq!(
        git.files(&work, Files::Tracked).expect("the tracked"),
        ["b.txt"]
    );
    assert!(!git.clean(&work));
    assert!(
        std::fs::read(&index).expect("the index") == before,
        "the index changed"
    );
}

#[test]
fn only_a_file_in_the_index_is_tracked_and_its_name_is_not_a_pattern() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::write(work.join("notes.txt"), "new").expect("a file");
    assert!(git.tracks(&work, "a.txt"));
    assert!(!git.tracks(&work, "notes.txt"));
    assert!(!git.tracks(&work, "*.txt"));
}

#[test]
fn the_commits_between_two_heads_are_counted() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the head");
    repos.commit(&work, "a.txt", "two");
    let head = repos.commit(&work, "a.txt", "three");
    assert_eq!(
        git.count(&work, base.as_str(), head.as_str())
            .expect("a count"),
        2
    );
    assert_eq!(
        git.count(&work, head.as_str(), base.as_str())
            .expect("a count"),
        0
    );
}

#[test]
fn the_missing_commits_are_named_in_one_call_however_many_are_asked() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let held = git.head(&work).expect("the head");
    let tree: CommitSha = repos
        .run(&work, &["rev-parse", "HEAD^{tree}"])
        .parse()
        .expect("a tree sha");
    let gone: Vec<CommitSha> = (0..3000)
        .map(|n| format!("{n:040x}").parse().expect("a sha"))
        .collect();
    let mut asked = vec![held.clone(), tree.clone()];
    asked.extend(gone.iter().cloned());
    asked.push(held);
    let mut expected = vec![tree];
    expected.extend(gone);
    assert_eq!(git.missing(&work, &asked).expect("an answer"), expected);
    assert_eq!(git.missing(&work, &[]).expect("an answer"), []);
}

#[test]
fn the_diff_between_two_heads_holds_only_the_new_commit() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let old = git.head(&work).expect("the head");
    let new = repos.commit(&work, "a.txt", "later");
    let diff = git
        .diff_range(&work, old.as_str(), new.as_str())
        .expect("a diff");
    assert!(diff.contains("+later"), "{diff}");
    assert!(!diff.contains("b.txt"), "{diff}");
}

#[test]
fn diff_working_shows_unstaged_and_staged_changes_against_a_commit() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the head");
    repos.commit(&work, "a.txt", "committed");
    std::fs::write(work.join("a.txt"), "unstaged").expect("a file");
    std::fs::write(work.join("b.txt"), "staged").expect("a file");
    repos.run(&work, &["add", "b.txt"]);
    let diff = git.diff_working(&work, base.as_str()).expect("a diff");
    assert!(diff.contains("+unstaged"), "{diff}");
    assert!(diff.contains("+staged"), "{diff}");
    assert!(!diff.contains("+committed"), "{diff}");
}

#[test]
fn a_file_is_shown_at_a_commit_and_a_missing_one_is_an_error() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let old = git.head(&work).expect("the head");
    repos.commit(&work, "a.txt", "one\nmore\n");
    assert_eq!(
        git.show(&work, old.as_str(), "a.txt").expect("the file"),
        "one"
    );
    assert_eq!(
        git.show(&work, "HEAD", "a.txt").expect("the file"),
        "one\nmore\n"
    );
    assert!(git.show(&work, old.as_str(), "nothing.txt").is_err());
}

#[test]
fn a_grep_with_a_bar_finds_either_word_and_no_match_is_empty() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let found = git
        .grep(&work, "HEAD", "no-such-text|one", None)
        .expect("a grep");
    assert_eq!(found, "HEAD:a.txt:1:one\nHEAD:b.txt:1:one\n");
    assert_eq!(
        git.grep(&work, "HEAD", "no-such-text", None)
            .expect("a grep"),
        ""
    );
}

#[test]
fn a_grep_under_a_path_finds_only_that_path() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let found = git
        .grep(&work, "HEAD", "one", Some("a.txt".into()))
        .expect("a grep");
    assert_eq!(found, "HEAD:a.txt:1:one\n");
}

#[test]
fn the_log_of_a_path_names_only_its_commits() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    repos.commit(&work, "a.txt", "touched");
    let whole = git.log(&work, "HEAD", 30, None).expect("a log");
    assert_eq!(whole.lines().count(), 3, "{whole}");
    let of_b = git
        .log(&work, "HEAD", 30, Some("b.txt".into()))
        .expect("a log");
    assert_eq!(of_b.lines().count(), 1, "{of_b}");
    assert!(of_b.ends_with(" me one"), "{of_b}");
    let newest = git.log(&work, "HEAD", 1, None).expect("a log");
    assert!(newest.ends_with(" me touched"), "{newest}");
}

#[test]
fn the_commits_of_a_branch_that_main_does_not_hold_are_listed_newest_first() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let between = |from: &str, to: &str| git.commits_between(&work, from, to);
    assert_eq!(between("origin/main", "HEAD").expect("the commits"), []);
    let older = repos.commit(&work, "a.txt", "two");
    let newer = repos.commit(&work, "a.txt", "three");
    assert_eq!(
        between("origin/main", "HEAD").expect("the commits"),
        [newer, older]
    );
    assert!(between("origin/gone", "HEAD").is_err());
}

#[test]
fn the_newest_version_tag_behind_the_head_is_named_and_no_other() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    assert_eq!(git.newest_tag(&work), None);
    repos.run(&work, &["tag", "v1.0.0"]);
    repos.commit(&work, "a.txt", "two");
    repos.run(&work, &["tag", "nightly"]);
    assert_eq!(git.newest_tag(&work), Some("v1.0.0".into()));
}

#[test]
fn only_the_version_tags_merged_into_a_branch_are_listed() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    repos.run(&work, &["tag", "v1.0.0"]);
    repos.run(&work, &["checkout", "--quiet", "-b", "side"]);
    repos.commit(&work, "a.txt", "two");
    repos.run(&work, &["tag", "v2.0.0"]);
    assert_eq!(
        git.tags_merged(&work, "main").expect("the tags"),
        ["v1.0.0"]
    );
}

#[test]
fn the_remotes_the_upstream_and_the_remote_of_the_head_are_named() {
    let repos = Repos::new();
    let git = &repos.git;
    let other = repos.clone_to("other");
    assert_eq!(git.remotes(&other).expect("the remotes"), ["origin"]);
    assert_eq!(
        git.upstream_branch(&other).expect("the upstream"),
        "origin/main"
    );
    assert_eq!(git.head_remote(&other), Some("origin".into()));
    repos.run(&other, &["checkout", "--quiet", "-b", "loose"]);
    assert!(git.upstream_branch(&other).is_err());
    assert_eq!(git.head_remote(&other), None);
}

#[test]
fn a_fetch_from_a_remote_brings_the_branch_and_the_tags_it_names() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = repos.clone_to("other");
    let theirs = repos.commit(&other, "a.txt", "theirs");
    repos.run(&other, &["tag", "v1.1.0"]);
    repos.run(
        &other,
        &[
            "push",
            "--quiet",
            "origin",
            "HEAD:refs/heads/main",
            "v1.1.0",
        ],
    );
    let refs = [
        "+refs/heads/main:refs/remotes/origin/main".to_string(),
        "+refs/tags/v*:refs/tags/v*".to_string(),
    ];
    git.fetch_from(&work, "origin", &refs).expect("the fetch");
    assert_eq!(git.resolve(&work, "origin/main"), Some(theirs.clone()));
    assert_eq!(git.resolve(&work, "v1.1.0^{commit}"), Some(theirs));
}

#[test]
fn the_titles_of_a_range_are_listed_newest_first_up_to_the_most() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the base");
    repos.commit(&work, "a.txt", "two");
    let head = repos.commit(&work, "a.txt", "three");
    let listed = git
        .titles(&work, base.as_str(), head.as_str(), 1)
        .expect("the titles");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].1, "three");
    assert!(head.as_str().starts_with(&listed[0].0), "{listed:?}");
}

#[test]
fn a_fast_forward_moves_the_head_and_a_diverged_one_is_refused() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the base");
    repos.run(&work, &["checkout", "--quiet", "-b", "ahead"]);
    let ahead = repos.commit(&work, "a.txt", "two");
    repos.run(&work, &["checkout", "--quiet", "main"]);
    git.merge_ff(&work, ahead.as_str()).expect("a fast-forward");
    assert_eq!(git.head(&work).expect("the head"), ahead);
    repos.run(&work, &["reset", "--quiet", "--hard", base.as_str()]);
    repos.commit(&work, "b.txt", "mine");
    assert!(git.merge_ff(&work, ahead.as_str()).is_err());
}

#[test]
fn a_restore_puts_the_named_files_back_as_the_head_has_them() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::write(work.join("a.txt"), "mine").expect("a file");
    std::fs::write(work.join("b.txt"), "mine too").expect("a file");
    repos.run(&work, &["add", "a.txt"]);
    git.restore(&work, &["a.txt".into()]).expect("restored");
    let read = |name: &str| std::fs::read_to_string(work.join(name)).expect("read");
    assert_eq!(
        (read("a.txt").as_str(), read("b.txt").as_str()),
        ("one", "mine too")
    );
    assert!(!git.staged(&work).unwrap());
}

#[test]
fn the_tracked_changes_name_both_sides_of_a_rename_and_no_untracked_file() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::write(work.join("a.txt"), "changed").expect("a file");
    repos.run(&work, &["mv", "b.txt", "d.txt"]);
    std::fs::write(work.join("new.txt"), "untracked").expect("a file");
    let mut changed = git.files(&work, Files::Tracked).expect("the changes");
    changed.sort();
    assert_eq!(changed, ["a.txt", "b.txt", "d.txt"]);
}

#[test]
fn the_expanded_url_of_origin_follows_an_instead_of_rule() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    repos.run(&work, &["remote", "set-url", "origin", "hub:acme/pr-watch"]);
    repos.run(
        &work,
        &["config", "url.https://github.com/.insteadOf", "hub:"],
    );
    assert_eq!(
        git.expanded_url(&work),
        Some("https://github.com/acme/pr-watch".into())
    );
    assert_eq!(git.remote_url(&work), Some("hub:acme/pr-watch".into()));
}

#[test]
fn a_commit_is_unpushed_until_a_remote_branch_holds_it() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    git.fetch(&work, &[]).expect("a fetch");
    assert!(!git.unpushed(&work).expect("a read"));

    repos.commit(&work, "a.txt", "local only");

    assert!(git.unpushed(&work).expect("a read"));
}

#[test]
fn a_folder_holds_work_of_its_own_with_a_change_or_a_commit_no_remote_has() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    git.fetch(&work, &[]).expect("a fetch");
    assert_eq!(OwnWork::of(git, &work).expect("a read"), None);

    std::fs::write(work.join("new.txt"), "untracked").expect("a file");
    assert_eq!(
        OwnWork::of(git, &work).expect("a read"),
        Some(OwnWork::Change)
    );

    repos.commit(&work, "new.txt", "local only");
    assert_eq!(
        OwnWork::of(git, &work).expect("a read"),
        Some(OwnWork::Commit)
    );
    assert!(OwnWork::of(git, &repos.s.root().join("gone")).is_err());
}

#[test]
fn a_clean_worktree_is_dropped_and_one_with_a_change_is_not() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let at = repos.s.root().join("worktree");
    git.add_worktree(&work, &at, "HEAD").expect("a worktree");
    std::fs::write(at.join("a.txt"), "changed").expect("a change");

    assert!(git.drop_clean_worktree(&work, &at).is_err());
    assert!(at.is_dir());

    repos.run(&at, &["checkout", "--quiet", "a.txt"]);
    git.drop_clean_worktree(&work, &at).expect("dropped");
    assert!(!at.exists());
}

#[test]
fn a_worktree_the_user_locked_is_not_dropped() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let at = repos.s.root().join("worktree");
    git.add_worktree(&work, &at, "HEAD").expect("a worktree");
    repos.run(&work, &["worktree", "lock", "../worktree"]);

    assert!(git.drop_clean_worktree(&work, &at).is_err());
    assert!(at.join("a.txt").is_file());
}

#[test]
fn a_commit_no_branch_holds_and_an_open_rebase_are_only_in_their_worktree() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    git.fetch(&work, &[]).expect("a fetch");
    let at = repos.s.root().join("worktree");
    git.add_worktree(&work, &at, "HEAD").expect("a worktree");
    let only = || OnlyHere::of(git, &at).expect("a read");
    assert_eq!(only(), None);

    repos.commit(&at, "a.txt", "on no branch");
    assert_eq!(only(), Some(OnlyHere::Commit));

    repos.run(&at, &["branch", "mine"]);
    assert_eq!(only(), None);
    assert!(git.unpushed(&at).expect("a read"));

    repos.run(
        &at,
        &[
            "-c",
            "sequence.editor=echo break >>",
            "rebase",
            "--quiet",
            "-i",
            "HEAD~1",
        ],
    );
    assert_eq!(only(), Some(OnlyHere::Rebase));

    std::fs::write(at.join("new.txt"), "untracked").expect("a file");
    assert_eq!(only(), Some(OnlyHere::Change));
    assert!(OnlyHere::of(git, &repos.s.root().join("gone")).is_err());
}

#[test]
fn files_git_deleted_are_told_from_a_change_of_a_person_also_after_the_git_file_went() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    git.fetch(&work, &[]).expect("a fetch");
    let at = repos.s.root().join("worktree");
    git.add_worktree(&work, &at, "HEAD").expect("a worktree");
    std::fs::remove_file(at.join("a.txt")).expect("a delete");
    std::fs::remove_file(at.join(".git")).expect("a delete");
    let listed = || git.worktrees(&work).expect("the worktrees").len();
    assert_eq!(listed(), 1);

    git.repair_worktrees(&work).expect("a repair");

    assert_eq!(listed(), 2);
    assert_eq!(git.files(&at, Files::Deleted).expect("a read"), ["a.txt"]);
    let own = || OwnWork::beside_deleted(git, &at).expect("a read");
    assert_eq!(own(), None);
    std::fs::write(at.join("new.txt"), "untracked").expect("a file");
    assert_eq!(own(), Some(OwnWork::Change));
    repos.commit(&at, "new.txt", "local only");
    assert_eq!(own(), Some(OwnWork::Commit));
}

#[test]
fn ignored_files_are_no_change_of_a_person_when_git_deleted_the_ignore_file_too() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let folder = "caf\u{e9}";
    std::fs::create_dir(work.join(folder)).expect("a folder");
    repos.commit(&work, &format!("{folder}/.gitignore"), "build\n");
    repos.run(&work, &["push", "--quiet", "origin", "HEAD"]);
    let at = repos.s.root().join("worktree");
    git.add_worktree(&work, &at, "HEAD").expect("a worktree");
    std::fs::create_dir(at.join(folder).join("build")).expect("a folder");
    std::fs::write(at.join(folder).join("build/out.bin"), "built").expect("a file");
    std::fs::remove_file(at.join(folder).join(".gitignore")).expect("a delete");
    std::fs::remove_file(at.join("a.txt")).expect("a delete");
    let own = || OwnWork::beside_deleted(git, &at).expect("a read");

    assert_eq!(own(), None);

    std::fs::write(at.join("new.txt"), "untracked").expect("a file");
    assert_eq!(own(), Some(OwnWork::Change));
}

#[test]
fn a_staged_file_deleted_from_the_worktree_is_still_a_change_of_a_person() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    repos.commit(&work, ".gitignore", "build\n");
    repos.run(&work, &["push", "--quiet", "origin", "HEAD"]);
    let at = repos.s.root().join("worktree");
    git.add_worktree(&work, &at, "HEAD").expect("a worktree");

    std::fs::write(at.join("a.txt"), "staged").expect("a change");
    repos.run(&at, &["add", "a.txt"]);
    std::fs::remove_file(at.join("a.txt")).expect("a delete");
    assert_eq!(
        OwnWork::beside_deleted(git, &at).expect("a read"),
        Some(OwnWork::Change)
    );

    repos.run(&at, &["reset", "--hard", "--quiet", "HEAD"]);
    std::fs::write(at.join(".gitignore"), "build\ndist\n").expect("a change");
    repos.run(&at, &["add", ".gitignore"]);
    std::fs::remove_file(at.join(".gitignore")).expect("a delete");
    assert_eq!(
        OwnWork::beside_deleted(git, &at).expect("a read"),
        Some(OwnWork::Change)
    );
    assert_eq!(
        git.files(&at, Files::Staged).expect("staged"),
        [".gitignore"]
    );
}

#[test]
fn a_merge_of_three_files_gives_both_changes_and_a_clash_is_an_error() {
    let repos = Repos::new();
    let git = &repos.git;
    let file = |name: &str, text: &str| {
        let path = repos.s.root().join(name);
        std::fs::write(&path, text).expect("a file");
        path
    };
    let base = file("base", "one\ntwo\nthree\nfour\nfive\n");
    let mine = file("mine", "one\ntwo\nthree\nfour\nfive of mine\n");
    let new = file("new", "one of theirs\ntwo\nthree\nfour\nfive\n");
    assert_eq!(
        git.merge_file(&mine, &base, &new).expect("merged"),
        "one of theirs\ntwo\nthree\nfour\nfive of mine\n"
    );

    let clashing = file("clashing", "one\ntwo\nthree\nfour\nfive of theirs\n");
    assert!(git.merge_file(&mine, &base, &clashing).is_err());
}

#[test]
fn the_top_of_a_checkout_is_named_from_a_folder_inside_it_and_none_outside() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let inside = work.join("src/deep");
    std::fs::create_dir_all(&inside).expect("a folder");
    let top = git.top_level(&inside).expect("the top");
    assert_eq!(top.file_name(), work.file_name());
    assert_eq!(git.top_level(repos.s.root()), None);
}

#[test]
fn the_current_branch_is_named_and_a_detached_head_has_none() {
    let repos = Repos::new();
    let work = repos.work();
    repos.run(&work, &["checkout", "--quiet", "-b", "fix-total"]);
    assert_eq!(
        repos.git.current_branch(&work).as_deref(),
        Some("fix-total")
    );

    repos.run(&work, &["checkout", "--quiet", "--detach"]);
    assert_eq!(repos.git.current_branch(&work), None);
}

#[test]
fn a_trial_merge_names_its_tree_and_only_the_files_in_conflict() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the head");
    let main = repos.commit(&work, "a.txt", "main's line\n");
    repos.run(&work, &["checkout", "--quiet", "-b", "pr", base.as_str()]);
    repos.commit(&work, "b.txt", "two\n");
    let head = repos.commit(&work, "a.txt", "the PR's line\n");
    let (tree, files) = git
        .merge_tree(&work, main.as_str(), head.as_str())
        .expect("a merge");
    assert_eq!(files, vec!["a.txt".to_string()]);
    let merged = git.show(&work, &tree, "a.txt").expect("the merged file");
    assert!(
        merged.contains("<<<<<<<") && merged.contains(">>>>>>>"),
        "{merged}"
    );
    assert!(!git
        .merges(&work, main.as_str(), head.as_str())
        .expect("conflict check"));
    let (_, none) = git
        .merge_tree(&work, base.as_str(), main.as_str())
        .expect("a clean merge");
    assert!(none.is_empty(), "{none:?}");
    assert!(git
        .merges(&work, base.as_str(), main.as_str())
        .expect("clean check"));
}

#[test]
fn a_trial_merge_sees_a_conflict_beside_a_folder_both_sides_changed() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::create_dir_all(work.join("o")).expect("a folder");
    repos.commit(&work, "o/one.txt", "one\n");
    let base = repos.commit(&work, "o/two.txt", "one\n");
    repos.commit(&work, "a.txt", "main's line\n");
    let main = repos.commit(&work, "o/one.txt", "two\n");
    repos.run(&work, &["checkout", "--quiet", "-b", "pr", base.as_str()]);
    repos.commit(&work, "a.txt", "the PR's line\n");
    let head = repos.commit(&work, "o/two.txt", "two\n");
    assert!(matches!(
        git.merges(&work, main.as_str(), head.as_str()),
        Ok(false)
    ));
    assert!(matches!(
        git.merges(&work, base.as_str(), main.as_str()),
        Ok(true)
    ));
}

#[test]
fn a_trial_merge_check_reports_clean_and_conflicting_branches() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the head");
    let main = repos.commit(&work, "a.txt", "main's line\n");
    repos.run(&work, &["checkout", "--quiet", "-b", "pr", base.as_str()]);
    let head = repos.commit(&work, "a.txt", "the PR's line\n");
    assert!(!git.merges(&work, main.as_str(), head.as_str()).unwrap());
    assert!(git.merges(&work, base.as_str(), main.as_str()).unwrap());
}

#[test]
fn the_diff_of_one_path_between_two_commits_holds_only_that_path() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let old = git.head(&work).expect("the head");
    repos.commit(&work, "a.txt", "two\n");
    let new = repos.commit(&work, "b.txt", "two\n");
    let diff = git
        .path_diff(&work, old.as_str(), new.as_str(), "a.txt")
        .expect("a diff");
    assert!(diff.contains("+two") && diff.contains("a.txt"), "{diff}");
    assert!(!diff.contains("b.txt"), "{diff}");
    assert!(diff.ends_with('\n'), "{diff:?}");
    assert!(git
        .path_diff(&work, old.as_str(), "nothing", "a.txt")
        .is_err());
}

#[test]
fn a_solved_rebase_continues_whatever_editor_the_shell_names() {
    let repos = Repos::new();
    std::env::set_var("GIT_EDITOR", "false");
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("the head");
    let main = repos.commit(&work, "a.txt", "main's line\n");
    repos.run(&work, &["checkout", "--quiet", "-b", "pr", base.as_str()]);
    repos.commit(&work, "a.txt", "the PR's line\n");
    assert!(git.rebase_onto(&work, main.as_str(), None).is_err());
    std::fs::write(work.join("a.txt"), "both\n").expect("the solved file");
    repos.run(&work, &["add", "a.txt"]);
    git.rebase_continue(&work).expect("the rebase goes on");
    assert_eq!(repos.run(&work, &["show", "HEAD:a.txt"]), "both");
    assert_eq!(repos.run(&work, &["rev-parse", "HEAD~1"]), main.as_str());
}

#[test]
fn changed_files_with_letters_outside_ascii_keep_their_names() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let old = git.head(&work).expect("the head");
    let new = repos.commit(&work, "caf\u{e9}.txt", "coffee\n");
    assert_eq!(
        git.changed(&work, old.as_str(), new.as_str())
            .expect("changed"),
        vec!["caf\u{e9}.txt".to_string()]
    );
}

#[test]
fn the_prefix_is_empty_at_the_top_and_names_the_folder_below_it() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let inside = work.join("guides/deep");
    std::fs::create_dir_all(&inside).expect("a folder");
    assert_eq!(git.prefix(&work).expect("top"), "");
    assert_eq!(git.prefix(&inside).expect("inside"), "guides/deep/");
    assert!(git.prefix(repos.s.root()).is_err());
}

#[test]
fn origins_symrefs_list_its_head_and_main() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let listed = git.origin_symrefs(&work).expect("symrefs");
    assert!(listed.contains("ref: refs/heads/main\tHEAD"), "{listed}");
    assert!(listed.contains("\trefs/heads/main"), "{listed}");
}

#[test]
fn a_fetch_of_one_branch_moves_its_remote_ref_and_writes_no_fetch_head() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = repos.clone_to("other");
    let moved = repos.commit(&other, "a.txt", "next");
    repos.run(
        &other,
        &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
    );
    let _ = std::fs::remove_file(work.join(".git/FETCH_HEAD"));
    git.fetch_ref(&work, "main").expect("fetched");
    assert_eq!(
        git.resolve(&work, "refs/remotes/origin/main").as_ref(),
        Some(&moved)
    );
    assert!(!work.join(".git/FETCH_HEAD").exists());
}

#[test]
fn a_tree_is_listed_with_its_folders_marked() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::create_dir_all(work.join("guides")).expect("guides");
    let head = repos.commit(&work, "guides/onboarding.md", "hi\n");
    let top = git.ls_tree(&work, head.as_str()).expect("top");
    assert_eq!(
        top,
        vec![
            ("a.txt".into(), false),
            ("b.txt".into(), false),
            ("guides".into(), true),
        ]
    );
    let sub = git.ls_tree(&work, &format!("{head}:guides")).expect("sub");
    assert_eq!(sub, vec![("onboarding.md".into(), false)]);
}

#[test]
fn a_diff_of_paths_holds_only_those_paths() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let old = git.head(&work).expect("head");
    repos.commit(&work, "a.txt", "changed a\n");
    let new = repos.commit(&work, "b.txt", "changed b\n");
    let diff = git
        .diff_paths(&work, old.as_str(), new.as_str(), &["a.txt".into()])
        .expect("diff");
    assert!(
        diff.contains("a.txt") && diff.contains("+changed a"),
        "{diff}"
    );
    assert!(!diff.contains("b.txt"), "{diff}");
}

#[test]
fn a_grep_at_a_commit_says_matched_and_no_match_says_not() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let head = repos.commit(&work, "a.txt", "needle here\n");
    let (hit, out) = git
        .grep_at(&work, &["needle".into()], Some(head.to_string()), &[])
        .expect("grep");
    assert!(hit);
    assert!(
        out.contains(&format!("{head}:a.txt:1:needle here")),
        "{out}"
    );

    let (miss, empty) = git
        .grep_at(&work, &["absent".into()], Some(head.to_string()), &[])
        .expect("no match");
    assert!(!miss);
    assert!(empty.is_empty(), "{empty}");
}

#[test]
fn grep_and_grep_at_search_leading_dash_patterns_and_reject_flag_revs() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let head = repos.commit(&work, "a.txt", "-needle here\n");
    let found = git
        .grep(&work, head.as_str(), "-needle", None)
        .expect("grep");
    assert_eq!(found, format!("{head}:a.txt:1:-needle here\n"));

    let (hit, out) = git
        .grep_at(
            &work,
            &["--".into(), "-needle".into()],
            Some(head.to_string()),
            &[],
        )
        .expect("grep_at");
    assert!(hit);
    assert_eq!(out, format!("{head}:a.txt:1:-needle here\n"));

    assert!(git.grep(&work, "--no-index", "needle", None).is_err());
    assert!(git
        .grep_at(&work, &["needle".into()], Some("--all".into()), &[])
        .is_err());
    assert!(git.detach(&work, "--force").is_err());
    assert!(git.force_detach(&work, "--force").is_err());
    assert!(git.checkout_branch(&work, "-b", "origin/main").is_err());
    assert!(git.checkout_branch(&work, "feat", "--track").is_err());
    assert!(git.reset_hard_to(&work, "--merge").is_err());
}

#[test]
fn a_grep_with_no_index_reads_a_plain_folder_and_skips_the_excluded_paths() {
    let repos = Repos::new();
    let git = &repos.git;
    let notes = repos.s.root().join("notes");
    std::fs::create_dir_all(notes.join("guides")).expect("guides");
    std::fs::write(notes.join("guides/onboarding.md"), "start with the queue\n").expect("doc");
    std::fs::write(notes.join(".secret.md"), "queue hidden\n").expect("secret");
    let paths = [
        ".".into(),
        ":(exclude,glob)**/.*".into(),
        ":(exclude,glob)**/.*/**".into(),
    ];
    let (hit, out) = git
        .grep_at(&notes, &["queue".into()], None, &paths)
        .expect("grep");
    assert!(hit);
    assert!(out.contains("guides/onboarding.md:1:"), "{out}");
    assert!(!out.contains(".secret.md"), "{out}");
}

#[test]
fn the_kind_of_an_object_is_tree_or_blob_and_a_missing_path_is_an_error() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::create_dir_all(work.join("guides")).expect("guides");
    let head = repos.commit(&work, "guides/onboarding.md", "hi\n");
    assert_eq!(
        git.object_kind(&work, &format!("{head}:guides"))
            .expect("tree"),
        "tree"
    );
    assert_eq!(
        git.object_kind(&work, &format!("{head}:guides/onboarding.md"))
            .expect("blob"),
        "blob"
    );
    assert!(git
        .object_kind(&work, &format!("{head}:missing.md"))
        .is_err());
}

#[test]
fn fetch_prune_drops_a_deleted_remote_branch() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = repos.clone_to("other");
    repos.run(&other, &["checkout", "--quiet", "-b", "gone"]);
    repos.commit(&other, "a.txt", "gone");
    repos.run(&other, &["push", "--quiet", "origin", "gone:gone"]);
    git.fetch_prune(&work).expect("fetch");
    assert!(git.resolve(&work, "origin/gone").is_some());

    repos.run(&other, &["push", "--quiet", "origin", "--delete", "gone"]);
    git.fetch_prune(&work).expect("prune");
    assert_eq!(git.resolve(&work, "origin/gone"), None);
}

#[test]
fn the_fork_point_is_the_base_tip_a_worktree_holds_however_often_the_base_was_amended() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = repos.clone_to("other");
    repos.run(&other, &["checkout", "--quiet", "-b", "base"]);
    repos.commit(&other, "a.txt", "first");
    repos.run(&other, &["push", "--quiet", "origin", "base"]);
    git.fetch_prune(&work).expect("fetch");
    git.detach(&work, "origin/base").expect("detach");
    let held = git.head(&work).expect("head");

    for round in ["once", "twice", "three times"] {
        std::fs::write(other.join("a.txt"), round).expect("a review fix");
        repos.run(
            &other,
            &["commit", "--quiet", "--all", "--amend", "-m", round],
        );
        repos.run(&other, &["push", "--quiet", "--force", "origin", "base"]);
        git.fetch_prune(&work).expect("fetch");
        assert_eq!(
            git.fork_point(&work, "origin/base").expect("a fork point"),
            Some(held.clone()),
            "amended {round}"
        );
    }

    let own = repos.commit(&work, "b.txt", "own");
    let fork = git.fork_point(&work, "origin/base").expect("a fork point");
    assert_eq!(fork, Some(held));
    assert_ne!(fork, Some(own));
}

#[test]
fn a_branch_whose_tips_the_head_never_held_has_no_fork_point_and_an_unknown_one_is_an_error() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = repos.clone_to("other");
    repos.run(&other, &["checkout", "--quiet", "-b", "aside"]);
    repos.commit(&other, "a.txt", "aside");
    repos.run(&other, &["push", "--quiet", "origin", "aside"]);
    git.fetch_prune(&work).expect("fetch");
    assert_eq!(git.fork_point(&work, "origin/aside").expect("a read"), None);
    assert!(git.fork_point(&work, "origin/unknown").is_err());
}

#[test]
fn stash_tracked_leaves_untracked_files_in_place() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::write(work.join("a.txt"), "edited").expect("tracked");
    std::fs::write(work.join("extra.txt"), "kept").expect("untracked");
    let aside = git
        .set_aside(&work, prw_core::git::SetAside::Tracked)
        .expect("stash")
        .expect("aside");
    assert_eq!(
        std::fs::read_to_string(work.join("a.txt")).expect("read a"),
        "one"
    );
    assert_eq!(
        std::fs::read_to_string(work.join("extra.txt")).expect("read extra"),
        "kept"
    );
    git.bring_back(&work, &aside, true).expect("pop");
    assert_eq!(
        std::fs::read_to_string(work.join("a.txt")).expect("read a back"),
        "edited"
    );
}

#[test]
fn checkout_branch_commit_file_and_push_branch_publish_a_new_branch() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    git.checkout_branch(&work, "feat/part27", "origin/main")
        .expect("checkout");
    assert_eq!(git.current_branch(&work).as_deref(), Some("feat/part27"));
    assert_eq!(git.head_remote(&work), None);

    std::fs::write(work.join("a.txt"), "from file").expect("edit");
    repos.run(&work, &["add", "a.txt"]);
    let msg = repos.s.root().join("msg.txt");
    std::fs::write(&msg, "subject line\n\nbody text\n").expect("message");
    git.commit_file(&work, &msg).expect("commit");
    assert_eq!(
        git.message(&work, "HEAD").expect("message"),
        "subject line\n\nbody text"
    );

    git.push_branch(&work, "feat/part27").expect("push");
    let head = git.head(&work).expect("head");
    assert_eq!(
        git.remote_head(&work, "feat/part27").expect("remote"),
        Some(head)
    );
}

#[test]
fn intent_to_add_unstage_paths_and_add_intent_round_trip() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    std::fs::write(work.join("new.txt"), "fresh").expect("new file");
    git.add_intent(&work, &["new.txt".into()]).expect("add -N");
    assert_eq!(git.intent_to_add(&work).expect("list"), vec!["new.txt"]);

    git.unstage_paths(&work, &["new.txt".into()])
        .expect("rm --cached");
    assert_eq!(
        git.intent_to_add(&work).expect("empty"),
        Vec::<String>::new()
    );
    assert!(work.join("new.txt").is_file());
}

#[test]
fn short_sha_reset_hard_to_and_cherry_ahead_report_and_rewind() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let base = git.head(&work).expect("base");
    let short = git.short_sha(&work, base.as_str()).expect("short");
    assert!(
        base.as_str().starts_with(short.as_str()) && short.as_str().len() < base.as_str().len()
    );
    assert!(!git.cherry_ahead(&work, "origin/main").expect("same"));

    repos.commit(&work, "a.txt", "ahead");
    assert!(git.cherry_ahead(&work, "origin/main").expect("ahead"));

    git.reset_hard_to(&work, base.as_str()).expect("reset");
    assert_eq!(git.head(&work).expect("rewound"), base);
    assert!(!git.cherry_ahead(&work, "origin/main").expect("clean"));
}

#[test]
fn tree_of_returns_only_the_tree_sha_and_rejects_flag_names() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let head = git.head(&work).expect("head");
    let expected = git.write_tree(&work).expect("write-tree");
    assert_eq!(git.tree_of(&work, head.as_str()).expect("tree"), expected);
    assert!(git.tree_of(&work, "--all").is_err());
    assert!(git.tree_of(&work, "--git-dir").is_err());
}

#[cfg(unix)]
#[test]
fn a_push_and_a_fetch_are_signed() {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;

    let real_git = which::which("git").expect("real git");
    let s = testkit::Sandbox::answering(&json!([]));
    s.github_token("ghe.example.test", Some("signed-secret-token"));
    let work = s.root().join("signed-work");
    std::fs::create_dir_all(&work).expect("work dir");
    let log = s.root().join("git-args.log");
    let fake_git = s.bin().join("git");
    let script = format!(
        "#!/bin/sh\nif [ \"$PWD\" = \"{work}\" ] || [ \"$PWD\" = \"{canon}\" ]; then\n  case \" $* \" in\n    *\" remote get-url \"*)\n      echo 'https://ghe.example.test/acme/orders.git'\n      exit 0\n      ;;\n  esac\n  printf 'ENV=%s|%s|%s|%s|%s|%s|%s\\n' \"${{GIT_CONFIG_COUNT:-<unset>}}\" \"${{GIT_CONFIG_KEY_0:-<unset>}}\" \"${{GIT_CONFIG_VALUE_0-<unset>}}\" \"${{GIT_CONFIG_KEY_1:-<unset>}}\" \"${{GIT_CONFIG_VALUE_1-<unset>}}\" \"${{GIT_CONFIG_KEY_2:-<unset>}}\" \"${{GIT_CONFIG_VALUE_2-<unset>}}\" >> \"{log}\"\n  printf '%s\\n' \"$@\" >> \"{log}\"\n  printf '%s\\n' '---' >> \"{log}\"\n  exit 0\nfi\nexec \"{real}\" \"$@\"\n",
        work = work.display(),
        canon = prw_types::hostpath::HostPath::canonical_or(&work).display(),
        log = log.display(),
        real = real_git.display(),
    );
    prw_types::program_file(&fake_git, &script);
    let git = GitCli::find().expect("fake git");
    let sha: CommitSha = "abcdef0".parse().expect("sha");
    git.push_leased(&work, "main", &sha).expect("push_leased");
    git.remote_head(&work, "main").expect("remote_head");
    git.fetch(&work, &["+refs/heads/main:refs/remotes/origin/main".into()])
        .expect("fetch");
    git.fetch_branch(&work, "main").expect("fetch_branch");
    git.fetch_from(
        &work,
        "origin",
        &["+refs/heads/main:refs/remotes/origin/main".into()],
    )
    .expect("fetch_from");
    git.origin_symrefs(&work).expect("origin_symrefs");
    git.fetch_ref(&work, "main").expect("fetch_ref");
    git.fetch_prune(&work).expect("fetch_prune");
    git.push_branch(&work, "feat/part27").expect("push_branch");

    let text = std::fs::read_to_string(&log).expect("log");
    let calls: Vec<Vec<&str>> = text
        .split("---\n")
        .filter(|chunk| !chunk.trim().is_empty())
        .map(|chunk| chunk.lines().collect())
        .collect();
    assert_eq!(calls.len(), 9, "{calls:?}");
    let expected_b64 = STANDARD.encode("x-access-token:signed-secret-token");
    let expected_env = format!(
        "ENV=17|credential.helper||http.https://ghe.example.test/.extraHeader|Authorization: Basic {expected_b64}|http.sslVerify|true"
    );
    for (call, verb) in calls.iter().zip([
        "push",
        "ls-remote",
        "fetch",
        "fetch",
        "fetch",
        "ls-remote",
        "fetch",
        "fetch",
        "push",
    ]) {
        assert_eq!(call[0], expected_env, "{call:?}");
        assert_eq!(call[1], "-c", "{call:?}");
        assert_eq!(call[2], "core.hooksPath=/dev/null", "{call:?}");
        assert_eq!(call[3], "-c", "{call:?}");
        assert_eq!(call[4], "core.fsmonitor=false", "{call:?}");
        assert_eq!(call[5], "-c", "{call:?}");
        assert_eq!(call[6], "diff.external=", "{call:?}");
        assert_eq!(call[7], "-c", "{call:?}");
        assert_eq!(call[8], "protocol.ext.allow=never", "{call:?}");
        assert_eq!(call[9], verb, "{call:?}");
        for arg in &call[1..] {
            assert!(!arg.contains("git-credential"), "{call:?}");
            assert!(!arg.contains("credential.helper"), "{call:?}");
            assert!(!arg.contains("signed-secret-token"), "{call:?}");
            assert!(!arg.contains(&expected_b64), "{call:?}");
        }
    }
}

#[test]
fn two_fetches_of_one_clone_at_once_both_succeed() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = repos.clone_to("other");
    let refs = ["+refs/heads/main:refs/remotes/origin/main".to_string()];
    for round in 0..5 {
        let moved = repos.commit(&other, "a.txt", &format!("round {round}"));
        repos.run(
            &other,
            &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
        );
        let together = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            let fetch = || {
                together.wait();
                git.fetch(&work, &refs).expect("fetched");
            };
            scope.spawn(fetch);
            scope.spawn(fetch);
        });
        assert_eq!(
            git.resolve(&work, "refs/remotes/origin/main").as_ref(),
            Some(&moved)
        );
    }
}

#[test]
fn a_fetch_that_finds_the_ref_locked_says_gits_words_and_works_once_it_is_free() {
    let repos = Repos::new();
    let (git, work) = (&repos.git, repos.work());
    let other = repos.clone_to("other");
    let moved = repos.commit(&other, "a.txt", "moved");
    repos.run(
        &other,
        &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
    );
    let refs = ["+refs/heads/main:refs/remotes/origin/main".to_string()];
    let lock = work.join(".git/refs/remotes/origin/main.lock");
    std::fs::create_dir_all(lock.parent().expect("the lock's folder")).expect("the lock's folder");
    std::fs::write(&lock, "").expect("the lock");

    let held = git.fetch(&work, &refs);
    assert!(
        matches!(&held, Err(Failed::Said(why)) if why.contains("cannot lock ref")),
        "{held:?}"
    );

    std::fs::remove_file(&lock).expect("the lock is freed");
    git.fetch(&work, &refs).expect("fetched");
    assert_eq!(git.resolve(&work, "refs/remotes/origin/main"), Some(moved));
}
