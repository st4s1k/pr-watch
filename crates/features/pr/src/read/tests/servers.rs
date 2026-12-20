use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use prw_core::githost::{MockGitHost, PrBatch, RepoDocument};
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::settings;
use prw_types::statedir::StateDir;

use crate::engine::Ctx;
use crate::read::{Repos, Servers};

fn sandbox(name: &str) -> (std::path::PathBuf, StateDir, store::Db, Registry) {
    let dir = std::env::temp_dir().join(format!("prw-servers-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    crate::register(&mut reg);
    (dir, state_dir, conn, reg)
}

fn repo(name: &str, slug: &str, host: &str) -> settings::Repo {
    settings::Repo {
        repo: slug.parse().unwrap(),
        name: name.parse().unwrap(),
        host: host.into(),
        me: None,
        folder: String::new(),
    }
}

fn empty_doc() -> RepoDocument {
    RepoDocument {
        open: Vec::new(),
        branches: Vec::new(),
        main_runs: prw_core::githost::MainRuns::default(),
        batch: PrBatch {
            main: "main".into(),
            main_sha: None,
            prs: Vec::new(),
        },
    }
}

#[derive(Clone, Default)]
struct Counts {
    by_host: Arc<Mutex<HashMap<String, usize>>>,
    by_repo: Arc<Mutex<HashMap<String, usize>>>,
}

impl Counts {
    fn bump_host(&self, host: &str) {
        let key = if host.is_empty() { "github.com" } else { host };
        *self
            .by_host
            .lock()
            .unwrap()
            .entry(key.to_string())
            .or_insert(0) += 1;
    }

    fn bump_repo(&self, repo: &settings::Repo) {
        self.bump_host(repo.host_or_default());
        *self
            .by_repo
            .lock()
            .unwrap()
            .entry(repo.name.to_string())
            .or_insert(0) += 1;
    }

    fn host(&self, host: &str) -> usize {
        self.by_host.lock().unwrap().get(host).copied().unwrap_or(0)
    }

    fn repo(&self, repo: &str) -> usize {
        self.by_repo.lock().unwrap().get(repo).copied().unwrap_or(0)
    }
}

fn counting_host(
    counts: &Counts,
    unreachable_fn: impl Fn(&str) -> bool + Send + Sync + 'static,
    doc_fn: impl Fn(&settings::Repo) -> Result<RepoDocument, HostError> + Send + Sync + 'static,
) -> MockGitHost {
    let mut host = MockGitHost::default();
    let c1 = counts.clone();
    host.expect_login().returning(move |h| {
        c1.bump_host(h);
        Ok("me".parse().unwrap())
    });
    let c2 = counts.clone();
    host.expect_unreachable().returning(move |h| {
        c2.bump_host(h);
        unreachable_fn(h)
    });
    let c3 = counts.clone();
    host.expect_my_teams().returning(move |r| {
        c3.bump_host(r.host_or_default());
        Ok(Vec::new())
    });
    let c4 = counts.clone();
    host.expect_repo_document().returning(move |r, _, _, _| {
        c4.bump_repo(r);
        doc_fn(r)
    });
    host
}

#[test]
fn known_gone_server_gets_exactly_one_call_and_healthy_repos_are_read() {
    prw_core::login::LoginCache::clear();
    let (dir, state_dir, mut conn, reg) = sandbox("known-gone");
    let now = 1_800_000_000;
    keep::Keep::on(&conn)
        .note_put(keep::SERVER_GONE, "git.corp.test", &(now - 120).to_string())
        .unwrap();

    let counts = Counts::default();
    let host = counting_host(&counts, |h| h == "git.corp.test", |_| Ok(empty_doc()));
    let raw_repos = vec![
        repo("orders", "acme/orders", "github.com"),
        repo("billing", "acme/billing", "github.com"),
        repo("tools", "corp/tools", "git.corp.test"),
        repo("portal", "corp/portal", "git.corp.test"),
    ];
    let repos = Repos::resolve_logins(&conn, raw_repos, Some(&host), now);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: AutoWork::default(),
        auto_branch: AutoBranch::default(),
        pictures: crate::pictureshelf::PictureShelf::new(),
    };
    let mut read =
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap();
    read.finish(&mut ctx, &repos);

    assert_eq!(counts.host("git.corp.test"), 1);
    assert_eq!(counts.repo("tools"), 0);
    assert_eq!(counts.repo("portal"), 0);
    assert_eq!(counts.repo("orders"), 1);
    assert_eq!(counts.repo("billing"), 1);
    assert_eq!(read.gone_servers, vec!["git.corp.test"]);
    assert_eq!(read.failed, Vec::new());
    assert_eq!(read.stuck, Vec::new());
    assert_eq!(read.skipped.len(), 2);
    let tools_ci = crate::mainred::Main::of("tools").ci(ctx.conn).unwrap();
    assert_eq!(tools_ci["error"], "could not reach git.corp.test");
    assert_eq!(
        Servers::known_gone(ctx.conn, "git.corp.test"),
        Some(now - 120)
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dead_probe_blocked_on_channel_lets_healthy_repos_finish_first() {
    prw_core::login::LoginCache::clear();
    let (dir, state_dir, mut conn, reg) = sandbox("dead-blocked");
    let now = 1_800_000_000;
    keep::Keep::on(&conn)
        .note_put(keep::SERVER_GONE, "git.corp.test", &(now - 120).to_string())
        .unwrap();

    let (healthy_done_tx, healthy_done_rx) = mpsc::sync_channel::<()>(1);
    let probe_released = Arc::new(AtomicBool::new(false));
    let probe_released_doc = Arc::clone(&probe_released);
    let healthy_finished_before_probe = Arc::new(AtomicBool::new(false));
    let healthy_flag = Arc::clone(&healthy_finished_before_probe);
    let rx = Mutex::new(healthy_done_rx);

    let counts = Counts::default();
    let host = counting_host(
        &counts,
        move |h| {
            if h == "git.corp.test" {
                let _ = rx.lock().unwrap().recv_timeout(Duration::from_secs(5));
                probe_released.store(true, Ordering::SeqCst);
                true
            } else {
                false
            }
        },
        move |r| {
            if r.host_or_default() == "github.com" {
                if !probe_released_doc.load(Ordering::SeqCst) {
                    healthy_flag.store(true, Ordering::SeqCst);
                }
                let _ = healthy_done_tx.send(());
            }
            Ok(empty_doc())
        },
    );

    let repos = vec![
        repo("tools", "corp/tools", "git.corp.test"),
        repo("orders", "acme/orders", "github.com"),
    ];
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: AutoWork::default(),
        auto_branch: AutoBranch::default(),
        pictures: crate::pictureshelf::PictureShelf::new(),
    };
    let read =
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap();

    assert!(healthy_finished_before_probe.load(Ordering::SeqCst));
    assert_eq!(read.gone_servers, vec!["git.corp.test"]);
    assert_eq!(counts.repo("orders"), 1);
    assert_eq!(counts.repo("tools"), 0);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn server_that_answers_again_reads_its_repos_in_this_round_and_clears_note() {
    prw_core::login::LoginCache::clear();
    let (dir, state_dir, mut conn, reg) = sandbox("answers-again");
    let now = 1_800_000_000;
    keep::Keep::on(&conn)
        .note_put(keep::SERVER_GONE, "git.corp.test", &(now - 120).to_string())
        .unwrap();

    let counts = Counts::default();
    let host = counting_host(&counts, |_| false, |_| Ok(empty_doc()));
    let raw_repos = vec![
        repo("orders", "acme/orders", "github.com"),
        repo("tools", "corp/tools", "git.corp.test"),
    ];
    let repos = Repos::resolve_logins(&conn, raw_repos, Some(&host), now);
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: AutoWork::default(),
        auto_branch: AutoBranch::default(),
        pictures: crate::pictureshelf::PictureShelf::new(),
    };
    let read =
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap();

    assert_eq!(read.gone_servers, Vec::<String>::new());
    assert_eq!(counts.repo("tools"), 1);
    assert_eq!(counts.repo("orders"), 1);
    assert_eq!(Servers::known_gone(ctx.conn, "git.corp.test"), None);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fresh_drop_stops_unstarted_repos_after_probe_says_gone() {
    prw_core::login::LoginCache::clear();
    let (dir, state_dir, mut conn, reg) = sandbox("fresh-drop");
    let now = 1_800_000_000;
    let probe_calls = Arc::new(AtomicUsize::new(0));
    let probe_ref = Arc::clone(&probe_calls);

    let counts = Counts::default();
    let host = counting_host(
        &counts,
        move |h| {
            if h == "git.corp.test" {
                probe_ref.fetch_add(1, Ordering::SeqCst);
                true
            } else {
                false
            }
        },
        |r| {
            if r.host_or_default() == "git.corp.test" {
                return Err(HostError::TimedOut);
            }
            Ok(empty_doc())
        },
    );

    let mut repos = vec![repo("orders", "acme/orders", "github.com")];
    for idx in 1..=15 {
        repos.push(repo(
            &format!("tools-{idx}"),
            &format!("corp/tools-{idx}"),
            "git.corp.test",
        ));
    }
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: AutoWork::default(),
        auto_branch: AutoBranch::default(),
        pictures: crate::pictureshelf::PictureShelf::new(),
    };
    let read =
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap();

    assert_eq!(probe_calls.load(Ordering::SeqCst), 1);
    assert_eq!(read.gone_servers, vec!["git.corp.test"]);
    assert_eq!(Servers::known_gone(ctx.conn, "git.corp.test"), Some(now));
    assert_eq!(counts.repo("orders"), 1);
    let total_corp_docs: usize = (1..=15)
        .map(|idx| counts.repo(&format!("tools-{idx}")))
        .sum();
    assert!(total_corp_docs < 15, "got {total_corp_docs}");
    assert_eq!(read.failed, Vec::new());
    assert_eq!(read.slow, Vec::new());
    assert_eq!(read.skipped.len(), 15);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_connect_failure_with_another_repo_read_on_same_server_is_not_gone() {
    prw_core::login::LoginCache::clear();
    let (dir, state_dir, mut conn, reg) = sandbox("partial-miss");
    let now = 1_800_000_000;

    let counts = Counts::default();
    let host = counting_host(
        &counts,
        |_| false,
        |r| {
            if r.name.as_str() == "tools-a" {
                return Err(HostError::Unreached {
                    reach: Reach::Offline,
                    why: "could not reach git.corp.test".into(),
                });
            }
            Ok(empty_doc())
        },
    );

    let repos = vec![
        repo("tools-a", "corp/tools-a", "git.corp.test"),
        repo("tools-b", "corp/tools-b", "git.corp.test"),
    ];
    let mut ctx = Ctx {
        conn: &mut conn,
        state_dir: &state_dir,
        reg: &reg,
        now,
        settings: prw_core::config::Settings::of(&state_dir),
        auto_work: AutoWork::default(),
        auto_branch: AutoBranch::default(),
        pictures: crate::pictureshelf::PictureShelf::new(),
    };
    let read =
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap();

    assert_eq!(read.gone_servers, Vec::<String>::new());
    assert_eq!(Servers::known_gone(ctx.conn, "git.corp.test"), None);
    assert_eq!(counts.repo("tools-a"), 1);
    assert_eq!(counts.repo("tools-b"), 1);
    assert_eq!(read.skipped.len(), 1);
    assert_eq!(read.skipped[0].0, "tools-a");

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}
