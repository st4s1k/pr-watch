use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::git::{Failed, MockGit};
use prw_core::githost::MockGitHost;
use prw_core::githost::{Why, Wrote};
use prw_core::state::table_of;
use prw_pr::picture::PrFlags;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use serde_json::json;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

struct Env {
    root: PathBuf,
    dir: StateDir,
    conn: Db,
    reg: Registry,
    folder: PathBuf,
    message: PathBuf,
    body: PathBuf,
}

impl Env {
    fn new(name: &str, step_events: &[&str]) -> Env {
        let root = std::env::temp_dir().join(format!("prw-firstpr-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("worktree");
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        let message = root.join("commit.md");
        let body = root.join("body.md");
        std::fs::write(&message, "PRJ-1: add check\n").unwrap();
        std::fs::write(&body, "## Summary\n\nDetails\n").unwrap();
        let dir = StateDir::new(&root);
        std::fs::write(
            dir.config(),
            json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        let mut conn = store::open(&dir.db()).unwrap();
        let mut reg = Registry::default();
        reg.add(table_of::<Step>());
        for event in step_events {
            Call {
                tbl: TABLE,
                key: "PRJ-1",
                event,
                by: if *event == "build_it" {
                    "you"
                } else {
                    "session:p"
                },
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut conn, &reg, 1_000_000)
            .unwrap();
        }
        Work {
            repo: "orders".into(),
            folder: folder.display().to_string(),
            branch: String::new(),
        }
        .keep(&mut conn, "PRJ-1")
        .unwrap();
        Env {
            root,
            dir,
            conn,
            reg,
            folder,
            message,
            body,
        }
    }

    fn open(
        &mut self,
        title: &str,
        git: Option<&dyn Git>,
        branches: Option<&dyn GitHost>,
        session: &str,
    ) -> Result<String, Error> {
        self.open_key("PRJ-1", title, git, branches, session)
    }

    fn open_key(
        &mut self,
        key: &str,
        title: &str,
        git: Option<&dyn Git>,
        branches: Option<&dyn GitHost>,
        session: &str,
    ) -> Result<String, Error> {
        let message = self.message.to_str().unwrap();
        let body = self.body.to_str().unwrap();
        FirstPr {
            title,
            message_file: message,
            body_file: body,
            git,
            branches,
        }
        .open(
            &self.dir,
            &self.reg,
            &mut self.conn,
            key,
            session,
            1_000_050,
        )
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn app_drafted(conn: &Db, key: &str) -> bool {
    prw_store::keep::Keep::on(conn)
        .note_get(prw_pr::engine::APP_DRAFT, key)
        .unwrap()
        .is_some()
}

#[test]
fn opening_a_first_pr_commits_pushes_creates_detaches_and_moves_step_to_pr() {
    let mut env = Env::new("ok", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().times(2).returning(|_| Ok(()));
    git.expect_intent_to_add().returning(|_| Ok(vec![]));
    git.expect_is_ancestor().returning(|_, _, _| true);
    git.expect_resolve()
        .with(eq(env.folder.clone()), eq("origin/main"))
        .returning(|_, _| "abc1230".parse().ok());
    git.expect_staged().returning(|_| Ok(true));
    git.expect_count().returning(|_, _, _| Ok(0));
    git.expect_current_branch().returning(|_| None);
    git.expect_head()
        .returning(|_| Ok("abc1230".parse().unwrap()));
    git.expect_checkout_branch()
        .times(1)
        .with(eq(env.folder.clone()), eq("PRJ-1"), eq("HEAD"))
        .returning(|_, _, _| Ok(()));
    git.expect_commit_file()
        .times(1)
        .with(eq(env.folder.clone()), eq(env.message.clone()))
        .returning(|_, _| Ok(()));
    git.expect_push_branch()
        .times(1)
        .with(eq(env.folder.clone()), eq("PRJ-1"))
        .returning(|_, _| Ok(()));
    git.expect_detach()
        .times(1)
        .with(eq(env.folder.clone()), eq("HEAD"))
        .returning(|_, _| Ok(()));

    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));
    branches
        .expect_create_pr()
        .times(1)
        .withf(|repo, branch, base, title, _, draft| {
            repo.name.as_str() == "orders"
                && branch == "PRJ-1"
                && base == "main"
                && title == "[PRJ-1] Add check"
                && *draft
        })
        .returning(|_, _, _, _, _, _| Wrote::Done("https://github.com/acme/orders/pull/42".into()));

    let said = env
        .open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap();

    assert_eq!(
        said,
        "PRJ-1: PR opened https://github.com/acme/orders/pull/42"
    );
    assert_eq!(Ticket::of(&env.conn, "PRJ-1").kept_state(), Some("pr"));
    assert_eq!(
        FirstPr::open_one(&env.conn, "PRJ-1", "orders").as_deref(),
        Some("orders#42")
    );
    assert!(app_drafted(&env.conn, "orders#42"));
}

#[test]
fn nothing_staged_and_no_commits_ahead_refuses_before_push() {
    let mut env = Env::new("empty", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().times(2).returning(|_| Ok(()));
    git.expect_intent_to_add().returning(|_| Ok(vec![]));
    git.expect_is_ancestor().returning(|_, _, _| true);
    git.expect_current_branch().returning(|_| None);
    git.expect_head()
        .returning(|_| Ok("abc1230".parse().unwrap()));
    git.expect_resolve()
        .returning(|_, _| "abc1230".parse().ok());
    git.expect_staged().returning(|_| Ok(false));
    git.expect_count().returning(|_, _, _| Ok(0));
    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));

    let err = env
        .open("Add check", Some(&git), Some(&branches), "")
        .unwrap_err()
        .to_string();

    assert!(err.contains("nothing is staged"), "{err}");
    assert_eq!(Ticket::of(&env.conn, "PRJ-1").kept_state(), Some("test"));
}

#[test]
fn a_merged_plan_base_branch_is_refused_with_fix_words() {
    let mut env = Env::new("merged-base", &["plan", "written", "build_it", "test"]);
    let work_dir = env.dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: origin/PRJ-0\n").unwrap();

    let mut git = MockGit::new();
    git.expect_fetch_prune().times(1).returning(|_| Ok(()));
    git.expect_resolve()
        .with(eq(env.folder.clone()), eq("origin/PRJ-0"))
        .returning(|_, _| "a1d1230".parse().ok());
    git.expect_default_branch().returning(|_| "main".into());

    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));
    branches
        .expect_base_merged()
        .times(1)
        .withf(|repo, base| repo.name.as_str() == "orders" && base == "PRJ-0")
        .returning(|_, _| Ok(true));

    let err = env
        .open("PRJ-1: Add check", Some(&git), Some(&branches), "")
        .unwrap_err()
        .to_string();

    assert!(err.contains("the base PRJ-0 has a merged PR"), "{err}");
}

#[test]
fn staged_changes_off_target_carry_over_stash_and_pop() {
    let mut env = Env::new("carry", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "aaab123".parse().ok());
    git.expect_staged().returning(|_| Ok(true));
    git.expect_count().returning(|_, _, _| Ok(0));
    git.expect_current_branch()
        .returning(|_| Some("other".into()));
    git.expect_head()
        .returning(|_| Ok("000e000".parse().unwrap()));
    git.expect_detach().returning(|_, _| Ok(()));
    git.expect_intent_to_add().returning(|_| Ok(vec![]));
    git.expect_is_ancestor().returning(|_, _, _| false);
    git.expect_rebasing().returning(|_| false);
    git.expect_files()
        .returning(|_, _| Ok(vec!["a.txt".into()]));
    git.expect_cherry_ahead().returning(|_, _| Ok(false));
    let aside = prw_core::git::Aside::new("3333333".parse().unwrap());
    let returned = aside.clone();
    git.expect_set_aside()
        .times(1)
        .returning(move |_, _| Ok(Some(returned.clone())));
    git.expect_reset_hard_to().returning(|_, _| Ok(()));
    git.expect_checkout_branch().times(0);
    git.expect_bring_back()
        .withf(move |_, back, with_index| *back == aside && *with_index)
        .times(2)
        .returning(|_, _, _| Err(Failed::Said("conflict in a.txt".into())));
    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));

    let err = env
        .open("Add check", Some(&git), Some(&branches), "")
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("does not fit on origin/main") && err.contains("conflict in a.txt"),
        "{err}"
    );
}

#[test]
fn git_error_at_staged_refuses_before_stashing_or_checking_out() {
    let mut env = Env::new("staged-err", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "aaab123".parse().ok());
    git.expect_staged()
        .times(1)
        .returning(|_| Err(Failed::Said("not a git repo".into())));
    git.expect_set_aside().never();
    git.expect_bring_back().never();
    git.expect_checkout_branch().never();
    git.expect_detach().never();
    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));

    let err = env
        .open("Add check", Some(&git), Some(&branches), "")
        .unwrap_err()
        .to_string();

    assert!(err.contains("not a git repo"), "{err}");
}

#[test]
fn retry_in_step_pr_reuses_an_already_open_pr_marks_its_draft_and_unsure_create_asks_to_try_again()
{
    let mut env = Env::new(
        "retry",
        &["plan", "written", "build_it", "test", "pr_opened"],
    );
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    git.expect_detach().returning(|_, _| Ok(()));
    let mut branches = MockGitHost::new();
    branches
        .expect_open_pr_on()
        .times(1)
        .withf(|repo, branch| repo.name.as_str() == "orders" && branch == "PRJ-1")
        .returning(|_, _| Ok(Some("https://github.com/acme/orders/pull/99".into())));

    let said = env
        .open("Add check", Some(&git), Some(&branches), "")
        .unwrap();
    assert_eq!(
        said,
        "PRJ-1: https://github.com/acme/orders/pull/99 is open, no second PR"
    );
    assert!(app_drafted(&env.conn, "orders#99"));

    let mut env2 = Env::new("unsure", &["plan", "written", "build_it", "test"]);
    let mut git2 = MockGit::new();
    git2.expect_default_branch().returning(|_| "main".into());
    git2.expect_fetch_prune().returning(|_| Ok(()));
    git2.expect_resolve()
        .returning(|_, _| "abc1230".parse().ok());
    git2.expect_staged().returning(|_| Ok(false));
    git2.expect_count().returning(|_, _, _| Ok(1));
    git2.expect_current_branch()
        .returning(|_| Some("PRJ-1".into()));
    git2.expect_push_branch().returning(|_, _| Ok(()));
    let mut branches2 = MockGitHost::new();
    branches2.expect_open_pr_on().returning(|_, _| Ok(None));
    branches2
        .expect_create_pr()
        .returning(|_, _, _, _, _, _| Wrote::Unsure(Why("timeout".into())));

    let err = env2
        .open("Add check", Some(&git2), Some(&branches2), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("say the word again"), "{err}");
}

#[test]
fn missing_base_refuses_and_open_non_main_base_or_lost_pr_opens_the_pr() {
    let mut missing = Env::new("missing-base", &["plan", "written", "build_it", "test"]);
    let work_dir = missing.dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: PRJ-0\n").unwrap();
    let mut git = MockGit::new();
    git.expect_fetch_prune().times(1).returning(|_| Ok(()));
    git.expect_resolve().returning(|_, _| None);
    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));
    let err = missing
        .open("Add check", Some(&git), Some(&branches), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("the base PRJ-0 is not on origin"), "{err}");

    let mut stacked = Env::new(
        "stacked",
        &["plan", "written", "build_it", "test", "pr_opened"],
    );
    let work_dir = stacked.dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: PRJ-0\n").unwrap();
    let mut git2 = MockGit::new();
    git2.expect_fetch_prune().returning(|_| Ok(()));
    git2.expect_resolve()
        .with(eq(stacked.folder.clone()), eq("origin/PRJ-0"))
        .returning(|_, _| "ba5e123".parse().ok());
    git2.expect_default_branch().returning(|_| "main".into());
    git2.expect_staged().returning(|_| Ok(true));
    git2.expect_count().returning(|_, _, _| Ok(0));
    git2.expect_current_branch().returning(|_| None);
    git2.expect_head()
        .returning(|_| Ok("ba5e123".parse().unwrap()));
    git2.expect_intent_to_add().returning(|_| Ok(vec![]));
    git2.expect_is_ancestor().returning(|_, _, _| true);
    git2.expect_checkout_branch()
        .with(eq(stacked.folder.clone()), eq("PRJ-1"), eq("HEAD"))
        .returning(|_, _, _| Ok(()));
    git2.expect_commit_file().returning(|_, _| Ok(()));
    git2.expect_push_branch().returning(|_, _| Ok(()));
    git2.expect_detach().returning(|_, _| Ok(()));
    let mut branches2 = MockGitHost::new();
    branches2.expect_open_pr_on().returning(|_, _| Ok(None));
    branches2.expect_base_merged().returning(|_, _| Ok(false));
    branches2
        .expect_create_pr()
        .withf(|_, branch, base, _, _, _| branch == "PRJ-1" && base == "PRJ-0")
        .returning(|_, _, _, _, _, _| Wrote::Done("https://github.com/acme/orders/pull/77".into()));

    let said = stacked
        .open("Add check", Some(&git2), Some(&branches2), "")
        .unwrap();
    assert_eq!(
        said,
        "PRJ-1: PR opened https://github.com/acme/orders/pull/77"
    );
}

fn base_of(name: &str, line: &str) -> Option<String> {
    let env = Env::new(name, &[]);
    let work_dir = env.dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), format!("{line}\n")).unwrap();
    FirstPr::base_named(&env.dir, "PRJ-1")
}

#[test]
fn the_base_word_loses_the_sentences_full_stop_and_keeps_its_branch() {
    let named = base_of(
        "stop",
        "Base: main. Nothing this part needs is only in an open PR.",
    );
    assert_eq!(named.as_deref(), Some("main"));
    assert_eq!(
        base_of("semi", "Base: `PRJ-0`; it has the model").as_deref(),
        Some("PRJ-0")
    );
}

#[test]
fn the_base_word_still_ends_at_a_comma_and_loses_origin() {
    assert_eq!(
        base_of("comma", "Base: main, because nothing is open").as_deref(),
        Some("main")
    );
    assert_eq!(
        base_of("origin", "Base: origin/release-2").as_deref(),
        Some("release-2")
    );
}

#[test]
fn a_refused_base_names_the_file_it_was_read_from() {
    let mut plain = Env::new("file-plain", &["plan", "written", "build_it", "test"]);
    let work_dir = plain.dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: PRJ-0\n").unwrap();
    let mut git = MockGit::new();
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve().returning(|_, _| None);
    let err = plain
        .open("Add check", Some(&git), Some(&none_listed()), "")
        .unwrap_err()
        .to_string();
    assert!(err.contains("Change plan.md's `Base:` line"), "{err}");

    let mut part = Env::new("file-part", &[]);
    Work {
        repo: "orders".into(),
        folder: part.folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut part.conn, "PRJ-1@orders")
    .unwrap();
    let work_dir = part.dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("notes-orders.md"), "Base: PRJ-0. Why.\n").unwrap();
    let mut git = MockGit::new();
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve().returning(|_, _| None);
    let err = part
        .open_key(
            "PRJ-1@orders",
            "Add check",
            Some(&git),
            Some(&none_listed()),
            "",
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("the base PRJ-0 is not on origin"), "{err}");
    assert!(
        err.contains("Change notes-orders.md's `Base:` line"),
        "{err}"
    );
}

#[test]
fn a_count_that_fails_refuses_instead_of_reading_as_nothing_ahead() {
    let mut env = Env::new("count", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "abc1230".parse().ok());
    git.expect_current_branch()
        .returning(|_| Some("PRJ-1".into()));
    git.expect_staged().returning(|_| Ok(false));
    git.expect_count()
        .returning(|_, _, _| Err(Failed::Said("bad object".into())));
    git.expect_push_branch().times(0);
    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));
    branches.expect_create_pr().times(0);

    let err = env
        .open("Add check", Some(&git), Some(&branches), "")
        .unwrap_err()
        .to_string();

    assert!(err.contains("bad object"), "{err}");
    assert!(!err.contains("nothing is staged"), "{err}");
}

const URL_99: &str = "https://github.com/acme/orders/pull/99";

fn none_listed() -> MockGitHost {
    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));
    branches
}

fn finds(branches: &mut MockGitHost) {
    branches
        .expect_open_pr_on()
        .times(1)
        .withf(|repo, branch| repo.name.as_str() == "orders" && branch == "PRJ-1")
        .returning(|_, _| Ok(Some(URL_99.into())));
    branches.expect_create_pr().times(0);
}

fn ends_at_head(git: &mut MockGit, folder: &Path) {
    git.expect_detach()
        .times(1)
        .with(eq(folder.to_path_buf()), eq("HEAD"))
        .returning(|_, _| Ok(()));
}

fn a_check_has_read_the_draft(env: &Env, key: &str) {
    let picture = Picture {
        key: key.into(),
        mine: true,
        branch: "PRJ-1".into(),
        flags: PrFlags {
            draft: true,
            ..PrFlags::default()
        },
        ..Picture::default()
    };
    prw_store::keep::Keep::on(&env.conn)
        .put_picture(
            prw_pr::engine::PR,
            key,
            1_000_001,
            &serde_json::to_string(&picture).unwrap(),
        )
        .unwrap();
}

fn opening_note(env: &Env) -> Option<String> {
    prw_store::keep::Keep::on(&env.conn)
        .note_get("pr-opening", "PRJ-1")
        .unwrap()
}

#[test]
fn a_pr_github_has_at_step_test_is_taken_with_nothing_pushed_or_created() {
    let mut env = Env::new("found-test", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    git.expect_push_branch().times(0);
    ends_at_head(&mut git, &env.folder);
    let mut branches = MockGitHost::new();
    finds(&mut branches);

    let said = env
        .open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap();

    assert_eq!(said, format!("PRJ-1: {URL_99} is open, no second PR"));
    assert_eq!(Ticket::of(&env.conn, "PRJ-1").kept_state(), Some("pr"));
    assert!(app_drafted(&env.conn, "orders#99"));
}

#[test]
fn a_pr_github_has_for_a_part_is_taken_and_the_tickets_step_stays() {
    let mut env = Env::new("found-part", &["plan", "written", "build_it", "test"]);
    Work {
        repo: "orders".into(),
        folder: env.folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut env.conn, "PRJ-1@orders")
    .unwrap();
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    git.expect_push_branch().times(0);
    ends_at_head(&mut git, &env.folder);
    let mut branches = MockGitHost::new();
    branches
        .expect_open_pr_on()
        .times(1)
        .withf(|repo, branch| repo.name.as_str() == "orders" && branch == "PRJ-1")
        .returning(|_, _| Ok(Some(URL_99.into())));
    branches.expect_create_pr().times(0);

    let said = env
        .open_key(
            "PRJ-1@orders",
            "Add check",
            Some(&git),
            Some(&branches),
            "PRJ-1-build",
        )
        .unwrap();

    assert_eq!(
        said,
        format!("PRJ-1@orders: {URL_99} is open, no second PR")
    );
    assert_eq!(Ticket::of(&env.conn, "PRJ-1").kept_state(), Some("test"));
    assert!(app_drafted(&env.conn, "orders#99"));
}

#[test]
fn a_pr_github_has_and_a_staged_change_pushes_the_change_and_creates_nothing() {
    let mut env = Env::new("found-staged", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "abc1230".parse().ok());
    git.expect_current_branch()
        .returning(|_| Some("PRJ-1".into()));
    git.expect_staged().returning(|_| Ok(true));
    git.expect_commit_file()
        .times(1)
        .with(eq(env.folder.clone()), eq(env.message.clone()))
        .returning(|_, _| Ok(()));
    git.expect_push_branch()
        .times(1)
        .with(eq(env.folder.clone()), eq("PRJ-1"))
        .returning(|_, _| Ok(()));
    ends_at_head(&mut git, &env.folder);
    let mut branches = MockGitHost::new();
    finds(&mut branches);

    env.open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap();

    assert_eq!(Ticket::of(&env.conn, "PRJ-1").kept_state(), Some("pr"));
}

#[test]
fn a_lost_answer_is_taken_at_the_next_word_with_one_create_and_the_draft_mark() {
    let mut env = Env::new("lost", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "abc1230".parse().ok());
    git.expect_current_branch()
        .returning(|_| Some("PRJ-1".into()));
    git.expect_staged().returning(|_| Ok(false));
    git.expect_count().returning(|_, _, _| Ok(1));
    git.expect_push_branch().times(1).returning(|_, _| Ok(()));
    ends_at_head(&mut git, &env.folder);
    let mut branches = MockGitHost::new();
    let mut listed = 0;
    branches
        .expect_open_pr_on()
        .times(2)
        .returning(move |_, _| {
            listed += 1;
            Ok((listed > 1).then(|| URL_99.to_string()))
        });
    branches
        .expect_create_pr()
        .times(1)
        .returning(|_, _, _, _, _, _| Wrote::Unsure(Why("timeout".into())));

    let first = env
        .open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap_err()
        .to_string();
    assert!(first.contains("say the word again"), "{first}");
    assert_eq!(opening_note(&env).as_deref(), Some("orders PRJ-1"));

    a_check_has_read_the_draft(&env, "orders#99");
    assert!(!app_drafted(&env.conn, "orders#99"));
    env.open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap();

    assert!(app_drafted(&env.conn, "orders#99"));
    assert_eq!(opening_note(&env), None);
}

#[test]
fn a_pr_of_yours_on_the_branch_with_no_opening_note_is_not_marked_as_the_apps() {
    let mut env = Env::new("by-hand", &["plan", "written", "build_it", "test"]);
    a_check_has_read_the_draft(&env, "orders#99");
    let mut git = MockGit::new();
    git.expect_staged().returning(|_| Ok(false));
    ends_at_head(&mut git, &env.folder);
    let mut branches = MockGitHost::new();
    finds(&mut branches);

    env.open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap();

    assert!(!app_drafted(&env.conn, "orders#99"));
}

#[test]
fn a_refusal_from_github_drops_the_opening_note() {
    let mut env = Env::new("refused", &["plan", "written", "build_it", "test"]);
    let mut git = MockGit::new();
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "abc1230".parse().ok());
    git.expect_current_branch()
        .returning(|_| Some("PRJ-1".into()));
    git.expect_staged().returning(|_| Ok(false));
    git.expect_count().returning(|_, _, _| Ok(1));
    git.expect_push_branch().returning(|_, _| Ok(()));
    let mut branches = MockGitHost::new();
    branches.expect_open_pr_on().returning(|_, _| Ok(None));
    branches
        .expect_create_pr()
        .returning(|_, _, _, _, _, _| Wrote::Refused(Why("no commits between".into())));

    let err = env
        .open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap_err()
        .to_string();

    assert!(err.contains("no commits between"), "{err}");
    assert_eq!(opening_note(&env), None);
}

#[test]
fn a_failed_look_for_the_pr_commits_pushes_and_creates_nothing() {
    let mut env = Env::new("look-fails", &["plan", "written", "build_it", "test"]);
    let git = MockGit::new();
    let mut branches = MockGitHost::new();
    branches
        .expect_open_pr_on()
        .returning(|_, _| Err(HostError::from_line("gh went away".into())));
    branches.expect_create_pr().times(0);

    let err = env
        .open("Add check", Some(&git), Some(&branches), "PRJ-1-build")
        .unwrap_err()
        .to_string();

    assert!(err.contains("gh went away"), "{err}");
    assert_eq!(opening_note(&env), None);
}
