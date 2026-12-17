use std::fs;
use std::sync::Arc;

use prw_core::session::Kind;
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
use prw_types::claim::{Claim, Holder};
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::Sent;
use crate::cards::tests::{EnvGuard, FakeParts};
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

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
        fs::write(
            state_dir.config(),
            json!({"repos": [{"repo": "acme/harbor", "name": "harbor"}]}).to_string(),
        )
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
            .keep_read(&json!({
                "site": SITE,
                "at": "2026-12-10T10:00:00Z",
                "me": "Dev",
                "rows": Self::rows(size.tickets),
                "family": [],
                "sprints": false,
                "points": false
            }))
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
            let mut ctx = Ctx {
                conn: &mut conn,
                state_dir: &self.state_dir,
                reg: &reg,
                now: NOW,
                auto_work: prw_store::check::AutoWork::default(),
                auto_branch: prw_store::check::AutoBranch::default(),
            };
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

async fn counts_of_reads(name: &str, size: Size, reads: usize) -> Vec<[usize; 4]> {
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
                let slices = Sent::read(&reading);
                assert!(slices.iter().any(|(kind, _)| *kind == "status"));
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

async fn counts_at_two_sizes(load: Load) -> (usize, usize) {
    let small = counts_of_reads("small", Size::SMALL, 1).await;
    let large = counts_of_reads("large", Size::SMALL.times(4), 1).await;
    (small[0][load as usize], large[0][load as usize])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_loads_the_sessions_as_often_at_four_times_the_size() {
    let (small, large) = counts_at_two_sizes(Load::Sessions).await;
    assert_eq!(small, large);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_read_lists_the_open_keys_as_often_at_four_times_the_size() {
    let (small, large) = counts_at_two_sizes(Load::OpenKeys).await;
    assert_eq!(small, large);
}

const PAGE: &str = include_str!("loads_page.json");
const BLANKED: [&str; 0] = [];

async fn page_of(name: &str, size: Size) -> String {
    let world = World::build(name, size);
    let _release_dir = EnvGuard::set("PRW_RELEASE_DIR", &world.dir);
    let lock = AppLock::acquire(&world.state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::signed_in_at(SITE));
    let runtime = AppRuntime::start(world.state_dir.clone(), parts, lock, None, None)
        .await
        .unwrap();
    let reading = Arc::clone(&runtime);
    let slices = tokio::task::spawn_blocking(move || Sent::read(&reading))
        .await
        .unwrap();
    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&world.dir);
    let page: std::collections::BTreeMap<&str, Value> = slices.into_iter().collect();
    let mut text = serde_json::to_string_pretty(&page).unwrap();
    for field in BLANKED {
        text = text.replace(field, "");
    }
    text
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_page_of_a_fixed_world_is_the_same_after_the_change() {
    let page = page_of(
        "fixed",
        Size {
            prs: 12,
            tickets: 36,
            sessions: 60,
        },
    )
    .await;
    if std::env::var_os("PRW_WRITE_PAGE").is_some() {
        fs::write(
            concat!(env!("CARGO_MANIFEST_DIR"), "/src/tests/loads_page.json"),
            &page,
        )
        .unwrap();
    }
    assert_eq!(page, PAGE);
}
