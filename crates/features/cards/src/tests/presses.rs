use std::path::{Path, PathBuf};

use prw_core::cli::provider::MockProvider;
use prw_core::git::MockGit;
use prw_core::githost::{GitHost, MockGitHost, Wrote};
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::Kind;
use prw_core::sessions::MockSessions;
use prw_merge::checks::Checks as MergeChecks;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::lane::DirectCtx;
use prw_pr::picture::{BranchState, Checks, FailedCheck, MainDiff, Picture, PrFlags, StagedFlags};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_rebase::conflict::ConflictJob;
use prw_rebase::now::Pressed;
use prw_rebase::rebases::Rebases;
use prw_sessions::record::Record;
use prw_store::keep::{Keep, Staged};
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use prw_types::SessionId;
use serde_json::{json, Value};

use crate::minebehind::BehindBody;
use crate::minecheck::CheckBody;
use crate::onecard::card;
use crate::ready::Ready;

const KEY: &str = "orders#167";
const HEAD: &str = "0000111";
const REQ_RUN: &str = "https://github.com/acme/orders/actions/runs/555/job/1";
const OPT_RUN: &str = "https://github.com/acme/orders/actions/runs/666/job/2";
const NOW: i64 = 20_000 * 86_400;

struct TempFolder(PathBuf);

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Case {
    state: Pr,
    mask: u8,
}

impl Case {
    fn fork(&self) -> bool {
        self.mask & 1 != 0
    }

    fn draft(&self) -> bool {
        self.mask & 2 != 0
    }

    fn conflicts(&self) -> bool {
        self.mask & 4 != 0
    }

    fn staged(&self) -> bool {
        self.mask & 8 != 0
    }

    fn picture(&self) -> Picture {
        Picture {
            key: KEY.into(),
            mine: true,
            merged: self.state == Pr::Merged,
            closed: self.state == Pr::Closed,
            head: HEAD.parse().ok(),
            base: "main".into(),
            main: "main".into(),
            branch: "ORD-5-fix".into(),
            flags: PrFlags {
                draft: self.draft(),
                ..PrFlags::default()
            },
            branch_state: BranchState {
                fork: self.fork(),
                branch_there: true,
                ..BranchState::default()
            },
            main_diff: MainDiff {
                behind_main: true,
                conflicts: self.conflicts(),
            },
            staged: StagedFlags {
                fixes: self.staged(),
                ..StagedFlags::default()
            },
            checks: Checks {
                failing: 1,
                rows: vec![FailedCheck {
                    name: "test".into(),
                    url: REQ_RUN.into(),
                    ..FailedCheck::default()
                }],
                optional: vec![FailedCheck {
                    name: "lint".into(),
                    url: OPT_RUN.into(),
                    ..FailedCheck::default()
                }],
                ..Checks::default()
            },
            ..Picture::default()
        }
    }

    fn tag(&self) -> String {
        format!(
            "state={:?} fork={} draft={} conflicts={} staged={}",
            self.state,
            self.fork(),
            self.draft(),
            self.conflicts(),
            self.staged()
        )
    }
}

fn make_ctx<'a>(state_dir: &'a StateDir, conn: &'a mut store::Db, reg: &'a Registry) -> Ctx<'a> {
    let mut ctx = Ctx::at(conn, reg, state_dir, NOW);
    ctx.auto_work.fix = true;
    ctx.auto_work.push = true;
    ctx.auto_branch.rebase = true;
    ctx
}

fn rerun_pressed(ctx: &mut Ctx, pr: &PrKey, check: &str, host: &dyn GitHost) -> (bool, String) {
    let checks = match MergeChecks::hosted(pr, check, Ok(host)) {
        Ok(checks) => checks,
        Err(said) => return said,
    };
    let plan = match MergeChecks::rerun_plan(ctx, pr, check) {
        Ok(plan) => plan,
        Err(said) => return said,
    };
    let outcome = checks.rerun_call(&plan);
    MergeChecks::rerun_keep(ctx, &plan, outcome)
}

fn setup_state_dir(dir: &Path) -> StateDir {
    let state_dir = StateDir::new(dir);
    std::fs::create_dir_all(dir).unwrap();
    let cfg = json!({
        "me": "me",
        "notifications": false,
        "repos": [{"repo": "acme/orders", "name": "orders", "host": "github.com"}]
    });
    std::fs::write(state_dir.config(), cfg.to_string()).unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    let place = state_dir.pr_worktree(&pr);
    let clone = state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    state_dir
}

fn seed_db(state_dir: &StateDir, conn: &mut store::Db, reg: &Registry, case: &Case, pic: &Picture) {
    let facts = serde_json::to_string(pic).unwrap();
    Keep::on(conn).put_picture(PR, KEY, NOW, &facts).unwrap();
    {
        let mut ctx = make_ctx(state_dir, conn, reg);
        PullRequest::first_seen(&mut ctx, KEY, PrEvent::SeenDraft, Pr::Draft).unwrap();
    }
    let job = if case.state == Pr::ConflictsWithMain {
        format!("conflict-{KEY}-1")
    } else {
        String::new()
    };
    conn.write(|tx| {
        tx.exec(
            "UPDATE states SET state = ?1, owner_job = ?2 WHERE tbl = ?3 AND key = ?4",
            [case.state.id(), job.as_str(), PR, KEY],
        )
    })
    .unwrap();
    if case.staged() {
        Keep::on(conn)
            .put_staged(
                KEY,
                &Staged {
                    folder: String::new(),
                    head: HEAD.parse().ok(),
                    read: None,
                },
                NOW,
            )
            .unwrap();
    }
    let sid: SessionId = "conflict-orders-167".parse().unwrap();
    let record = Record {
        kind: Kind::Conflict,
        pr: KEY.into(),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(conn, &record, false).unwrap();
    let read_pic = make_ctx(state_dir, conn, reg).picture(KEY).unwrap();
    assert_eq!(read_pic.staged.fixes, case.staged(), "{}", case.tag());
}

fn ready_act(ready: &Value, kind: &str) -> Option<String> {
    ready["missing"]
        .as_array()?
        .iter()
        .find(|item| item["kind"] == kind)
        .and_then(|item| item["act"].as_str())
        .map(String::from)
}

#[derive(Default)]
struct Mocks {
    git: MockGit,
    host: MockGitHost,
    sessions: MockSessions,
    programs: MockPrograms,
    claude: MockProvider,
    notifier: MockNotifier,
}

impl Mocks {
    fn rebases<'a>(&'a self, state_dir: &'a StateDir) -> Rebases<'a> {
        Rebases {
            state_dir,
            git: &self.git,
            host: &self.host,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            notifier: &self.notifier,
        }
    }
}

#[test]
fn every_button_stands_only_where_its_press_works() {
    let dir = std::env::temp_dir().join(format!("prw-cards-presses-{}", std::process::id()));
    let _owned = TempFolder(dir.clone());
    let state_dir = setup_state_dir(&dir);
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);

    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_default_branch()
        .returning(|_| "main".into());
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks
        .git
        .expect_head()
        .returning(|_| Ok(HEAD.parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "fedcba9876".parse().ok());
    mocks.git.expect_count().returning(|_, _, _| Ok(1));

    mocks
        .host
        .expect_login()
        .returning(|_| Ok("me".parse().unwrap()));
    mocks
        .host
        .expect_merged_into()
        .returning(|_, _| Ok(Vec::new()));
    mocks
        .host
        .expect_rerun_failed()
        .returning(|_, _| Wrote::Done(String::new()));

    let rebases = mocks.rebases(&state_dir);
    let pr_key: PrKey = KEY.parse().unwrap();
    let header = crate::pageheader::PageHeader::calm();
    let mut mismatches = Vec::new();

    for &state in Pr::ALL {
        for mask in 0..16u8 {
            let case = Case { state, mask };
            let pic = case.picture();
            let c = card(state, "", pic.clone());
            let shown = crate::owncard::OwnCard::from_card(crate::owncard::OwnCardBuild {
                card: &c,
                host: "github.com",
                repo: "acme/orders",
                last_read: None,
                steps: Vec::new(),
                auto_merge: false,
                by_itself: false,
            });
            let ready = Ready::new(&c).json();
            let behind_kind = if case.conflicts() {
                "conflict"
            } else {
                "behind"
            };
            let behind_body = BehindBody::of(&shown, &header, NOW).build(behind_kind);
            let behind_opens = match &behind_body {
                Some(
                    prw_answers::foldopens::FoldOpens::Conflict(body)
                    | prw_answers::foldopens::FoldOpens::Behind(body),
                ) => Some(body.as_ref()),
                _ => None,
            };

            let show_solve = behind_opens
                .and_then(|body| body.solve.as_ref())
                .is_some_and(|solve| solve.state == prw_answers::foldopens::FoldStep::Button);
            let show_rebase = behind_opens
                .and_then(|body| body.now.as_ref())
                .is_some_and(|now| now.state == prw_answers::foldopens::FoldStep::Button);
            let show_rebase_all = BehindBody::all_behind(std::slice::from_ref(&shown), &header)
                .iter()
                .any(|k| k == KEY);
            let show_rerun_req = CheckBody::of(&shown, KEY, NOW)
                .build("check:test")
                .is_some_and(|check| check.rerun.state == prw_answers::foldopens::FoldStep::Button);
            let show_rerun_opt = CheckBody::of(&shown, KEY, NOW)
                .build("check:lint")
                .is_some_and(|check| check.rerun.state == prw_answers::foldopens::FoldStep::Button);

            let act_rebase = ready_act(&ready, behind_kind).as_deref() == Some("Rebase now");
            let act_rerun = ready_act(&ready, "failing").as_deref() == Some("Re-run");

            let mut conn = store::open(Path::new(":memory:")).unwrap();
            seed_db(&state_dir, &mut conn, &reg, &case, &pic);

            let (press_rebase, rebase_body) = {
                let mut ctx = make_ctx(&state_dir, &mut conn, &reg);
                let lane = DirectCtx::on(&mut ctx);
                Pressed::press_in(&lane, Ok(rebases), &[KEY], true)
            };
            let (press_solve, solve_msg) = {
                let mut ctx = make_ctx(&state_dir, &mut conn, &reg);
                let lane = DirectCtx::on(&mut ctx);
                ConflictJob::press_in(&lane, Ok(rebases), &pr_key)
            };
            let (press_rerun_req, rerun_req_msg) = {
                let mut ctx = make_ctx(&state_dir, &mut conn, &reg);
                rerun_pressed(&mut ctx, &pr_key, "test", &mocks.host)
            };
            let (press_rerun_opt, rerun_opt_msg) = {
                let mut ctx = make_ctx(&state_dir, &mut conn, &reg);
                rerun_pressed(&mut ctx, &pr_key, "lint", &mocks.host)
            };

            let tag = case.tag();
            if show_solve != press_solve {
                mismatches.push(format!(
                    "{tag} button=solve shown={show_solve} press={press_solve} said={solve_msg}"
                ));
            }
            if show_rebase != press_rebase {
                mismatches.push(format!(
                    "{tag} button=rebase_now shown={show_rebase} press={press_rebase} said={}",
                    rebase_body["message"]
                ));
            }
            if show_rebase_all != press_rebase {
                mismatches.push(format!(
                    "{tag} button=rebase_all shown={show_rebase_all} press={press_rebase} said={}",
                    rebase_body["message"]
                ));
            }
            if act_rebase != press_rebase {
                mismatches.push(format!(
                    "{tag} button=ready_rebase act={act_rebase} press={press_rebase} said={}",
                    rebase_body["message"]
                ));
            }
            if show_rerun_req != press_rerun_req {
                mismatches.push(format!(
                    "{tag} button=rerun_req shown={show_rerun_req} press={press_rerun_req} said={rerun_req_msg}"
                ));
            }
            if act_rerun != press_rerun_req {
                mismatches.push(format!(
                    "{tag} button=ready_rerun act={act_rerun} press={press_rerun_req} said={rerun_req_msg}"
                ));
            }
            if show_rerun_opt != press_rerun_opt {
                mismatches.push(format!(
                    "{tag} button=rerun_opt shown={show_rerun_opt} press={press_rerun_opt} said={rerun_opt_msg}"
                ));
            }
        }
    }

    assert!(
        mismatches.is_empty(),
        "{} mismatches (first 20):\n{}",
        mismatches.len(),
        mismatches
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
