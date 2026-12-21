use std::fs;
use std::sync::Arc;

use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::applock::AppLock;
use prw_store::keep::Keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::clock;
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::json;

use super::{Sent, SliceStore};
use crate::cards::tests::{EnvGuard, FakeParts};
use crate::cards::CardRoutes;
use crate::historyroutes::HistoryRoutes;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const NOW: &str = "2026-12-20T12:00:00Z";

#[derive(Clone)]
struct World {
    dir: std::path::PathBuf,
    state_dir: StateDir,
}

impl World {
    fn build(name: &str) -> World {
        let dir =
            std::env::temp_dir().join(format!("prw-slice-asks-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let state_dir = StateDir::new(&dir);
        fs::write(
            state_dir.config(),
            json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        World { dir, state_dir }
    }

    fn seed(&self) {
        let now = clock::parse(NOW).unwrap();
        let mut conn = store::open(&self.state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        let prs = [
            ("orders#1", true, false),
            ("orders#2", true, true),
            ("orders#3", false, true),
            ("orders#4", false, false),
        ];
        for (key, mine, merged) in prs {
            let pic = Picture {
                key: key.into(),
                mine,
                merged,
                author: if mine { "me" } else { "sam" }.into(),
                merged_by: if merged { "sam".into() } else { String::new() },
                ..Picture::default()
            };
            Keep::on(&conn)
                .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
                .unwrap();
            let mut ctx = Ctx {
                conn: &mut conn,
                state_dir: &self.state_dir,
                reg: &reg,
                now,
                settings: prw_core::config::Settings::of(&self.state_dir),
                auto_work: prw_store::check::AutoWork::default(),
                auto_branch: prw_store::check::AutoBranch::default(),
                pictures: prw_pr::pictureshelf::PictureShelf::new(),
            };
            PullRequest::first_seen(&mut ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
            let pr = PullRequest::load(&ctx, key).unwrap();
            pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
            if merged {
                let pr = PullRequest::load(&ctx, key).unwrap();
                pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
                    .unwrap();
            }
        }
        let found = json!({
            "at": {"github.com": "2026-12-20T11:00:00Z"},
            "prs": [
                {"key": "acme/orders#1", "title": "Still open", "day": "2026-12-19"},
                {"key": "acme/orders#9", "title": "Shipped", "day": "2026-12-18"}
            ]
        });
        Keep::on(&conn)
            .serve_put(prw_cards::historyfind::FOUND_KEY, &found.to_string())
            .unwrap();
    }

    fn change(&self) {
        let conn = store::open(&self.state_dir.db()).unwrap();
        Keep::on(&conn).serve_put("a-change", "1").unwrap();
    }

    async fn runtime(&self, parts: &Arc<dyn BackendParts>) -> Arc<AppRuntime> {
        let lock = AppLock::acquire(&self.state_dir, false).unwrap().unwrap();
        AppRuntime::start_idle(self.state_dir.clone(), Arc::clone(parts), lock)
            .await
            .unwrap()
    }

    async fn end(self, runtime: Arc<AppRuntime>) {
        runtime.shutdown("test").await;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_merged_lists_from_the_slice_equal_the_merged_lists_from_the_database() {
    let world = World::build("merged");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        for repo in [None, Some("orders"), Some("elsewhere")] {
            let from_db = CardRoutes::merged_typed(&sd, &rt.registry, &*asked, None, repo).unwrap();
            SliceStore::update(&rt.slices, &Sent::read(&rt));
            let missing = StateDir::new(sd.join("no-database-here"));
            let from_slice =
                CardRoutes::merged_typed(&missing, &rt.registry, &*asked, Some(&rt), repo).unwrap();
            assert_eq!(from_slice, from_db, "repo {repo:?}");
        }
        let all = CardRoutes::merged_typed(&sd, &rt.registry, &*asked, None, None).unwrap();
        assert_eq!(all.mine.map(|list| list.rows.len()), Some(1));
        assert_eq!(all.prs.map(|list| list.rows.len()), Some(1));
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_history_from_the_slice_keys_equals_the_history_from_the_database() {
    let world = World::build("history");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        let from_db =
            HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, None, false).unwrap();
        let slices = Sent::read(&rt);
        assert_eq!(slices.mine_keys, Some(vec!["orders#1".to_string()]));
        SliceStore::update(&rt.slices, &slices);
        let from_slice =
            HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, Some(&rt), false).unwrap();
        assert_eq!(from_slice, from_db);
        assert_eq!(from_db.count, 1);
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_database_change_builds_the_state_once_for_the_page_and_the_window_asks() {
    let world = World::build("builds");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    let builds = tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        SliceStore::update(&rt.slices, &Sent::read(&rt));
        here.change();
        Loads::reset();
        SliceStore::update(&rt.slices, &Sent::read(&rt));
        CardRoutes::merged_typed(&sd, &rt.registry, &*asked, Some(&rt), None).unwrap();
        HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, Some(&rt), false).unwrap();
        Loads::count(Load::State)
    })
    .await
    .unwrap();
    assert_eq!(builds, 1);
    world.end(runtime).await;
}
