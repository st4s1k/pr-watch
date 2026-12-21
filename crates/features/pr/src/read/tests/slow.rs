use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::{Keyed, MockGitHost, PrBatch, RepoDocument};
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::clock;
use prw_types::clocks::{Clock, Sleeping};
use prw_types::settings;
use prw_types::statedir::StateDir;
use prw_types::PrNumber;
use serde_json::{json, Value};
use testkit::Whole;

use super::hostgate::{HostGate, Turn};
use super::{Repos, TeamsByHost, LIMIT_SECS};
use crate::engine::{Ctx, PR};
use crate::event::PrEvent;
use crate::pictures::Pictures;
use crate::pr::Pr;
use crate::register;
use crate::request::PullRequest;
use prw_core::table::Who;

struct TestClock {
    now: i64,
    base: Instant,
    threads: Mutex<Vec<(Instant, std::thread::ThreadId, u64)>>,
}

impl TestClock {
    fn new(now: i64) -> Self {
        Self {
            now,
            base: clock::begin(),
            threads: Mutex::new(Vec::new()),
        }
    }

    fn set_current_ms(&self, ms: u64) {
        let tid = std::thread::current().id();
        let mut guard = self.threads.lock().unwrap();
        if let Some(entry) = guard.iter_mut().rev().find(|(_, id, _)| *id == tid) {
            entry.2 = ms;
        }
    }

    fn max_ms(&self) -> u64 {
        self.threads
            .lock()
            .unwrap()
            .iter()
            .map(|(_, _, ms)| *ms)
            .max()
            .unwrap_or(0)
    }
}

impl Clock for TestClock {
    fn now(&self) -> i64 {
        self.now
    }

    fn begin(&self) -> Instant {
        let mut guard = self.threads.lock().unwrap();
        let offset = u64::try_from(guard.len()).unwrap_or(0);
        let t = self.base + Duration::from_nanos(offset);
        guard.push((t, std::thread::current().id(), 0));
        t
    }

    fn elapsed(&self, since: Instant) -> f64 {
        let guard = self.threads.lock().unwrap();
        guard
            .iter()
            .find(|(inst, _, _)| *inst == since)
            .map_or(0.0, |(_, _, ms)| Duration::from_millis(*ms).as_secs_f64())
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        Box::pin(std::future::ready(()))
    }
}

fn repo(name: &str, slug: &str) -> settings::Repo {
    settings::Repo {
        repo: slug.parse().unwrap(),
        name: name.parse().unwrap(),
        host: String::new(),
        me: Some("me".parse().unwrap()),
        folder: String::new(),
    }
}

fn pr_node(number: u64, title: &str, closed: bool) -> Value {
    let mut node = Whole::pr();
    node["number"] = json!(number);
    node["title"] = json!(title);
    node["closed"] = json!(closed);
    node
}

fn batch_of(nodes: &[Value]) -> PrBatch {
    PrBatch {
        main: "main".into(),
        main_sha: None,
        prs: nodes
            .iter()
            .map(|node| Keyed {
                key: PrNumber::new(node["number"].as_u64().unwrap()),
                result: Ok(Some(RemotePr::read(node).expect("a whole node"))),
            })
            .collect(),
    }
}

fn sandbox(name: &str) -> (std::path::PathBuf, StateDir, store::Db, Registry) {
    let dir = std::env::temp_dir().join(format!("prw-slow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    let conn = store::open(&state_dir.db()).unwrap();
    let mut reg = Registry::default();
    register(&mut reg);
    (dir, state_dir, conn, reg)
}

fn cache_teams(conn: &store::Db, now: i64) {
    keep::Keep::on(conn)
        .note_put(
            "github_teams",
            "github.com",
            &json!({"at": now, "teams": []}).to_string(),
        )
        .unwrap();
}

#[test]
fn real_limit_is_eight_seconds() {
    assert_eq!(LIMIT_SECS, 8);
}

#[test]
fn slow_repo_keeps_its_cards_in_unread_and_fast_repo_updates() {
    let (dir, state_dir, mut conn, reg) = sandbox("keeps");
    let repos = [repo("slow", "acme/slow"), repo("fast", "acme/fast")];

    let mut host1 = MockGitHost::new();
    host1.expect_my_teams().returning(|_| Ok(Vec::new()));
    host1.expect_check_runs().returning(|_, _| Ok(Vec::new()));
    host1.expect_repo_document().returning(|repo, _, _, _| {
        let (n, title) = if repo.name.as_str() == "slow" {
            (1, "Slow initial")
        } else {
            (2, "Fast initial")
        };
        Ok(RepoDocument {
            open: vec![PrNumber::new(n)],
            batch: batch_of(&[pr_node(n, title, false)]),
            branches: vec![format!("feat/{}", repo.name)],
            ..Default::default()
        })
    });
    host1
        .expect_prs()
        .returning(|_, _, _| Ok(PrBatch::default()));

    let clock1 = TestClock::new(1_800_000_000);
    {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 1_800_000_000,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        let mut read1 = Repos::read_with_clock(
            &mut ctx,
            &state_dir,
            &repos,
            Some(&host1),
            &[],
            Some(&clock1),
        )
        .unwrap();
        read1.finish(&mut ctx, &repos);
        Pictures::of(&read1.found)
            .apply_beside(&mut ctx, &HashSet::new())
            .unwrap();
    }

    let kept_before = keep::Keep::on(&conn)
        .picture(PR, "slow#1")
        .unwrap()
        .expect("round 1 slow picture");

    let clock2 = Arc::new(TestClock::new(1_800_000_060));
    let clock2_a = Arc::clone(&clock2);
    let clock2_probe = Arc::clone(&clock2);
    let mut host2 = MockGitHost::new();
    host2.expect_unreachable().returning(|_| false);
    host2.expect_my_teams().returning(|_| Ok(Vec::new()));
    host2.expect_check_runs().returning(|_, _| Ok(Vec::new()));
    host2
        .expect_repo_probe()
        .returning(move |repo, _, _, left| {
            if repo.name.as_str() == "fast" {
                Ok(prw_core::githost::RepoProbe {
                    main: "main".into(),
                    open: vec![PrNumber::new(2)],
                    ..Default::default()
                })
            } else {
                let waited = left.min(Duration::from_secs(20));
                clock2_probe.set_current_ms(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX));
                Err(HostError::TimedOut)
            }
        });
    host2
        .expect_repo_document()
        .returning(move |repo, _, _, left| {
            if repo.name.as_str() == "fast" {
                return Ok(RepoDocument {
                    open: vec![PrNumber::new(2)],
                    batch: batch_of(&[pr_node(2, "Fast updated", false)]),
                    branches: vec!["feat/fast-2".into()],
                    ..Default::default()
                });
            }
            let waited = left.min(Duration::from_secs(20));
            clock2_a.set_current_ms(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX));
            Err(HostError::TimedOut)
        });
    host2
        .expect_prs()
        .returning(|_, _, _| Ok(PrBatch::default()));

    let mut read2 = {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 1_800_000_060,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        let mut read = Repos::read_with_clock(
            &mut ctx,
            &state_dir,
            &repos,
            Some(&host2),
            &[],
            Some(clock2.as_ref()),
        )
        .unwrap();
        read.finish(&mut ctx, &repos);
        Pictures::of(&read.found)
            .apply_beside(&mut ctx, &HashSet::new())
            .unwrap();
        read
    };

    assert_eq!(clock2.max_ms(), 8_000);
    assert!(read2.failed.is_empty(), "{:?}", read2.failed);
    assert_eq!(read2.slow.len(), 1);
    assert_eq!(read2.slow[0].0, "slow");
    assert!(read2
        .unread
        .iter()
        .any(|(r, n, _)| r == "slow" && n.get() == 1));
    assert!(read2.unread_repos().iter().any(|r| r.repo == "slow"));
    let slow_timed = read2.timed.iter().find(|r| r.name == "slow").unwrap();
    assert!(slow_timed.error.is_none());
    assert!(slow_timed.skipped.is_some());
    assert!(keep::Keep::on(&conn)
        .note_get(keep::READ_FAILING, "slow")
        .unwrap()
        .is_none());
    let kept_after = keep::Keep::on(&conn)
        .picture(PR, "slow#1")
        .unwrap()
        .expect("round 2 slow picture");
    assert_eq!(kept_after, kept_before);
    let fast_after = keep::Keep::on(&conn)
        .picture(PR, "fast#2")
        .unwrap()
        .unwrap();
    assert!(fast_after.contains("Fast updated"), "{fast_after}");

    read2.found.clear();
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn late_answer_past_limit_writes_nothing_and_closed_pr_moves_on_next_good_read() {
    let (dir, state_dir, mut conn, reg) = sandbox("late");
    let repos = [repo("slow", "acme/slow")];

    let mut host1 = MockGitHost::new();
    host1.expect_my_teams().returning(|_| Ok(Vec::new()));
    host1.expect_check_runs().returning(|_, _| Ok(Vec::new()));
    host1.expect_repo_document().returning(|_, _, _, _| {
        Ok(RepoDocument {
            open: vec![PrNumber::new(1)],
            batch: batch_of(&[pr_node(1, "Round 1", false)]),
            branches: Vec::new(),
            ..Default::default()
        })
    });
    host1
        .expect_prs()
        .returning(|_, _, _| Ok(PrBatch::default()));

    let clock1 = TestClock::new(1_800_000_000);
    {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 1_800_000_000,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        let mut read1 = Repos::read_with_clock(
            &mut ctx,
            &state_dir,
            &repos,
            Some(&host1),
            &[],
            Some(&clock1),
        )
        .unwrap();
        read1.finish(&mut ctx, &repos);
        Pictures::of(&read1.found)
            .apply_beside(&mut ctx, &HashSet::new())
            .unwrap();
    }
    let before = keep::Keep::on(&conn)
        .picture(PR, "slow#1")
        .unwrap()
        .unwrap();

    let clock2 = Arc::new(TestClock::new(1_800_000_060));
    let clock2_set = Arc::clone(&clock2);
    let mut late_host = MockGitHost::new();
    late_host.expect_unreachable().returning(|_| false);
    late_host.expect_my_teams().returning(|_| Ok(Vec::new()));
    late_host
        .expect_check_runs()
        .returning(|_, _| Ok(Vec::new()));
    late_host.expect_repo_probe().returning(|_, _, _, _| {
        Ok(prw_core::githost::RepoProbe {
            main: "main".into(),
            open: vec![PrNumber::new(1)],
            ..Default::default()
        })
    });
    late_host
        .expect_repo_document()
        .returning(move |_, _, _, _| {
            clock2_set.set_current_ms(20_000);
            Ok(RepoDocument {
                open: vec![PrNumber::new(1)],
                batch: batch_of(&[pr_node(1, "Late stale write", true)]),
                branches: vec!["feat/late".into()],
                ..Default::default()
            })
        });

    {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 1_800_000_060,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        let mut read2 = Repos::read_with_clock(
            &mut ctx,
            &state_dir,
            &repos,
            Some(&late_host),
            &[],
            Some(clock2.as_ref()),
        )
        .unwrap();
        assert!(read2.slow.is_empty(), "{:?}", read2.slow);
        assert!(read2
            .unread
            .iter()
            .any(|(r, n, _)| r == "slow" && n.get() == 1));
        assert!(read2.found.iter().all(|picture| !picture.closed));
        read2.finish(&mut ctx, &repos);
        Pictures::of(&read2.found)
            .apply_beside(&mut ctx, &HashSet::new())
            .unwrap();
    }
    assert_eq!(
        keep::Keep::on(&conn)
            .picture(PR, "slow#1")
            .unwrap()
            .unwrap(),
        before
    );

    let mut host3 = MockGitHost::new();
    host3.expect_my_teams().returning(|_| Ok(Vec::new()));
    host3.expect_check_runs().returning(|_, _| Ok(Vec::new()));
    host3.expect_repo_probe().returning(|_, _, _, _| {
        Ok(prw_core::githost::RepoProbe {
            main: "main".into(),
            open: Vec::new(),
            ..Default::default()
        })
    });
    host3.expect_repo_document().returning(|_, _, _, _| {
        Ok(RepoDocument {
            open: Vec::new(),
            batch: batch_of(&[pr_node(1, "Closed now", true)]),
            branches: Vec::new(),
            ..Default::default()
        })
    });
    let clock3 = TestClock::new(1_800_000_120);
    {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 1_800_000_120,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        let mut read3 = Repos::read_with_clock(
            &mut ctx,
            &state_dir,
            &repos,
            Some(&host3),
            &[],
            Some(&clock3),
        )
        .unwrap();
        read3.finish(&mut ctx, &repos);
        Pictures::of(&read3.found)
            .apply_beside(&mut ctx, &HashSet::new())
            .unwrap();
    }
    let after = keep::Keep::on(&conn)
        .picture(PR, "slow#1")
        .unwrap()
        .unwrap();
    assert!(after.contains("\"closed\":true"), "{after}");

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn three_repos_on_dead_host_make_one_failed_call_for_the_host() {
    let (dir, state_dir, mut conn, reg) = sandbox("dead-host");
    let repos = [
        repo("a", "acme/a"),
        repo("b", "acme/b"),
        repo("c", "acme/c"),
    ];
    let team_calls = Arc::new(AtomicUsize::new(0));
    let doc_calls = Arc::new(AtomicUsize::new(0));
    let team_calls_ref = Arc::clone(&team_calls);
    let doc_calls_ref = Arc::clone(&doc_calls);

    let mut host = MockGitHost::new();
    host.expect_unreachable().returning(|_| true);
    host.expect_my_teams().returning(move |_| {
        team_calls_ref.fetch_add(1, Ordering::SeqCst);
        Err(HostError::Unreached {
            reach: Reach::Offline,
            why: "error connecting to github.com: refused".into(),
        })
    });
    host.expect_repo_document().returning(move |_, _, _, _| {
        doc_calls_ref.fetch_add(1, Ordering::SeqCst);
        unreachable!("offline host must skip repo reads")
    });

    let read = {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 1_800_000_000,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap()
    };

    assert_eq!(team_calls.load(Ordering::SeqCst), 1);
    assert_eq!(doc_calls.load(Ordering::SeqCst), 0);
    assert_eq!(read.skipped.len(), 3);
    assert_eq!(read.slow, Vec::new());

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slow_repo_is_excluded_from_branches_even_on_late_answer() {
    let (dir, state_dir, mut conn, reg) = sandbox("branches");
    let repos = [repo("slow", "acme/slow"), repo("fast", "acme/fast")];

    let clock = Arc::new(TestClock::new(1_800_000_000));
    let clock_a = Arc::clone(&clock);
    let mut host = MockGitHost::new();
    host.expect_unreachable().returning(|_| false);
    host.expect_my_teams().returning(|_| Ok(Vec::new()));
    host.expect_repo_document().returning(move |repo, _, _, _| {
        if repo.name.as_str() == "slow" {
            clock_a.set_current_ms(20_000);
            return Ok(RepoDocument {
                open: Vec::new(),
                batch: PrBatch::default(),
                branches: vec!["feat/slow-late".into()],
                ..Default::default()
            });
        }
        Ok(RepoDocument {
            open: Vec::new(),
            batch: PrBatch::default(),
            branches: vec!["feat/fast".into()],
            ..Default::default()
        })
    });

    let read = {
        let mut ctx = Ctx {
            conn: &mut conn,
            state_dir: &state_dir,
            reg: &reg,
            now: 1_800_000_000,
            settings: prw_core::config::Settings::of(&state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        };
        Repos::read_with_clock(
            &mut ctx,
            &state_dir,
            &repos,
            Some(&host),
            &[],
            Some(clock.as_ref()),
        )
        .unwrap()
    };

    assert!(!read.branches.contains_key("slow"), "{:?}", read.branches);
    assert_eq!(
        read.branches.get("fast").map(Vec::as_slice),
        Some(&["feat/fast".to_string()][..])
    );

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cached_teams_and_many_known_prs_on_dead_host_end_the_check_in_one_limit() {
    let (dir, state_dir, mut conn, reg) = sandbox("cached-dead-host");
    let repos = [
        repo("a", "acme/a"),
        repo("b", "acme/b"),
        repo("c", "acme/c"),
        repo("d", "acme/d"),
        repo("e", "acme/e"),
        repo("f", "acme/f"),
        repo("g", "acme/g"),
        repo("h", "acme/h"),
        repo("i", "acme/i"),
        repo("j", "acme/j"),
        repo("k", "acme/k"),
        repo("l", "acme/l"),
        repo("m", "acme/m"),
        repo("n", "acme/n"),
    ];
    let now = 1_800_000_000;
    cache_teams(&conn, now);
    {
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
        for number in 1..=60 {
            let key = format!("a#{number}");
            PullRequest::first_seen(&mut ctx, &key, PrEvent::SeenDraft, Pr::Draft).unwrap();
            let pr = PullRequest::load(&ctx, &key).unwrap();
            pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
        }
    }

    let team_calls = Arc::new(AtomicUsize::new(0));
    let doc_calls = Arc::new(AtomicUsize::new(0));
    let prs_calls = Arc::new(AtomicUsize::new(0));
    let team_ref = Arc::clone(&team_calls);
    let doc_ref = Arc::clone(&doc_calls);
    let prs_ref = Arc::clone(&prs_calls);

    let mut host = MockGitHost::new();
    host.expect_unreachable().returning(|_| true);
    host.expect_my_teams().returning(move |_| {
        team_ref.fetch_add(1, Ordering::SeqCst);
        Ok(Vec::new())
    });
    host.expect_repo_document().returning(move |_, _, _, _| {
        doc_ref.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(100));
        Err(HostError::Unreached {
            reach: Reach::Offline,
            why: "error connecting to github.com: refused".into(),
        })
    });
    host.expect_prs().returning(move |_, _, _| {
        prs_ref.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(20));
        Err(HostError::Unreached {
            reach: Reach::Offline,
            why: "error connecting to github.com: refused".into(),
        })
    });

    let read = {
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
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap()
    };

    assert_eq!(team_calls.load(Ordering::SeqCst), 0);
    assert_eq!(doc_calls.load(Ordering::SeqCst), 12);
    assert!(prs_calls.load(Ordering::SeqCst) <= 2);
    assert_eq!(read.skipped.len(), 14);
    assert_eq!(read.slow, Vec::new());

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cached_teams_make_the_host_start_with_no_probe() {
    let (dir, _state_dir, conn, _reg) = sandbox("cached-gate");
    let repos = [repo("a", "acme/a"), repo("b", "acme/b")];
    let now = 1_800_000_000;
    cache_teams(&conn, now);
    let mut host = MockGitHost::new();
    host.expect_my_teams().never();

    let TeamsByHost {
        teams,
        alive,
        offline,
    } = Repos::teams_by_host(&conn, &host, &repos, now);
    let gate = HostGate::new(alive, offline);

    assert_eq!(teams.get(""), Some(&Some(Vec::new())));
    assert!(matches!(gate.enter(""), Turn::Go));

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_host_that_gave_no_teams_is_probed_by_one_repo_first() {
    let (dir, _state_dir, conn, _reg) = sandbox("probe-gate");
    let repos = [repo("a", "acme/a"), repo("b", "acme/b")];
    let mut host = MockGitHost::new();
    host.expect_my_teams()
        .returning(|_| Err(HostError::Said("teams not answered".into())));

    let TeamsByHost {
        teams,
        alive,
        offline,
    } = Repos::teams_by_host(&conn, &host, &repos, 1_800_000_000);
    let gate = HostGate::new(alive, offline);

    assert_eq!(teams.get(""), Some(&None));
    assert!(matches!(gate.enter(""), Turn::Probe(_)));

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}
