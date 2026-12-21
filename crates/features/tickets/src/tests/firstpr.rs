use std::path::PathBuf;

use mockall::predicate::eq;
use prw_core::git::{Failed, MockGit};
use prw_core::githost::{MockGitHost, Why, Wrote};
use prw_core::state::table_of;
use prw_pr::picture::PrFlags;
use prw_store::door::Call;
use prw_store::registry::Registry;
use prw_store::store;
use serde_json::json;

use super::*;
use crate::flow::TABLE;
use crate::step::Step;

const URL_99: &str = "https://github.com/acme/orders/pull/99";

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
        let (message, body) = (root.join("commit.md"), root.join("body.md"));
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

    fn open_with(
        &mut self,
        key: &str,
        setup_git: impl FnOnce(&mut MockGit, &Env),
        setup_host: impl FnOnce(&mut MockGitHost),
    ) -> Result<String, Error> {
        let mut git = MockGit::new();
        setup_git(&mut git, self);
        let mut branches = MockGitHost::new();
        setup_host(&mut branches);
        let (message, body) = (
            self.message.to_str().unwrap().to_string(),
            self.body.to_str().unwrap().to_string(),
        );
        FirstPr {
            title: "Add check",
            message_file: &message,
            body_file: &body,
            git: Some(&git),
            branches: Some(&branches),
        }
        .open(
            &self.dir,
            &self.reg,
            &mut self.conn,
            key,
            "PRJ-1-build",
            1_000_050,
        )
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn expect_branch_ready(git: &mut MockGit, staged: bool, count: u32) {
    git.expect_default_branch().returning(|_| "main".into());
    git.expect_fetch_prune().returning(|_| Ok(()));
    git.expect_resolve()
        .returning(|_, _| "abc1230".parse().ok());
    git.expect_current_branch()
        .returning(|_| Some("PRJ-1".into()));
    git.expect_staged().returning(move |_| Ok(staged));
    git.expect_count().returning(move |_, _, _| Ok(count));
}

fn app_drafted(conn: &Db, key: &str) -> bool {
    prw_store::keep::Keep::on(conn)
        .note_get(prw_pr::engine::APP_DRAFT, key)
        .unwrap()
        .is_some()
}

fn opening_note(env: &Env) -> Option<String> {
    prw_store::keep::Keep::on(&env.conn)
        .note_get("pr-opening", "PRJ-1")
        .unwrap()
}

fn write_draft(env: &Env, key: &str) {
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

#[test]
fn opening_first_pr_wires_commit_push_create_detach_and_stacked_base() {
    let mut env = Env::new("ok", &["plan", "written", "build_it", "test"]);
    let said = env
        .open_with(
            "PRJ-1",
            |git, env| {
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
            },
            |branches| {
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
                    .returning(|_, _, _, _, _, _| {
                        Wrote::Done("https://github.com/acme/orders/pull/42".into())
                    });
            },
        )
        .unwrap();
    assert_eq!(
        said,
        "PRJ-1: PR opened https://github.com/acme/orders/pull/42"
    );
    assert_eq!(Ticket::of(&env.conn, "PRJ-1").kept_state(), Some("pr"));
    assert!(app_drafted(&env.conn, "orders#42"));
}

#[test]
fn stacked_base_passes_base_merged_and_opens_pr_on_non_default_base() {
    let mut stacked = Env::new(
        "stacked",
        &["plan", "written", "build_it", "test", "pr_opened"],
    );
    let work_dir = stacked.dir.ticket_work(&"PRJ-1".parse().unwrap());
    std::fs::create_dir_all(&work_dir).unwrap();
    std::fs::write(work_dir.join("plan.md"), "Base: PRJ-0\n").unwrap();
    let said = stacked
        .open_with(
            "PRJ-1",
            |git, _| {
                expect_branch_ready(git, true, 0);
                git.expect_commit_file().returning(|_, _| Ok(()));
                git.expect_push_branch().returning(|_, _| Ok(()));
                git.expect_detach().returning(|_, _| Ok(()));
            },
            |branches| {
                branches.expect_open_pr_on().returning(|_, _| Ok(None));
                branches.expect_base_merged().returning(|_, _| Ok(false));
                branches
                    .expect_create_pr()
                    .withf(|_, branch, base, _, _, _| branch == "PRJ-1" && base == "PRJ-0")
                    .returning(|_, _, _, _, _, _| {
                        Wrote::Done("https://github.com/acme/orders/pull/77".into())
                    });
            },
        )
        .unwrap();
    assert_eq!(
        said,
        "PRJ-1: PR opened https://github.com/acme/orders/pull/77"
    );
}

#[test]
fn found_pr_wires_part_staged_push_and_by_hand_draft_gate() {
    let mut part = Env::new("found-part", &["plan", "written", "build_it", "test"]);
    Work {
        repo: "orders".into(),
        folder: part.folder.display().to_string(),
        branch: String::new(),
    }
    .keep(&mut part.conn, "PRJ-1@orders")
    .unwrap();
    let said = part
        .open_with(
            "PRJ-1@orders",
            |git, _| {
                git.expect_staged().returning(|_| Ok(false));
                git.expect_push_branch().times(0);
                git.expect_detach().times(1).returning(|_, _| Ok(()));
            },
            |b| {
                b.expect_open_pr_on()
                    .times(1)
                    .returning(|_, _| Ok(Some(URL_99.into())));
                b.expect_create_pr().times(0);
            },
        )
        .unwrap();
    assert_eq!(
        said,
        format!("PRJ-1@orders: {URL_99} is open, no second PR")
    );
    assert_eq!(Ticket::of(&part.conn, "PRJ-1").kept_state(), Some("test"));

    let mut staged = Env::new("found-staged", &["plan", "written", "build_it", "test"]);
    staged
        .open_with(
            "PRJ-1",
            |git, _| {
                expect_branch_ready(git, true, 0);
                git.expect_commit_file().times(1).returning(|_, _| Ok(()));
                git.expect_push_branch().times(1).returning(|_, _| Ok(()));
                git.expect_detach().times(1).returning(|_, _| Ok(()));
            },
            |b| {
                b.expect_open_pr_on()
                    .returning(|_, _| Ok(Some(URL_99.into())));
                b.expect_create_pr().times(0);
            },
        )
        .unwrap();
    assert_eq!(Ticket::of(&staged.conn, "PRJ-1").kept_state(), Some("pr"));

    let mut by_hand = Env::new("by-hand", &["plan", "written", "build_it", "test"]);
    write_draft(&by_hand, "orders#99");
    by_hand
        .open_with(
            "PRJ-1",
            |git, _| {
                git.expect_staged().returning(|_| Ok(false));
                git.expect_detach().times(1).returning(|_, _| Ok(()));
            },
            |b| {
                b.expect_open_pr_on()
                    .returning(|_, _| Ok(Some(URL_99.into())));
            },
        )
        .unwrap();
    assert!(!app_drafted(&by_hand.conn, "orders#99"));
}

#[test]
fn lost_answer_claims_draft_on_retry_and_github_refusal_forgets_note() {
    let mut lost = Env::new("lost", &["plan", "written", "build_it", "test"]);
    let err = lost
        .open_with(
            "PRJ-1",
            |git, _| {
                expect_branch_ready(git, false, 1);
                git.expect_push_branch().times(1).returning(|_, _| Ok(()));
            },
            |b| {
                b.expect_open_pr_on().times(1).returning(|_, _| Ok(None));
                b.expect_create_pr()
                    .times(1)
                    .returning(|_, _, _, _, _, _| Wrote::Unsure(Why("timeout".into())));
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("say the word again"), "{err}");
    assert_eq!(opening_note(&lost).as_deref(), Some("orders PRJ-1"));
    write_draft(&lost, "orders#99");
    lost.open_with(
        "PRJ-1",
        |git, _| {
            git.expect_staged().returning(|_| Ok(false));
            git.expect_detach().times(1).returning(|_, _| Ok(()));
        },
        |b| {
            b.expect_open_pr_on()
                .times(1)
                .returning(|_, _| Ok(Some(URL_99.into())));
        },
    )
    .unwrap();
    assert!(app_drafted(&lost.conn, "orders#99"));
    assert_eq!(opening_note(&lost), None);

    let mut refused = Env::new("refused", &["plan", "written", "build_it", "test"]);
    let err = refused
        .open_with(
            "PRJ-1",
            |git, _| {
                expect_branch_ready(git, false, 1);
                git.expect_push_branch().returning(|_, _| Ok(()));
            },
            |b| {
                b.expect_open_pr_on().returning(|_, _| Ok(None));
                b.expect_create_pr()
                    .returning(|_, _, _, _, _, _| Wrote::Refused(Why("no commits".into())));
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("no commits"));
    assert_eq!(opening_note(&refused), None);
}

#[test]
fn errors_wire_host_count_staged_and_carry_conflict() {
    let mut look_err = Env::new("look-err", &["plan", "written", "build_it", "test"]);
    let err = look_err
        .open_with(
            "PRJ-1",
            |_, _| {},
            |b| {
                b.expect_open_pr_on()
                    .returning(|_, _| Err(HostError::from_line("gh down".into())));
                b.expect_create_pr().times(0);
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("gh down"));

    let mut count_err = Env::new("count-err", &["plan", "written", "build_it", "test"]);
    let err = count_err
        .open_with(
            "PRJ-1",
            |git, _| {
                git.expect_default_branch().returning(|_| "main".into());
                git.expect_fetch_prune().returning(|_| Ok(()));
                git.expect_resolve()
                    .returning(|_, _| "abc1230".parse().ok());
                git.expect_current_branch()
                    .returning(|_| Some("PRJ-1".into()));
                git.expect_staged().returning(|_| Ok(false));
                git.expect_count()
                    .returning(|_, _, _| Err(Failed::Said("bad object".into())));
            },
            |b| {
                b.expect_open_pr_on().returning(|_, _| Ok(None));
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("bad object"));

    let mut carry = Env::new("carry", &["plan", "written", "build_it", "test"]);
    let aside = prw_core::git::Aside::new("3333333".parse().unwrap());
    let err = carry
        .open_with(
            "PRJ-1",
            move |git, _| {
                git.expect_default_branch().returning(|_| "main".into());
                git.expect_fetch_prune().returning(|_| Ok(()));
                git.expect_resolve()
                    .returning(|_, _| "aaab123".parse().ok());
                git.expect_staged().returning(|_| Ok(true));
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
                git.expect_set_aside()
                    .times(1)
                    .returning(move |_, _| Ok(Some(aside.clone())));
                git.expect_reset_hard_to().returning(|_, _| Ok(()));
                git.expect_bring_back()
                    .times(2)
                    .returning(|_, _, _| Err(Failed::Said("conflict in a.txt".into())));
            },
            |b| {
                b.expect_open_pr_on().returning(|_, _| Ok(None));
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("does not fit on origin/main") && err.contains("conflict in a.txt"));
}

#[test]
fn staged_files_land_on_the_moved_base_when_the_worktree_holds_its_old_tip() {
    let mut moved = Env::new("moved", &["plan", "written", "build_it", "test"]);
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let said = moved
        .open_with(
            "PRJ-1",
            move |git, env| {
                git.expect_default_branch().returning(|_| "main".into());
                git.expect_fetch_prune().returning(|_| Ok(()));
                git.expect_resolve()
                    .returning(|_, _| "abc1230".parse().ok());
                git.expect_staged().returning(|_| Ok(true));
                git.expect_current_branch().returning(|_| None);
                git.expect_head()
                    .returning(|_| Ok("abc1230".parse().unwrap()));
                git.expect_intent_to_add().returning(|_| Ok(vec![]));
                git.expect_is_ancestor().returning(move |_, _, _| {
                    asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= 1
                });
                git.expect_detach()
                    .times(1..)
                    .withf(|_, target| target == "origin/main" || target == "HEAD")
                    .returning(|_, _| Ok(()));
                git.expect_cherry_ahead().times(0);
                git.expect_rebase_onto().times(0);
                git.expect_count().returning(|_, _, _| Ok(0));
                git.expect_checkout_branch().returning(|_, _, _| Ok(()));
                git.expect_commit_file()
                    .with(eq(env.folder.clone()), eq(env.message.clone()))
                    .returning(|_, _| Ok(()));
                git.expect_push_branch().returning(|_, _| Ok(()));
            },
            |branches| {
                branches.expect_open_pr_on().returning(|_, _| Ok(None));
                branches.expect_create_pr().returning(|_, _, _, _, _, _| {
                    Wrote::Done("https://github.com/acme/orders/pull/9".into())
                });
            },
        )
        .unwrap();
    assert!(said.contains("PR opened"));
}
