use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::{Keyed, MockGitHost, PrBatch, RepoDocument, RepoProbe, Unread};
use prw_core::reach::Reach;
use prw_core::HostError;
use prw_store::keep;
use prw_store::loginnote::LoginNote;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::settings;
use prw_types::statedir::StateDir;
use prw_types::{GitLogin, PrNumber};

use crate::engine::Ctx;
use crate::picture::Picture;
use crate::pictures::Pictures;
use crate::read::{Repos, Servers};
use prw_types::fresh_dir;
use serde_json::json;
use testkit::Whole;

fn sandbox(name: &str) -> (std::path::PathBuf, StateDir, store::Db, Registry) {
    let dir = fresh_dir(&format!("prw-servers-{name}"));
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
    counting_host_with_login(
        counts,
        |_| Ok("me".parse().unwrap()),
        unreachable_fn,
        move |repo, _| doc_fn(repo),
    )
}

fn counting_host_with_login(
    counts: &Counts,
    login_fn: impl Fn(&str) -> Result<GitLogin, Unread> + Send + Sync + 'static,
    unreachable_fn: impl Fn(&str) -> bool + Send + Sync + 'static,
    doc_fn: impl Fn(&settings::Repo, &[PrNumber]) -> Result<RepoDocument, HostError>
        + Send
        + Sync
        + 'static,
) -> MockGitHost {
    let mut host = MockGitHost::default();
    let c1 = counts.clone();
    host.expect_login().returning(move |h| {
        c1.bump_host(h);
        login_fn(h)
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
    host.expect_repo_document()
        .returning(move |r, numbers, _, _| {
            c4.bump_repo(r);
            doc_fn(r, numbers)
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
    let repos = Repos::resolve_logins(&conn, raw_repos, Some(&host), now).repos;
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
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
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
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
    let repos = Repos::resolve_logins(&conn, raw_repos, Some(&host), now).repos;
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    let read =
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap();

    assert_eq!(read.gone_servers, Vec::<String>::new());
    assert_eq!(counts.repo("tools"), 1);
    assert_eq!(counts.repo("orders"), 1);
    assert_eq!(Servers::known_gone(ctx.conn, "git.corp.test"), None);

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
}

fn one_pr_by(author: &str, numbers: &[PrNumber]) -> RepoDocument {
    let mut node = Whole::pr();
    node["number"] = json!(301);
    node["author"]["login"] = json!(author);
    RepoDocument {
        open: vec![PrNumber::new(301)],
        batch: PrBatch {
            main: "main".into(),
            main_sha: None,
            prs: numbers
                .iter()
                .filter(|number| number.get() == 301)
                .map(|number| Keyed {
                    key: *number,
                    result: Ok(Some(RemotePr::read(&node).expect("a whole node"))),
                })
                .collect(),
        },
        ..empty_doc()
    }
}

fn returned_server_read(
    name: &str,
    login: Result<GitLogin, Unread>,
    tools: settings::Repo,
    before: impl FnOnce(&store::Db, i64),
) -> (crate::read::Repos, Counts, Option<i64>) {
    prw_core::login::LoginCache::clear();
    let (dir, state_dir, mut conn, reg) = sandbox(name);
    let now = 1_800_000_000;
    keep::Keep::on(&conn)
        .note_put(keep::SERVER_GONE, "git.corp.test", &(now - 120).to_string())
        .unwrap();
    before(&conn, now);

    let counts = Counts::default();
    let mut host = counting_host_with_login(
        &counts,
        move |_| login.clone(),
        |_| false,
        |_, numbers| Ok(one_pr_by("kept-me", numbers)),
    );
    host.expect_prs()
        .returning(|_, numbers, _| Ok(one_pr_by("kept-me", numbers).batch));
    let repos = Repos::resolve_logins(&conn, vec![tools], Some(&host), now).repos;
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
    let read =
        Repos::read_with_clock(&mut ctx, &state_dir, &repos, Some(&host), &[], None).unwrap();
    let gone = Servers::known_gone(ctx.conn, "git.corp.test");

    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
    (read, counts, gone)
}

fn tools_read(read: &crate::read::Repos) -> &crate::check::RepoRead {
    read.timed
        .iter()
        .find(|one| one.name == "tools")
        .expect("a read of tools")
}

fn assert_read_once(read: &crate::read::Repos, counts: &Counts) {
    assert!(counts.repo("tools") > 0);
    assert_eq!(
        read.timed.iter().filter(|one| one.name == "tools").count(),
        1
    );
    let tools = tools_read(read);
    assert_eq!(tools.error, None);
    assert_eq!(tools.skipped, None);
    assert!(read.failed.is_empty(), "{:?}", read.failed);
}

#[test]
fn returned_server_with_no_kept_name_fails_the_repo_when_the_login_cannot_be_read() {
    let (read, counts, gone) = returned_server_read(
        "returned-login-unread",
        Err(Unread {
            why: "HTTP 502: Bad Gateway".into(),
            reach: Reach::Answered,
        }),
        repo("tools", "corp/tools", "git.corp.test"),
        |_, _| {},
    );

    assert_eq!(counts.repo("tools"), 0);
    assert!(read.found.is_empty(), "{:?}", read.found.len());
    let tools = tools_read(&read);
    let why = tools.error.as_deref().unwrap_or_default();
    assert!(
        why.contains("your GitHub login on git.corp.test could not be read"),
        "{why:?}"
    );
    assert!(!tools.network);
    assert_eq!(read.failed.len(), 1, "{:?}", read.failed);
    assert_eq!(read.failed[0].0, "tools");
    assert_eq!(read.gone_servers, Vec::<String>::new());
    assert_eq!(gone, None);
}

#[test]
fn returned_server_with_no_kept_name_fails_the_repo_when_the_login_read_meets_no_network() {
    let (read, counts, _) = returned_server_read(
        "returned-login-offline",
        Err(Unread {
            why: "could not resolve host: git.corp.test".into(),
            reach: Reach::Offline,
        }),
        repo("tools", "corp/tools", "git.corp.test"),
        |_, _| {},
    );

    assert_eq!(counts.repo("tools"), 0);
    assert!(read.found.is_empty(), "{:?}", read.found.len());
    let tools = tools_read(&read);
    let why = tools.skipped.as_deref().unwrap_or_default();
    assert!(
        why.contains("your GitHub login on git.corp.test could not be read"),
        "{why:?}"
    );
    assert!(tools.network);
}

#[test]
fn returned_server_uses_the_name_kept_before_when_the_login_cannot_be_read() {
    let (read, counts, _) = returned_server_read(
        "returned-login-kept",
        Err(Unread {
            why: "HTTP 502: Bad Gateway".into(),
            reach: Reach::Answered,
        }),
        repo("tools", "corp/tools", "git.corp.test"),
        |conn, now| {
            let old = now - 2 * prw_core::login::LoginCache::TTL;
            LoginNote::on(conn).keep("git.corp.test", &"kept-me".parse().unwrap(), old);
        },
    );

    assert_read_once(&read, &counts);
    assert_eq!(read.found.len(), 1);
    assert_eq!(read.found[0].author, "kept-me");
    assert!(read.found[0].mine);
}

#[test]
fn returned_server_reads_a_repo_with_its_own_login_when_the_login_cannot_be_read() {
    let tools = settings::Repo {
        me: Some("kept-me".parse().unwrap()),
        ..repo("tools", "corp/tools", "git.corp.test")
    };
    let (read, counts, _) = returned_server_read(
        "returned-login-own",
        Err(Unread {
            why: "HTTP 502: Bad Gateway".into(),
            reach: Reach::Answered,
        }),
        tools,
        |_, _| {},
    );

    assert_read_once(&read, &counts);
    assert_eq!(read.found.len(), 1);
    assert!(read.found[0].mine);
}

#[test]
fn returned_server_uses_a_newly_read_login_over_an_old_kept_name() {
    let (read, counts, _) = returned_server_read(
        "returned-login-new",
        Ok("kept-me".parse().unwrap()),
        repo("tools", "corp/tools", "git.corp.test"),
        |conn, now| {
            let old = now - 2 * prw_core::login::LoginCache::TTL;
            LoginNote::on(conn).keep("git.corp.test", &"old-me".parse().unwrap(), old);
        },
    );

    assert_read_once(&read, &counts);
    assert_eq!(read.found.len(), 1);
    assert_eq!(read.found[0].author, "kept-me");
    assert!(read.found[0].mine);
}

fn round(
    conn: &mut store::Db,
    reg: &Registry,
    state_dir: &StateDir,
    now: i64,
    login: Result<GitLogin, Unread>,
) -> Option<String> {
    prw_core::login::LoginCache::clear();
    let counts = Counts::default();
    let mut host = counting_host_with_login(
        &counts,
        move |_| login.clone(),
        |_| false,
        |_, numbers| Ok(one_pr_by("kept-me", numbers)),
    );
    host.expect_prs()
        .returning(|_, numbers, _| Ok(one_pr_by("kept-me", numbers).batch));
    host.expect_repo_probe().returning(|_, _, _, _| {
        Ok(RepoProbe {
            main: "main".into(),
            open: vec![PrNumber::new(301)],
            ..RepoProbe::default()
        })
    });
    let tools = vec![repo("tools", "corp/tools", "git.corp.test")];
    let repos = Repos::resolve_logins(conn, tools, Some(&host), now).repos;
    let mut ctx = Ctx::at(conn, reg, state_dir, now);
    let mut read =
        Repos::read_with_clock(&mut ctx, state_dir, &repos, Some(&host), &[], None).unwrap();
    read.finish(&mut ctx, &repos);
    Pictures::of(&read.found).apply(&mut ctx).unwrap();
    let tools = tools_read(&read);
    tools.error.clone().or_else(|| tools.skipped.clone())
}

fn saved_after_a_round_on_the_returned_server(
    name: &str,
    login: Unread,
    keeps_name: bool,
) -> (Option<String>, Option<Picture>) {
    let (dir, state_dir, mut conn, reg) = sandbox(name);
    let first = 1_800_000_000;
    let failed = round(
        &mut conn,
        &reg,
        &state_dir,
        first,
        Ok("kept-me".parse().unwrap()),
    );
    assert_eq!(failed, None);
    let saved = Picture::kept(&conn, "tools#301").expect("the first round saves the PR");
    assert!(saved.mine);
    if !keeps_name {
        let notes = keep::Keep::on(&conn);
        notes.note_del("github_login", "git.corp.test").unwrap();
        notes.note_del("github_login_at", "git.corp.test").unwrap();
    }
    let now = first + 2 * prw_core::login::LoginCache::TTL;
    keep::Keep::on(&conn)
        .note_put(keep::SERVER_GONE, "git.corp.test", &(now - 120).to_string())
        .unwrap();

    let failed = round(&mut conn, &reg, &state_dir, now, Err(login));

    let saved = Picture::kept(&conn, "tools#301");
    drop(conn);
    let _ = std::fs::remove_dir_all(&dir);
    (failed, saved)
}

#[test]
fn a_round_on_the_returned_server_keeps_your_pr_yours_with_the_name_kept_before() {
    let (failed, saved) = saved_after_a_round_on_the_returned_server(
        "round-login-kept",
        Unread {
            why: "HTTP 502: Bad Gateway".into(),
            reach: Reach::Answered,
        },
        true,
    );

    assert_eq!(failed, None);
    assert!(saved.expect("the PR is still saved").mine);
}

#[test]
fn a_round_on_the_returned_server_keeps_your_pr_yours_when_no_name_is_kept() {
    let (failed, saved) = saved_after_a_round_on_the_returned_server(
        "round-login-unread",
        Unread {
            why: "HTTP 502: Bad Gateway".into(),
            reach: Reach::Answered,
        },
        false,
    );

    let failed = failed.unwrap_or_default();
    assert!(
        failed.contains("your GitHub login on git.corp.test could not be read"),
        "{failed:?}"
    );
    assert!(saved.expect("the PR is still saved").mine);
}

#[test]
fn a_round_on_the_returned_server_keeps_your_pr_yours_when_the_login_read_meets_no_network() {
    let (failed, saved) = saved_after_a_round_on_the_returned_server(
        "round-login-offline",
        Unread {
            why: "could not resolve host: git.corp.test".into(),
            reach: Reach::Offline,
        },
        false,
    );

    let failed = failed.unwrap_or_default();
    assert!(
        failed.contains("your GitHub login on git.corp.test could not be read"),
        "{failed:?}"
    );
    assert!(saved.expect("the PR is still saved").mine);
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
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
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
    let mut ctx = Ctx::at(&mut conn, &reg, &state_dir, now);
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
