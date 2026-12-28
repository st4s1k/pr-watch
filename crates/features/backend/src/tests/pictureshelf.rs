use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::config::Settings;
use prw_core::githost::MockGitHost;
use prw_core::notifier::SilentNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_reviews::ReviewParts;
use prw_store::keep::Keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use serde_json::json;

struct RoundBox {
    path: PathBuf,
    state_dir: StateDir,
    conn: store::Db,
}

impl RoundBox {
    fn new(name: &str) -> Self {
        let path = fresh_dir(&format!("prw-shelf-{name}"));
        let state_dir = StateDir::new(&path);
        std::fs::write(
            state_dir.config(),
            json!({
                "me": "me",
                "max_review_workers": 0,
                "repos": [{"name": "orders", "repo": "acme/orders"}]
            })
            .to_string(),
        )
        .unwrap();
        let conn = store::open(&state_dir.db()).unwrap();
        Self {
            path,
            state_dir,
            conn,
        }
    }
}

impl Drop for RoundBox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(crate) struct RoundMocks {
    pub(crate) host: MockGitHost,
    sessions: MockSessions,
    provider: MockProvider,
    programs: MockPrograms,
    notifier: SilentNotifier,
}

impl RoundMocks {
    pub(crate) fn new() -> Self {
        let mut host = MockGitHost::new();
        host.expect_login().returning(|_| Ok("me".parse().unwrap()));
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        sessions.expect_start().returning(|_, _, _, _| Ok(()));
        sessions
            .expect_info()
            .returning(|_| Ok(json!({"attached": false})));
        sessions.expect_screen().returning(|_| Ok(json!({})));
        Self {
            host,
            sessions,
            provider: MockProvider::new(),
            programs: MockPrograms::new(),
            notifier: SilentNotifier,
        }
    }

    pub(crate) fn review_parts<'a>(&'a self, state_dir: &'a StateDir) -> ReviewParts<'a> {
        ReviewParts {
            state_dir,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.provider,
            notifier: &self.notifier,
            host: None,
            git: None,
            board: Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved),
            resolve_login: false,
            include_mine: true,
        }
    }
}

#[test]
fn round_over_three_open_prs_parses_each_picture_once() {
    let mut sb = RoundBox::new("three-open");
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_reviews::register(&mut reg);
    let settings = Settings::of(&sb.state_dir);

    for number in 1..=3 {
        let key = format!("orders#{number}");
        let pic = Picture {
            key: key.clone(),
            mine: true,
            head: format!("aaaa00{number}").parse().ok(),
            branch: format!("feat-{number}"),
            base: "main".into(),
            main: "main".into(),
            ..Picture::default()
        };
        Keep::on(&sb.conn)
            .put_picture(PR, &key, 1_000_000, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        PullRequest::first_seen(
            &mut Ctx::new(&mut sb.conn, &reg, &sb.state_dir, &settings),
            &key,
            PrEvent::SeenOpen,
            Pr::InReview,
        )
        .unwrap();
    }

    let mocks = RoundMocks::new();

    let mut ctx = Ctx::new(&mut sb.conn, &reg, &sb.state_dir, &settings);
    let mut found = Vec::new();
    {
        let mut round = ctx.round(&[], &[], &mut found);
        prw_fix::Held::mark(&mut round, None);
        prw_cards::DeployRead::run(&mut round, Some(&mocks.host), Some(&mocks.host));
        let parts = mocks.review_parts(&sb.state_dir);
        prw_reviews::Act::run(&mut round, &parts);
    }

    assert_eq!(ctx.pictures.parses(), 3);
}

#[test]
fn round_over_three_open_prs_builds_each_look_once() {
    let mut sb = RoundBox::new("three-open-builds");
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_reviews::register(&mut reg);
    let settings = Settings::of(&sb.state_dir);

    let mut found = Vec::new();
    for number in 1..=3 {
        let key = format!("orders#{number}");
        let head = format!("aaaa00{number}");
        let pic = Picture {
            key: key.clone(),
            mine: true,
            head: head.parse().ok(),
            branch: format!("feat-{number}"),
            base: "main".into(),
            main: "main".into(),
            ..Picture::default()
        };
        Keep::on(&sb.conn)
            .put_picture(PR, &key, 1_000_000, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        prw_pr::engine::PrivateHead::set(&sb.conn, &key, &head).unwrap();
        PullRequest::first_seen(
            &mut Ctx::new(&mut sb.conn, &reg, &sb.state_dir, &settings),
            &key,
            PrEvent::SeenOpen,
            Pr::WaitsForApproval,
        )
        .unwrap();
        found.push(pic);
    }

    let mocks = RoundMocks::new();

    let run_round = |conn: &mut store::Db, found: &mut Vec<Picture>| -> usize {
        let mut ctx = Ctx::new(conn, &reg, &sb.state_dir, &settings);
        let _ = prw_pr::pictures::Pictures::of(found)
            .apply(&mut ctx)
            .unwrap();
        let _ = prw_cards::Card::all_in_with(ctx.conn, &reg, &sb.state_dir, &ctx.pictures).unwrap();
        {
            let mut round = ctx.round(&[], &[], found);
            prw_fix::Held::mark(&mut round, None);
            prw_cards::DeployRead::run(&mut round, Some(&mocks.host), Some(&mocks.host));
            let parts = mocks.review_parts(&sb.state_dir);
            prw_reviews::Act::run(&mut round, &parts);
            let _ = prw_reviews::Act::queued(&Ctx::of(&mut round));
        }
        ctx.pictures.builds()
    };

    let _ = run_round(&mut sb.conn, &mut found);
    let _ = run_round(&mut sb.conn, &mut found);
    let builds = run_round(&mut sb.conn, &mut found);
    assert_eq!(
        builds, 3,
        "expected 3 Look::build calls for 3 PRs in a steady round, got {builds}"
    );
}

#[test]
fn a_deploy_read_keeps_the_chips_of_your_shown_merged_pr_only() {
    let mut sb = RoundBox::new("deploys-kept");
    std::fs::write(
        sb.state_dir.config(),
        json!({
            "me": "me",
            "max_review_workers": 0,
            "repos": [{
                "name": "orders",
                "repo": "acme/orders",
                "host": "github.com",
                "environments": [{
                    "name": "dev",
                    "repo": "acme/deploys",
                    "file": "orders/dev.yaml",
                    "pattern": r"tag: (\S+)"
                }]
            }]
        })
        .to_string(),
    )
    .unwrap();
    let now = 1_800_000_000;
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    for (key, mine, author, merge) in [
        ("orders#1", true, "me", "abc1231"),
        ("orders#2", false, "sam", "abc1232"),
    ] {
        let pic = Picture {
            key: key.into(),
            mine,
            author: author.into(),
            merged: true,
            merged_by: author.into(),
            merge_commit: merge.parse().ok(),
            ..Picture::default()
        };
        let mut ctx = Ctx::at(&mut sb.conn, &reg, &sb.state_dir, now);
        Keep::on(ctx.conn)
            .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        PullRequest::first_seen(&mut ctx, key, PrEvent::SeenOpen, Pr::InReview).unwrap();
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::Merged, prw_core::table::Who::Check, "merged")
            .unwrap();
    }

    let mut mocks = RoundMocks::new();
    mocks
        .host
        .expect_file_since()
        .returning(|_, _, _, _| Ok((Some("e1".into()), "image:\n  tag: v9\n".into())));
    mocks.host.expect_behind().times(1).returning(|_, _, _, _| {
        Ok(prw_core::githost::Compared {
            behind: 0,
            base: "abcdef1".parse().unwrap(),
        })
    });
    let mocks = std::sync::Arc::new(mocks);
    reg.add_step(prw_store::check::Place::Cards, move |round| {
        prw_cards::DeployRead::run(round, Some(&mocks.host), Some(&mocks.host));
    });
    {
        let mut ctx = Ctx::at(&mut sb.conn, &reg, &sb.state_dir, now + 60);
        let mut found = Vec::new();
        ctx.round(&[], &[], &mut found)
            .run(prw_store::check::Place::Cards);
    }

    let kept = prw_store::memory::Memory::on(&sb.conn)
        .get("deploys")
        .unwrap()
        .unwrap();
    let kept: serde_json::Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(
        kept,
        json!({
            "files": {
                r"github.com acme/deploys orders/dev.yaml tag: (\S+)":
                    {"etag": "e1", "revision": "v9", "why": ""}
            },
            "prs": {
                "orders#1": [{"name": "dev", "state": "yes", "why": "", "revision": "v9"}]
            }
        })
    );
}
