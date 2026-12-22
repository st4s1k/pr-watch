use std::fs;
use std::sync::Arc;

use prw_answers::updateline::{Show, UpdateLine};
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

use super::{Sent, SliceStore, Slices};
use crate::cards::tests::{EnvGuard, FakeParts};
use crate::cards::CardRoutes;
use crate::historyroutes::HistoryRoutes;
use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::runtime::AppRuntime;
use crate::updatepress::UpdatePress;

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
            let mut ctx = Ctx::at(&mut conn, &reg, &self.state_dir, now);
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

    fn release_with_an_update(&self) -> std::path::PathBuf {
        let release = self.dir.join("release");
        fs::create_dir_all(&release).unwrap();
        fs::write(release.join("VERSION"), "v1.0.0\n").unwrap();
        fs::write(release.join("UPSTREAM"), "github.com/acme/pr-watch\n").unwrap();
        let kept = json!({
            "checkedAt": "2026-12-20T11:00:00Z",
            "releases": [{
                "version": "v1.1.0",
                "date": "2026-12-19",
                "notes": "- **Added** A new list.",
                "url": "https://github.com/acme/pr-watch/releases/tag/v1.1.0",
                "archive": "https://github.com/acme/pr-watch/releases/download/v1.1.0/app.zip",
                "sha": "0123abcd"
            }]
        });
        let conn = store::open(&self.state_dir.db()).unwrap();
        Keep::on(&conn)
            .serve_put("update", &kept.to_string())
            .unwrap();
        release
    }

    fn report(&self, source: &str, severity: &str) {
        let report = prw_errors::Report {
            quiet: true,
            ..prw_errors::Report::new(source, severity, &format!("{source} failed"))
        };
        report.send(&self.state_dir).unwrap();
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
            SliceStore::update(&rt.slices, &Sent::read(&rt).unwrap());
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
        let slices = Sent::read(&rt).unwrap();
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

fn open_history_wakes(rt: &AppRuntime, sd: &StateDir, parts: &dyn BackendParts) -> usize {
    let _ = rt.woken();
    HistoryRoutes::history_typed(sd, &rt.registry, parts, Some(rt), true).unwrap();
    usize::from(rt.woken())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_open_history_with_nothing_to_write_leaves_the_page_reader_asleep() {
    let world = World::build("history-asleep");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    let wakes = tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, Some(&rt), true).unwrap();
        (0..3)
            .map(|_| open_history_wakes(&rt, &sd, &*asked))
            .sum::<usize>()
    })
    .await
    .unwrap();
    assert_eq!(wakes, 0);
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_open_history_that_links_a_new_pr_writes_quietly_and_wakes_no_page_read() {
    let world = World::build("history-wakes");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    let (wakes, linked) = tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        let wakes = open_history_wakes(&rt, &sd, &*asked);
        let conn = store::open(&sd.db()).unwrap();
        let linked: Vec<String> = prw_cards::prlinks::PrLinks(&conn)
            .all()
            .unwrap()
            .into_iter()
            .map(|link| link.pr)
            .collect();
        (wakes, linked)
    })
    .await
    .unwrap();
    assert_eq!(wakes, 0);
    assert_eq!(linked, vec!["acme/orders#1", "acme/orders#9"]);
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
        SliceStore::update(&rt.slices, &Sent::read(&rt).unwrap());
        here.change();
        Loads::reset();
        SliceStore::update(&rt.slices, &Sent::read(&rt).unwrap());
        CardRoutes::merged_typed(&sd, &rt.registry, &*asked, Some(&rt), None).unwrap();
        HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, Some(&rt), false).unwrap();
        Loads::count(Load::State)
    })
    .await
    .unwrap();
    assert_eq!(builds, 1);
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_update_line_from_the_slice_equals_the_update_line_from_the_database() {
    let world = World::build("update-line");
    let release = world.release_with_an_update();
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &release);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        let from_db = UpdatePress::line_typed(&sd, &*asked, None).unwrap();
        assert_eq!(from_db.show, Show::Button);
        assert_eq!(from_db.words, "v1.1.0 available");
        SliceStore::update(&rt.slices, &Sent::read(&rt).unwrap());
        let missing = StateDir::new(sd.join("no-database-here"));
        let from_slice = UpdatePress::line_typed(&missing, &*asked, Some(&rt)).unwrap();
        assert_eq!(from_slice, from_db);
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn before_any_page_read_the_update_line_is_read_from_the_database() {
    let world = World::build("update-line-first");
    let release = world.release_with_an_update();
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &release);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        assert_eq!(rt.slices.load().update_line, None);
        let from_db = UpdatePress::line_typed(&sd, &*asked, None).unwrap();
        let asked_with_runtime = UpdatePress::line_typed(&sd, &*asked, Some(&rt)).unwrap();
        assert_eq!(asked_with_runtime, from_db);
        assert_eq!(asked_with_runtime.show, Show::Button);
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[test]
fn an_icon_read_keeps_the_update_line_of_the_last_page_read() {
    let line = UpdateLine {
        show: Show::Button,
        words: "v1.1.0 available".into(),
        ..UpdateLine::default()
    };
    let page = Slices {
        update_line: Some(line.clone()),
        ..Slices::default()
    };
    let icon = Slices::default();
    assert_eq!(page.merged(&icon).update_line, Some(line.clone()));
    let newer = UpdateLine {
        words: "v1.2.0 available".into(),
        ..line
    };
    let next = Slices {
        update_line: Some(newer.clone()),
        ..Slices::default()
    };
    assert_eq!(page.merged(&next).update_line, Some(newer));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_errors_summary_from_the_slice_equals_the_errors_summary_from_the_database() {
    let world = World::build("errors-summary");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here) = (Arc::clone(&runtime), world.clone());
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.report("loop", "warning");
        here.report("reviews", "critical");
        let from_db = Reports::errors_typed(&sd).unwrap().answer.summary;
        assert_eq!(from_db.open, 2);
        assert_eq!(from_db.worst.as_deref(), Some("critical"));
        assert_eq!(Reports::summary_typed(&sd, None).unwrap(), from_db);
        assert_eq!(
            Reports::summary_typed(&sd, Some(&rt)).unwrap(),
            from_db,
            "no slice yet: the database"
        );
        SliceStore::update(&rt.slices, &Sent::read(&rt).unwrap());
        let missing = StateDir::new(sd.join("no-database-here"));
        let from_slice = Reports::summary_typed(&missing, Some(&rt)).unwrap();
        assert_eq!(from_slice, from_db);
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_no_loaded_slice_carries_is_no_diff() {
    let world = World::build("unloaded-change");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here) = (Arc::clone(&runtime), world.clone());
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        here.seed();
        let first = Sent::read(&rt).unwrap();
        fs::write(
            here.state_dir.config(),
            json!({
                "repos": [{"repo": "acme/orders", "name": "orders"}],
                "title": "Team watch"
            })
            .to_string(),
        )
        .unwrap();
        let second = Sent::read(&rt).unwrap();
        assert_eq!(first.my_prs, second.my_prs);
        assert_eq!(first.reviews, second.reviews);
        assert_eq!(first.queue, second.queue);
        assert_eq!(first.panel, second.panel);
        assert_eq!(first.ui, second.ui);
        assert_eq!(first.timeline, second.timeline);
        assert_eq!(first.merged_source, second.merged_source);
        assert_eq!(first.mine_keys, second.mine_keys);
        assert_eq!(first.errors, second.errors);
        assert_eq!(first.update_line, second.update_line);
        assert!(first.my_prs.is_some(), "the read built the page");
        let mut sent = Sent(first);
        assert!(!sent.diff(&second));
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_config_that_does_not_parse_shows_its_problem_in_the_panel_slice() {
    let world = World::build("config-problem");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here) = (Arc::clone(&runtime), world.clone());
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        here.seed();
        let good = Sent::read(&rt).unwrap().panel.expect("a panel");
        assert_eq!(good.banner, None);
        fs::write(here.state_dir.config(), "{\"repos\": [").unwrap();
        let bad = Sent::read(&rt).unwrap().panel.expect("a panel");
        let banner = bad.banner.expect("a banner");
        assert!(
            banner.text.starts_with("config.json does not parse"),
            "{banner:?}"
        );
    })
    .await
    .unwrap();
    world.end(runtime).await;
}
