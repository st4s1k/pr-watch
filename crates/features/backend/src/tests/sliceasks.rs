use std::fs;
use std::sync::Arc;

use prw_answers::look::Look;
use prw_answers::merged::{MergedFacts, MergedSource};
use prw_answers::myprs::MyPrs;
use prw_answers::panel::PanelAnswer;
use prw_answers::queue::QueueAnswer;
use prw_answers::reviews::{Bands, ReviewBand, Reviews};
use prw_answers::slices::{ErrorsSlice, TimelineEntry};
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

use super::{Sent, Slices};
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

    fn merge_mine(&self, key: &str) {
        let now = clock::parse(NOW).unwrap();
        let mut conn = store::open(&self.state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        let pic = Picture {
            key: key.into(),
            mine: true,
            merged: true,
            author: "me".into(),
            merged_by: "sam".into(),
            ..Picture::default()
        };
        Keep::on(&conn)
            .put_picture(PR, key, now, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        let mut ctx = Ctx::at(&mut conn, &reg, &self.state_dir, now);
        let pr = PullRequest::load(&ctx, key).unwrap();
        pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
            .unwrap();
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
            rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));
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
async fn what_happened_builds_the_state_once_before_and_once_after_a_page_read() {
    let world = World::build("recent-once");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        let ask = prw_answers::recent::RecentAsk::default();

        let before = prw_cards::Card::all_in_calls();
        let cold = CardRoutes::recent_typed(&sd, &rt.registry, &*asked, Some(&rt), &ask).unwrap();
        assert_eq!(prw_cards::Card::all_in_calls() - before, 1);

        here.change();
        let before_read = prw_cards::Card::all_in_calls();
        rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));
        let first = CardRoutes::recent_typed(&sd, &rt.registry, &*asked, Some(&rt), &ask).unwrap();
        let second = CardRoutes::recent_typed(&sd, &rt.registry, &*asked, Some(&rt), &ask).unwrap();
        assert_eq!(prw_cards::Card::all_in_calls() - before_read, 1);
        assert_eq!(first, cold);
        assert_eq!(second, cold);
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_asks_for_the_merged_lists_share_the_one_list_of_the_slice() {
    let world = World::build("merged-shared");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here) = (Arc::clone(&runtime), world.clone());
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        here.seed();
        rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));
        let first = rt.slices.load().merged_source.clone().unwrap();
        let second = rt.slices.load().merged_source.clone().unwrap();
        assert!(Arc::ptr_eq(&first, &second));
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
        rt.slices.store(Arc::new(slices));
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
        rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));
        here.change();
        Loads::reset();
        rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));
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
        rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));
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

fn a_page() -> Slices {
    Slices {
        timeline: Some(vec![TimelineEntry {
            text: "harbor#1: merged".into(),
            ..TimelineEntry::default()
        }]),
        my_prs: Some(MyPrs {
            config_stamp: "a-stamp".into(),
            ..MyPrs::default()
        }),
        reviews: Some(Reviews {
            band: Bands {
                bands: vec![ReviewBand::default()],
                ..Bands::default()
            },
            ..Reviews::default()
        }),
        queue: Some(QueueAnswer::default()),
        panel: Some(PanelAnswer::default()),
        errors: Some(ErrorsSlice::default()),
        ui: Some(Look::default()),
        mentions: None,
        merged_source: Some(Arc::new(MergedSource {
            prs: vec![MergedFacts {
                title: "Paint the harbor wall".into(),
                ..MergedFacts::default()
            }],
            ..MergedSource::default()
        })),
        mine_keys: Some(vec!["harbor#1".into()]),
        update_line: Some(UpdateLine {
            words: "v1.1.0 available".into(),
            ..UpdateLine::default()
        }),
    }
}

fn an_icon(count: usize) -> Slices {
    Slices {
        panel: Some(PanelAnswer {
            count,
            ..PanelAnswer::default()
        }),
        errors: Some(ErrorsSlice::default()),
        ..Slices::default()
    }
}

fn review_bands(slices: &Slices) -> *const ReviewBand {
    slices.reviews.as_ref().unwrap().band.bands.as_ptr()
}

fn merged_title(slices: &Slices) -> *const u8 {
    slices.merged_source.as_ref().unwrap().prs[0].title.as_ptr()
}

#[test]
fn a_page_read_is_moved_to_the_window_not_copied() {
    let page = a_page();
    let (bands, title) = (review_bands(&page), merged_title(&page));
    let shown = Sent::default().diff(page).unwrap();
    assert_eq!(review_bands(&shown), bands);
    assert_eq!(merged_title(&shown), title);
}

#[test]
fn an_icon_read_changes_the_panel_and_keeps_every_other_part_of_the_last_page_read() {
    let mut sent = Sent::default();
    sent.diff(a_page()).unwrap();
    let shown = sent.diff(an_icon(3)).unwrap();
    let expected = Slices {
        panel: an_icon(3).panel,
        ..a_page()
    };
    assert_eq!(*shown, expected);
}

#[test]
fn a_read_that_found_nothing_new_leaves_what_was_sent_as_it_was() {
    let mut sent = Sent::default();
    let shown = sent.diff(a_page()).unwrap();
    assert_eq!(sent.diff(a_page()), None);
    assert_eq!(sent.diff(an_icon(0)), None);
    assert!(Arc::ptr_eq(&sent.0, &shown));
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
        rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));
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
        let mut sent = Sent(Arc::new(first));
        assert_eq!(sent.diff(second), None);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_gives_the_reviews_and_the_queue_without_decode_failures() {
    let world = World::build("reviews-queue-typed");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here) = (Arc::clone(&runtime), world.clone());
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        here.seed();
        let slices = Sent::read(&rt).unwrap();
        let reviews = slices.reviews.expect("reviews slice");
        let queue = slices.queue.expect("queue slice");
        assert!(reviews.row_of("orders#4").is_some(), "{reviews:?}");
        assert!(!queue.queues.is_empty(), "{queue:?}");
        let log =
            fs::read_to_string(here.state_dir.log(prw_core::log::ACTIONS)).unwrap_or_default();
        assert!(!log.contains("decode failed"), "unexpected log: {log:?}");
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_fills_all_of_slices() {
    let world = World::build("all-slices");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here) = (Arc::clone(&runtime), world.clone());
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        here.seed();
        let slices = Sent::read(&rt).unwrap();
        assert!(slices.my_prs.is_some());
        assert!(slices.reviews.is_some());
        assert!(slices.queue.is_some());
        assert!(slices.panel.is_some());
        assert!(slices.errors.is_some());
        assert!(slices.ui.is_some());
        assert!(slices.merged_source.is_some());
        assert!(slices.mine_keys.is_some());
        assert!(slices.update_line.is_some());
        assert!(slices.timeline.is_some());
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn owed_slices_bypass_the_cache_for_merged_recent_and_history() {
    let world = World::build("owed-fresh");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here, asked) = (Arc::clone(&runtime), world.clone(), Arc::clone(&parts));
    tokio::task::spawn_blocking(move || {
        clock::fix(NOW);
        let sd = here.state_dir.clone();
        here.seed();
        rt.slices.store(Arc::new(Sent::read(&rt).unwrap()));

        let ask = prw_answers::recent::RecentAsk::default();
        let missing = StateDir::new(sd.join("no-database-here"));
        let stale_merged =
            CardRoutes::merged_typed(&missing, &rt.registry, &*asked, Some(&rt), None).unwrap();
        let stale_recent =
            CardRoutes::recent_typed(&missing, &rt.registry, &*asked, Some(&rt), &ask).unwrap();
        Loads::reset();
        let stale_history =
            HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, Some(&rt), false).unwrap();
        assert_eq!(Loads::count(Load::State), 0, "clean slice serves history");
        assert_eq!(stale_merged.mine.as_ref().map(|l| l.rows.len()), Some(1));
        assert_eq!(stale_history.count, 1);

        here.merge_mine("orders#1");
        rt.owed.owe();

        let fresh_merged =
            CardRoutes::merged_typed(&sd, &rt.registry, &*asked, Some(&rt), None).unwrap();
        let db_merged = CardRoutes::merged_typed(&sd, &rt.registry, &*asked, None, None).unwrap();
        assert_eq!(fresh_merged, db_merged);
        assert_ne!(fresh_merged, stale_merged);
        assert_eq!(fresh_merged.mine.as_ref().map(|l| l.rows.len()), Some(2));

        let fresh_recent =
            CardRoutes::recent_typed(&sd, &rt.registry, &*asked, Some(&rt), &ask).unwrap();
        let db_recent = CardRoutes::recent_typed(&sd, &rt.registry, &*asked, None, &ask).unwrap();
        assert_eq!(fresh_recent, db_recent);
        assert_ne!(fresh_recent, stale_recent);

        let fresh_history =
            HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, Some(&rt), false).unwrap();
        let db_history =
            HistoryRoutes::history_typed(&sd, &rt.registry, &*asked, None, false).unwrap();
        assert_eq!(fresh_history, db_history);
        assert_ne!(fresh_history, stale_history);
        assert_eq!(fresh_history.count, 2);

        let my_prs = CardRoutes::my_prs_typed(&sd, &rt.registry, &*asked, Some(&rt)).unwrap();
        assert!(my_prs.band.card("orders#1").is_none());
    })
    .await
    .unwrap();
    world.end(runtime).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slack_mentions_reads_live_after_mark_read() {
    let world = World::build("slack-live-mentions");
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    fs::write(
        world.state_dir.config(),
        json!({
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "slack": {"on": true, "channels": ["build"], "interval": 300}
        })
        .to_string(),
    )
    .unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = world.runtime(&parts).await;
    let (rt, here) = (Arc::clone(&runtime), world.clone());
    tokio::task::spawn_blocking(move || {
        let conn = store::open(&here.state_dir.db()).unwrap();
        let cursor = prw_slack::kept::Cursor {
            channel: "C0LIVE1".into(),
            name: "build".into(),
            kind: "public".into(),
            ts: String::new(),
            read_at: 1_766_300_000,
        };
        prw_slack::kept::Kept::on(&conn)
            .save_batch(
                &cursor,
                &[prw_core::slack::Message {
                    channel: "C0LIVE1".into(),
                    ts: "1766300010.000000".into(),
                    thread: String::new(),
                    user: "U0TEST2".into(),
                    text: "ping <@U0ME>".into(),
                    replies: 0,
                    link: "https://example.slack.com/archives/C0LIVE1/p1766300010000000".into(),
                }],
                "U0ME",
                false,
                1_766_300_000,
            )
            .unwrap();
        drop(conn);

        let before = crate::accountspress::AccountRoutes::slack_mentions_typed(&rt).unwrap();
        assert_eq!(before.unread, 1);

        crate::accountspress::AccountRoutes::slack_mark_read_typed(
            &rt,
            "C0LIVE1",
            "1766300010.000000",
        )
        .unwrap();

        let after = crate::accountspress::AccountRoutes::slack_mentions_typed(&rt).unwrap();
        assert_eq!(after.unread, 0);
        assert!(after.items.iter().all(|m| !m.unread));
    })
    .await
    .unwrap();
    world.end(runtime).await;
}
