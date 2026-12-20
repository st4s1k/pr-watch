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
use prw_types::statedir::StateDir;
use serde_json::json;

struct RoundBox {
    path: PathBuf,
    state_dir: StateDir,
    conn: store::Db,
}

impl RoundBox {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("prw-shelf-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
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

    let mut host = MockGitHost::new();
    host.expect_login().returning(|_| Ok("me".parse().unwrap()));
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions.expect_start().returning(|_, _, _, _| Ok(()));
    let provider = MockProvider::new();
    let programs = MockPrograms::new();
    let notifier = SilentNotifier;

    let mut ctx = Ctx::new(&mut sb.conn, &reg, &sb.state_dir, &settings);
    let mut found = Vec::new();
    {
        let mut round = ctx.round(&[], &[], &mut found);
        prw_fix::Held::mark(&mut round, None);
        prw_cards::DeployRead::run(&mut round, Some(&host), Some(&host));
        let parts = ReviewParts {
            state_dir: &sb.state_dir,
            sessions: &sessions,
            programs: &programs,
            claude: &provider,
            notifier: &notifier,
            host: None,
            git: None,
            board: None,
            resolve_login: false,
            include_mine: true,
        };
        prw_reviews::Act::run(&mut round, &parts);
    }

    assert_eq!(ctx.pictures.parses(), 3);
}
