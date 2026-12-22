use std::fs;
use std::io::Write as _;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use prw_answers::myprs::MyPrs;
use prw_answers::queue::QueueAnswer;
use prw_answers::reviews::Reviews;
use prw_answers::slices::{Slices, TimelineEntry};
use prw_cards::cover::Cover;
use prw_cards::mineband::MineBand;
use prw_cards::panel::{Bands, Panel};
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::applock::AppLock;
use prw_store::check::Place;
use prw_store::keep::Keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::claim::{Claim, Holder};
use prw_types::clock;
use prw_types::computer::Computer;
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::{Sent, SliceStore};
use crate::cards::tests::{EnvGuard, FakeParts};
use crate::cards::CardRoutes;
use crate::errorslice::ErrorSlice;
use crate::lookpress::LookPress;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;
use prw_types::fresh_dir;

const SITE: &str = "https://jira.example";
const NOW: i64 = 1_800_000_000;

#[derive(Clone, Copy)]
struct Size {
    prs: usize,
    tickets: usize,
    sessions: usize,
}

impl Size {
    const SMALL: Size = Size {
        prs: 60,
        tickets: 180,
        sessions: 500,
    };

    fn times(self, by: usize) -> Size {
        Size {
            prs: self.prs * by,
            tickets: self.tickets * by,
            sessions: self.sessions * by,
        }
    }
}

struct World {
    dir: std::path::PathBuf,
    state_dir: StateDir,
}

impl World {
    fn build(name: &str, size: Size) -> World {
        std::env::set_var("PRW_NOW", "2027-01-15T08:00:00Z");
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let dir = std::env::temp_dir().join(format!("prw-loads-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("changelog")).unwrap();
        let state_dir = StateDir::new(&dir);
        let mut config = fs::File::create(state_dir.config()).unwrap();
        config
            .write_all(
                json!({"repos": [{"repo": "acme/harbor", "name": "harbor"}]})
                    .to_string()
                    .as_bytes(),
            )
            .unwrap();
        config
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000))
            .unwrap();
        let world = World { dir, state_dir };
        world.write_changelog();
        world.seed(size);
        world
    }

    fn write_changelog(&self) {
        let versions = ["v1.0.3", "v1.0.2", "v1.0.1"];
        let index: String =
            std::iter::once("## Unreleased\n\n### Fixed\n- Something.\n".to_string())
                .chain(
                    versions
                        .iter()
                        .map(|version| format!("- [{version}](changelog/{version}.md)\n")),
                )
                .collect();
        fs::write(self.dir.join("CHANGELOG.md"), index).unwrap();
        for version in versions {
            fs::write(
                self.dir.join("changelog").join(format!("{version}.md")),
                format!("## {version}\n\n### Fixed\n- A fix in {version}.\n"),
            )
            .unwrap();
        }
    }

    fn answered(self, threads: usize) -> World {
        let key = "harbor#0";
        let conn = store::open(&self.state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        let keep = Keep::on(&conn);
        let mut pic: Picture =
            serde_json::from_str(&keep.picture(PR, key).unwrap().unwrap()).unwrap();
        for number in 1..=threads {
            let thread = format!("t{number}");
            pic.threads.push(prw_pr::picture::Thread {
                id: thread.clone(),
                ..prw_pr::picture::Thread::default()
            });
            keep.note_put("said", &format!("{key}/{thread}"), "fixed: done")
                .unwrap();
            prw_store::keep::Replies::on(&conn)
                .put(&reg, key, &thread, "Done.", NOW)
                .unwrap();
        }
        keep.put_picture(PR, key, NOW, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        drop(conn);
        self
    }

    fn with_review_runs(self, runs: usize) -> World {
        let conn = store::open(&self.state_dir.db()).unwrap();
        let facts = "x".repeat(4096);
        for number in 0..runs {
            Keep::on(&conn)
                .note_put(
                    prw_store::keep::REVIEW_RUN,
                    &format!("harbor#1@{number}"),
                    &facts,
                )
                .unwrap();
        }
        drop(conn);
        self
    }

    fn moved(self, times: usize) -> World {
        let conn = store::open(&self.state_dir.db()).unwrap();
        conn.write(|tx| {
            for number in 0..times {
                tx.exec(
                    "INSERT INTO moves (tbl, key, event, frm, \"to\", \"by\", at, why, version)
                     VALUES (?1, 'harbor#1', 'seen_draft', '', 'draft', 'app', ?2, '', ?3)",
                    prw_store::store::params![
                        PR,
                        NOW + i64::try_from(number).unwrap(),
                        3 + i64::try_from(number).unwrap()
                    ],
                )?;
            }
            Ok::<(), store::SqlError>(())
        })
        .unwrap();
        self
    }

    fn ticket(number: usize) -> String {
        format!("PRJ-{number}")
    }

    fn rows(tickets: usize) -> Vec<Value> {
        (1..=tickets)
            .map(|number| {
                let mut row = json!({
                    "key": Self::ticket(number),
                    "title": format!("Ticket {number}"),
                    "url": format!("{SITE}/browse/{}", Self::ticket(number)),
                    "status": "In Progress",
                    "category": "indeterminate",
                    "mine": true,
                    "subtask": false
                });
                let parent = match number % 3 {
                    2 => Some(number - 1),
                    0 => Some(number - 2),
                    _ => None,
                };
                if let Some(parent) = parent {
                    row["subtask"] = json!(true);
                    row["parent"] = json!({"key": Self::ticket(parent), "title": "Story"});
                }
                row
            })
            .collect()
    }

    fn seed(&self, size: Size) {
        prw_store::power::Power::of(&self.state_dir)
            .set(false)
            .unwrap();
        let mut conn = store::open(&self.state_dir.db()).unwrap();
        let mut reg = Registry::default();
        prw_pr::register(&mut reg);
        prw_tickets::register(&mut reg);
        prw_store::claimed::Claims(&conn)
            .keep_read(Arc::new(json!({
                "site": SITE,
                "at": "2026-12-10T10:00:00Z",
                "me": "Dev",
                "rows": Self::rows(size.tickets),
                "family": [],
                "sprints": false,
                "points": false
            })))
            .unwrap();
        for number in (1..=size.tickets).filter(|number| number % 3 == 1) {
            let key = Self::ticket(number);
            if number % 6 == 1 {
                prw_store::door::Call {
                    tbl: "step",
                    key: &key,
                    event: prw_tickets::event::StepEvent::Read.as_str(),
                    by: "app",
                    version: None,
                    why: None,
                    job_kind: None,
                }
                .send(&mut conn, &reg, NOW)
                .unwrap();
            }
            if number % 9 == 1 {
                let claim = Claim {
                    holder: Holder::Terminal,
                    at: "2026-12-01T10:00:00Z".into(),
                };
                Keep::on(&conn)
                    .note_put(prw_store::claimed::NOTE, &key, &claim.note().to_string())
                    .unwrap();
            }
        }
        for number in 0..size.prs {
            let key = format!("harbor#{number}");
            let mine = number % 2 == 0;
            let own_ticket = 3 * (number / 2) + 1 + usize::from(number / 2 % 3 == 1);
            let pic = Picture {
                key: key.clone(),
                mine,
                author: if mine { "me" } else { "sam" }.into(),
                ticket: mine
                    .then(|| Self::ticket(own_ticket).parse().unwrap())
                    .filter(|_| own_ticket <= size.tickets),
                ..Picture::default()
            };
            Keep::on(&conn)
                .put_picture(PR, &key, NOW, &serde_json::to_string(&pic).unwrap())
                .unwrap();
            let mut ctx = Ctx::at(&mut conn, &reg, &self.state_dir, NOW);
            PullRequest::first_seen(&mut ctx, &key, PrEvent::SeenDraft, Pr::Draft).unwrap();
            let pr = PullRequest::load(&ctx, &key).unwrap();
            pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
        }
        let kinds = [
            Kind::Plan,
            Kind::Build,
            Kind::Local,
            Kind::Review,
            Kind::Conflict,
            Kind::Fix,
            Kind::Chat,
            Kind::Plan,
        ];
        conn.write(|tx| {
            for number in 0..size.sessions {
                let kind = kinds[number % kinds.len()];
                let (key, pr) = if kind.on_ticket() {
                    (Self::ticket(number % size.tickets + 1), String::new())
                } else {
                    (String::new(), format!("harbor#{}", number % size.prs))
                };
                let state = if number % 7 == 0 { "working" } else { "ended" };
                tx.exec(
                    "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass)
                     VALUES (?1, ?2, ?3, ?4, '', ?1, '', ?5, ?6, '', ?5, '')",
                    prw_store::store::params![
                        format!("s-{number}"),
                        kind,
                        key,
                        pr,
                        1_000 + i64::try_from(number / 3).unwrap(),
                        state
                    ],
                )?;
            }
            Ok::<(), store::SqlError>(())
        })
        .unwrap();
    }
}

async fn counts_of_reads(name: &str, size: Size, reads: usize) -> Vec<[usize; Load::ALL.len()]> {
    let world = World::build(name, size);
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let lock = AppLock::acquire(&world.state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::signed_in_at(SITE));
    let runtime = AppRuntime::start(world.state_dir.clone(), parts, lock, None, None)
        .await
        .unwrap();
    let reading = Arc::clone(&runtime);
    let counted = tokio::task::spawn_blocking(move || {
        (0..reads)
            .map(|_| {
                Loads::reset();
                let slices = Sent::read(&reading).unwrap();
                assert!(slices.panel.is_some());
                Loads::counts()
            })
            .collect()
    })
    .await
    .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&world.dir);
    counted
}

async fn statements_of_a_read(name: &str, size: Size) -> usize {
    statements_of_reading(World::build(name, size)).await
}

async fn statements_of_reading(world: World) -> usize {
    count_of_reading(world, Load::Statements).await
}

async fn count_of_reading(world: World, load: Load) -> usize {
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let lock = AppLock::acquire(&world.state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::signed_in_at(SITE));
    let runtime = AppRuntime::start_idle(world.state_dir.clone(), parts, lock)
        .await
        .unwrap();
    let reading = Arc::clone(&runtime);
    let counted = tokio::task::spawn_blocking(move || {
        Loads::reset();
        let slices = Sent::read(&reading).unwrap();
        assert!(slices.panel.is_some());
        Loads::count(load)
    })
    .await
    .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&world.dir);
    counted
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_runs_as_many_statements_at_ten_times_the_prs() {
    let small = statements_of_a_read("statements-small", Size::SMALL).await;
    let large = statements_of_a_read("statements-large", Size::SMALL.times(10)).await;
    assert_eq!(large, small, "60 PRs: {small}, 600 PRs: {large}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_builds_each_band_once_and_its_panel_is_the_one_built_from_its_state() {
    let world = World::build("bands", Size::SMALL);
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let lock = AppLock::acquire(&world.state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::signed_in_at(SITE));
    let runtime = AppRuntime::start_idle(world.state_dir.clone(), parts, lock)
        .await
        .unwrap();
    let reading = Arc::clone(&runtime);
    tokio::task::spawn_blocking(move || {
        let reviews = ReviewBand::window_calls();
        let mine = MineBand::band_calls();
        let slices = Sent::read(&reading).unwrap();
        let reviews = ReviewBand::window_calls() - reviews;
        let mine = MineBand::band_calls() - mine;
        let said = format!("ReviewBand::window {reviews} times, MineBand::band {mine} times");
        assert_eq!(reviews, 1, "{said}");
        assert_eq!(mine, usize::from(cfg!(feature = "plus")), "{said}");

        let conn = reading.reader().unwrap();
        let (state, update) =
            CardRoutes::state_on_with_update(&reading, &conn, slices.errors.as_ref()).unwrap();
        let state = state.rest;
        let some = |rows: &Value| rows.as_array().is_some_and(|rows| !rows.is_empty());
        assert!(some(&state["myPrs"]));
        assert!(state["repos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|repo| some(&repo["prs"])));
        let panel = slices.panel.unwrap();
        let tile = panel.tiles.iter().find(|tile| tile.id == "mine");
        assert_eq!(
            tile.is_some_and(|tile| tile.count > 0),
            cfg!(feature = "plus")
        );
        assert_eq!(
            panel,
            Panel::of_typed(&state, &update, clock::now(), cfg!(feature = "plus"))
        );
    })
    .await
    .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&world.dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_runs_as_many_statements_for_five_answered_threads_of_a_pr_as_for_one() {
    let one = statements_of_reading(World::build("answered-one", Size::SMALL).answered(1)).await;
    let five = statements_of_reading(World::build("answered-five", Size::SMALL).answered(5)).await;
    assert_eq!(
        five, one,
        "1 answered thread: {one}, 5 answered threads: {five}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_loads_no_note_of_the_kept_review_runs() {
    let few = World::build("runs-none", Size::SMALL);
    let few = count_of_reading(few, Load::ShelvedNote).await;
    let many = World::build("runs-many", Size::SMALL).with_review_runs(1_000);
    let many = count_of_reading(many, Load::ShelvedNote).await;
    assert!(few > 0);
    assert_eq!(many, few, "no kept run: {few}, 1,000 kept runs: {many}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_builds_as_many_move_rows_after_two_thousand_more_moves() {
    let few = World::build("moves-few", Size::SMALL);
    let few = count_of_reading(few, Load::MoveRows).await;
    let many = World::build("moves-many", Size::SMALL).moved(2_000);
    let many = count_of_reading(many, Load::MoveRows).await;
    assert_eq!(many, few, "no more moves: {few}, 2,000 more: {many}");
}

fn statements_of_a_deploy_read(name: &str, size: Size) -> usize {
    let world = World::build(name, size);
    let mut conn = store::open(&world.state_dir.db()).unwrap();
    let mocks = Arc::new(crate::pictureshelf::RoundMocks::new());
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);
    reg.add_step(Place::Cards, move |round| {
        prw_cards::DeployRead::run(round, Some(&mocks.host), Some(&mocks.host));
    });
    let statements = {
        let mut ctx = Ctx::at(&mut conn, &reg, &world.state_dir, NOW);
        let mut found = Vec::new();
        let mut round = ctx.round(&[], &[], &mut found);
        Loads::reset();
        round.run(Place::Cards);
        Loads::count(Load::Statements)
    };
    drop(conn);
    let _ = fs::remove_dir_all(&world.dir);
    statements
}

#[test]
fn a_deploy_read_runs_as_many_statements_at_ten_times_the_prs() {
    let small = statements_of_a_deploy_read("deploy-small", Size::SMALL);
    let large = statements_of_a_deploy_read("deploy-large", Size::SMALL.times(10));
    assert_eq!(large, small, "60 PRs: {small}, 600 PRs: {large}");
}

fn statements_of_a_steady_round(name: &str, size: Size) -> usize {
    let world = World::build(name, size);
    let mut conn = store::open(&world.state_dir.db()).unwrap();
    let mocks = crate::pictureshelf::RoundMocks::new();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    prw_tickets::register(&mut reg);
    prw_sessions::register(&mut reg);
    prw_reviews::register(&mut reg);
    reg.add_step(Place::Cards, |round| prw_fix::Held::mark(round, None));
    reg.add_step(Place::Cards, prw_reviews::Reread::run);
    reg.add_step(Place::Reviews, move |round| {
        let state_dir = round.state_dir;
        prw_reviews::Act::run(round, &mocks.review_parts(state_dir));
    });
    let mut round_statements = || {
        let mut ctx = Ctx::at(&mut conn, &reg, &world.state_dir, NOW);
        let mut found = Vec::new();
        let mut round = ctx.round(&[], &[], &mut found);
        Loads::reset();
        round.run(Place::Cards);
        round.run(Place::Reviews);
        Loads::count(Load::Statements)
    };
    round_statements();
    let steady = round_statements();
    drop(conn);
    let _ = fs::remove_dir_all(&world.dir);
    steady
}

#[test]
fn a_steady_round_runs_at_most_three_statements_more_for_each_pr_more() {
    let large = Size::SMALL.times(10);
    let more_prs = large.prs - Size::SMALL.prs;
    let few = statements_of_a_steady_round("round-small", Size::SMALL);
    let many = statements_of_a_steady_round("round-large", large);
    assert!(many <= few + 3 * more_prs, "60 PRs: {few}, 600 PRs: {many}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_state_built_in_one_read_step_is_the_state_built_read_by_read() {
    let world = World::build("same-state", Size::SMALL);
    let conn = store::open(&world.state_dir.db()).unwrap();
    let keep = Keep::on(&conn);
    keep.note_put(prw_pr::engine::PASS_MARK, "harbor#2", "{}")
        .unwrap();
    keep.note_put("said", "harbor#4/t1", "your call: look")
        .unwrap();
    keep.put_switch("harbor#6", "auto_fix", true).unwrap();
    keep.put_names(&[("sam".parse().unwrap(), "Sam Stone".into())], NOW)
        .unwrap();
    keep.put_change("harbor#8", "asked", NOW).unwrap();
    keep.put_item("harbor#10", "harbor#10/f1", "finding")
        .unwrap();
    keep.put_done("harbor#12", "fix-1", "pushed", false, NOW)
        .unwrap();
    drop(conn);
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let lock = AppLock::acquire(&world.state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::signed_in_at(SITE));
    let runtime = AppRuntime::start_idle(world.state_dir.clone(), parts, lock)
        .await
        .unwrap();
    let reading = Arc::clone(&runtime);
    let (stepped, one_by_one) = tokio::task::spawn_blocking(move || {
        let conn = reading.reader().unwrap();
        let build = || {
            prw_cards::Status::of(&reading.state_dir, &conn, &reading.registry)
                .json(NOW, reading.parts.host(), &|_| Vec::new())
                .unwrap()
        };
        let stepped = conn.read_step(build);
        (stepped, build())
    })
    .await
    .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&world.dir);
    assert_eq!(stepped, one_by_one);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_page_read_opens_no_changelog_file() {
    let counts = counts_of_reads("again", Size::SMALL, 2).await;
    assert_eq!(counts[1][Load::Changelog as usize], 0, "{counts:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_reads_the_config_at_most_twice_and_not_again() {
    for (name, size) in [
        ("config-small", Size::SMALL),
        ("config-large", Size::SMALL.times(4)),
    ] {
        let counts = counts_of_reads(name, size, 2).await;
        let first = counts[0][Load::Config as usize];
        let second = counts[1][Load::Config as usize];
        assert!(
            first <= 2,
            "{name}: first={first} second={second} {counts:?}"
        );
        assert_eq!(
            second, 0,
            "{name}: first={first} second={second} {counts:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_builds_no_session_sheet() {
    let counts = counts_of_reads("no-sheet", Size::SMALL, 1).await;
    assert_eq!(counts[0][Load::SessionSheet as usize], 0, "{counts:?}");
}

#[test]
fn a_status_answer_counts_the_sessions_and_reads_every_record_no_more_often_than_a_page_read() {
    for (name, size) in [
        ("status-small", Size::SMALL),
        ("status-large", Size::SMALL.times(10)),
    ] {
        let world = World::build(name, size);
        let mut registry = Registry::default();
        prw_pr::register(&mut registry);
        prw_tickets::register(&mut registry);
        let parts = FakeParts::signed_in_at(SITE);

        Loads::reset();
        CardRoutes::read_state(&world.state_dir, &registry, &parts, None).unwrap();
        let page = Loads::count(Load::Sessions);
        Loads::reset();
        let status = CardRoutes::status_typed(&world.state_dir, &registry, &parts, None).unwrap();
        let answer = Loads::count(Load::Sessions);
        let sheets = Loads::count(Load::SessionSheet);
        let _ = fs::remove_dir_all(&world.dir);

        assert_eq!(status["sessions"], json!({"live": 0, "rogue": 0}));
        assert_eq!((page, answer, sheets), (3, 3, 0), "{name}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_reads_the_errors_once_and_the_look_once() {
    let counts = counts_of_reads("errors-look", Size::SMALL, 1).await;
    let errors = counts[0][Load::Errors as usize];
    let look = counts[0][Load::Look as usize];
    assert_eq!((errors, look), (1, 1), "errors {errors}, look {look}");
}

#[test]
fn decode_slice_logs_malformed_json_instead_of_swallowing_it() {
    let dir = fresh_dir("prw-slice-log");
    let state_dir = StateDir::new(&dir);
    let decoded: Option<prw_answers::myprs::MyPrs> =
        crate::slices::Sent::decode_slice(&state_dir, "my_prs", json!("bad"));
    let log = fs::read_to_string(state_dir.log(prw_core::log::ACTIONS)).unwrap_or_default();
    let _ = fs::remove_dir_all(&dir);
    assert!(decoded.is_none());
    assert!(
        log.contains("slice my_prs decode failed:"),
        "expected actions log entry, got: {log:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[allow(clippy::disallowed_methods)]
async fn a_read_whose_state_cannot_be_built_fails_with_the_reason_and_keeps_the_errors_and_the_look(
) {
    let world = World::build("broken-state", Size::SMALL);
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let lock = AppLock::acquire(&world.state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::signed_in_at(SITE));
    let runtime = AppRuntime::start_idle(world.state_dir.clone(), parts, lock)
        .await
        .unwrap();
    rusqlite::Connection::open(world.state_dir.db())
        .unwrap()
        .execute("DROP TABLE sessions", [])
        .unwrap();
    let reading = Arc::clone(&runtime);
    let answer = tokio::task::spawn_blocking(move || Sent::read(&reading))
        .await
        .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&world.dir);
    let failed = answer.expect_err("a read with no sessions table");
    assert!(
        failed.why.contains("no such table: sessions"),
        "{}",
        failed.why
    );
    assert!(failed.found.errors.is_some());
    assert!(failed.found.ui.is_some());
    assert_eq!(failed.found.my_prs, None);
}

#[derive(Clone, Copy)]
struct TimingSample {
    wall_ms: f64,
    cpu_ms: Option<f64>,
}

struct DecodeInput {
    my_prs: Value,
    review_band: Value,
    timeline: Value,
}

struct SizeTiming {
    rows: Vec<(&'static str, TimingSample)>,
    counts: [usize; Load::ALL.len()],
}

fn time_once<T>(f: impl FnOnce() -> T) -> (TimingSample, T) {
    let began = clock::begin();
    let cpu_began = Computer::thread_cpu();
    let out = f();
    let wall_ms = began.elapsed().as_secs_f64() * 1000.0;
    let cpu_ms = Computer::thread_cpu_since(cpu_began).map(|d| d.as_secs_f64() * 1000.0);
    (TimingSample { wall_ms, cpu_ms }, out)
}

fn median_of<T>(runs: usize, mut f: impl FnMut() -> T) -> TimingSample {
    let samples: Vec<TimingSample> = (0..runs).map(|_| time_once(&mut f).0).collect();
    let mut walls: Vec<f64> = samples.iter().map(|s| s.wall_ms).collect();
    walls.sort_by(f64::total_cmp);
    let mut cpus: Vec<f64> = samples.iter().filter_map(|s| s.cpu_ms).collect();
    cpus.sort_by(f64::total_cmp);
    TimingSample {
        wall_ms: walls[walls.len() / 2],
        cpu_ms: (!cpus.is_empty()).then(|| cpus[cpus.len() / 2]),
    }
}

async fn measure_page_read(name: &str, size: Size) -> SizeTiming {
    let world = World::build(name, size);
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let lock = AppLock::acquire(&world.state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::signed_in_at(SITE));
    let runtime = AppRuntime::start_idle(world.state_dir.clone(), parts, lock)
        .await
        .unwrap();
    let reading = Arc::clone(&runtime);
    let measured = tokio::task::spawn_blocking(move || {
        let warm = Sent::read(&reading).unwrap();
        assert!(warm.panel.is_some());

        let whole = median_of(9, || {
            let slices = Sent::read(&reading).unwrap();
            assert!(slices.panel.is_some());
            slices
        });

        let reader = median_of(9, || reading.reader().unwrap());
        let conn = reading.reader().unwrap();
        let now = clock::now();

        let errors_time = median_of(9, || ErrorSlice::of(&conn).read(now));
        let errors = ErrorSlice::of(&conn).read(now);
        let look = median_of(9, || LookPress::look_on_typed(&conn));
        let state_update = median_of(9, || {
            CardRoutes::state_on_with_update(&reading, &conn, errors.as_ref()).unwrap()
        });
        let (state, update) =
            CardRoutes::state_on_with_update(&reading, &conn, errors.as_ref()).unwrap();
        let state = state.rest;
        let my_prs = median_of(9, || {
            CardRoutes::my_prs_from(
                &reading.state_dir,
                &conn,
                reading.parts.board(),
                &state,
                now,
            )
        });
        let my_prs_raw = CardRoutes::my_prs_from(
            &reading.state_dir,
            &conn,
            reading.parts.board(),
            &state,
            now,
        );
        let review_panel = median_of(9, || {
            let review_band = ReviewBand::window(&state, now);
            let bands = Bands {
                reviews: &review_band,
                mine: &my_prs_raw["band"],
            };
            Panel::of_bands(&state, &update, now, cfg!(feature = "plus"), bands)
        });
        let review_band = ReviewBand::window(&state, now);
        let mut decode_inputs: Vec<DecodeInput> = (0..9)
            .map(|_| DecodeInput {
                my_prs: my_prs_raw.clone(),
                review_band: review_band.clone(),
                timeline: state["timeline"].clone(),
            })
            .collect();
        let decodes = median_of(9, || {
            let input = decode_inputs.pop().unwrap();
            let my_prs_s: Option<MyPrs> =
                Sent::decode_slice(&reading.state_dir, "my_prs", input.my_prs);
            let reviews_raw = json!({
                "band": input.review_band,
                "cover": Cover::of(&state, now),
            });
            let reviews_s: Option<Reviews> =
                Sent::decode_slice(&reading.state_dir, "reviews", reviews_raw);
            let queue_s: Option<QueueAnswer> = Sent::decode_slice(
                &reading.state_dir,
                "queue",
                ReviewQueue::window_for(&state, now, cfg!(feature = "plus")),
            );
            let timeline_s: Option<Vec<TimelineEntry>> =
                Sent::decode_slice(&reading.state_dir, "timeline", input.timeline);
            (my_prs_s, reviews_s, queue_s, timeline_s)
        });
        let keys_update = median_of(9, || {
            (
                MineBand::keys(&state),
                prw_updates::Line(&state["update"]).answer_typed(),
            )
        });

        let real = Sent::read(&reading).unwrap();
        assert!(real.panel.is_some());

        let mut first_runs: Vec<(Sent, Arc<arc_swap::ArcSwap<Slices>>, Slices)> = (0..9)
            .map(|_| (Sent::default(), SliceStore::new_store(), real.clone()))
            .collect();
        let diff_first = median_of(9, || {
            let (mut sent, store, next) = first_runs.pop().unwrap();
            if let Some(arc) = sent.diff(next) {
                store.store(arc);
            }
        });

        let mut sent_eq = Sent::default();
        let store_eq = SliceStore::new_store();
        if let Some(arc) = sent_eq.diff(real.clone()) {
            store_eq.store(arc);
        }
        let mut eq_runs: Vec<Slices> = (0..9).map(|_| real.clone()).collect();
        let diff_equal = median_of(9, || {
            let next = eq_runs.pop().unwrap();
            if let Some(arc) = sent_eq.diff(next) {
                store_eq.store(arc);
            }
        });

        let mut changed_runs: Vec<(Sent, Arc<arc_swap::ArcSwap<Slices>>, Slices)> = (0..9)
            .map(|_| {
                let mut sent = Sent::default();
                let store = SliceStore::new_store();
                if let Some(arc) = sent.diff(real.clone()) {
                    store.store(arc);
                }
                let mut changed = real.clone();
                changed.mine_keys = Some(vec!["CHANGED-1".into()]);
                (sent, store, changed)
            })
            .collect();
        let diff_changed = median_of(9, || {
            let (mut sent, store, next) = changed_runs.pop().unwrap();
            if let Some(arc) = sent.diff(next) {
                store.store(arc);
            }
        });

        Loads::reset();
        let counted = Sent::read(&reading).unwrap();
        assert!(counted.panel.is_some());
        let counts = Loads::counts();

        SizeTiming {
            rows: vec![
                ("whole Sent::read", whole),
                ("reader (conn open)", reader),
                ("errors read", errors_time),
                ("look read", look),
                ("state_on_with_update", state_update),
                ("my_prs_from", my_prs),
                ("review_band + panel", review_panel),
                ("four decodes + cover + queue", decodes),
                ("keys + update_line", keys_update),
                ("diff + update (first)", diff_first),
                ("diff + update (unchanged)", diff_equal),
                ("diff + update (one changed)", diff_changed),
            ],
            counts,
        }
    })
    .await
    .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&world.dir);
    measured
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a timing, by hand in a release build: cargo nextest run --release -p prw-backend --run-ignored only -E 'test(a_page_read_timing_at_small_and_ten_times)' --no-capture"]
async fn a_page_read_timing_at_small_and_ten_times() {
    let small = measure_page_read("timing-small", Size::SMALL).await;
    let large = measure_page_read("timing-10x", Size::SMALL.times(10)).await;
    let fmt_opt = |v: Option<f64>| v.map_or_else(|| "n/a".into(), |ms| format!("{ms:.3}"));

    eprintln!(
        "{:<30} {:>10} {:>10} {:>10} {:>10} {:>8}",
        "step", "60 ms", "60 cpu", "600 ms", "600 cpu", "ratio"
    );
    for ((name, s), (_, l)) in small.rows.iter().zip(large.rows.iter()) {
        let ratio = if s.wall_ms > 0.0 {
            l.wall_ms / s.wall_ms
        } else {
            0.0
        };
        eprintln!(
            "{:<30} {:>10.3} {:>10} {:>10.3} {:>10} {:>7.2}x",
            name,
            s.wall_ms,
            fmt_opt(s.cpu_ms),
            l.wall_ms,
            fmt_opt(l.cpu_ms),
            ratio
        );
    }

    let sum_small: f64 = small.rows[1..9].iter().map(|(_, s)| s.wall_ms).sum();
    let sum_large: f64 = large.rows[1..9].iter().map(|(_, s)| s.wall_ms).sum();
    let sum_cpu_small: f64 = small.rows[1..9].iter().filter_map(|(_, s)| s.cpu_ms).sum();
    let sum_cpu_large: f64 = large.rows[1..9].iter().filter_map(|(_, s)| s.cpu_ms).sum();
    eprintln!(
        "parts sum vs whole: 60 PRs = {sum_small:.3} ms (cpu {sum_cpu_small:.3}) vs {:.3} ms (cpu {}); 600 PRs = {sum_large:.3} ms (cpu {sum_cpu_large:.3}) vs {:.3} ms (cpu {})",
        small.rows[0].1.wall_ms,
        fmt_opt(small.rows[0].1.cpu_ms),
        large.rows[0].1.wall_ms,
        fmt_opt(large.rows[0].1.cpu_ms)
    );

    eprintln!("Load::ALL counts (60 PRs / 600 PRs):");
    for (idx, load) in Load::ALL.iter().enumerate() {
        eprintln!(
            "  {:<16} {:>6} / {:>6}",
            format!("{load:?}"),
            small.counts[idx],
            large.counts[idx]
        );
    }
}
