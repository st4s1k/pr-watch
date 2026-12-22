use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use prw_core::githost::{GitHost, Unread};
use prw_core::log::OrLog;
use prw_core::reach::Reach;
use prw_store::keep;
use prw_store::loginnote::LoginNote;
use prw_store::store::Db;
use prw_types::settings;

use super::hostgate::{HostGate, Turn};
use super::logins::Login;
use super::probe::RepoProbeCache;
use super::repo::{Got, Repo, Timed};
use super::servers::Servers;
use super::{CachedTeams, ReadBatch, Repos, TeamsByHost, REPOS_AT_ONCE, TEAMS_NOTE};
use crate::compare::KeptCompare;
use crate::Error;

pub(super) struct BatchOut {
    pub reads: Vec<(Timed, Result<Got, Error>)>,
    pub gone_servers: Vec<String>,
}

struct IndexedRead {
    at: usize,
    timed: Timed,
    got: Result<Got, Error>,
}

struct RecoveredHost {
    server: String,
    login: Option<prw_types::GitLogin>,
    teams: Option<Vec<String>>,
    reads: Vec<IndexedRead>,
}

struct CachedHost {
    login: Option<prw_types::GitLogin>,
    kept: Option<prw_types::GitLogin>,
    teams: Option<Vec<String>>,
}

pub(super) struct Batch<'a> {
    host: &'a dyn GitHost,
    repos: &'a [settings::Repo],
    known: &'a [Vec<prw_types::PrNumber>],
    merged: &'a [Vec<prw_types::PrNumber>],
    caches: &'a HashMap<String, RepoProbeCache>,
    kept: &'a HashMap<String, KeptCompare>,
    unread_logins: &'a HashMap<String, Unread>,
    ticket_keys: &'a [prw_types::TicketKey],
    now: i64,
    clock: Option<&'a dyn prw_types::clocks::Clock>,
    limit: Duration,
}

impl<'a> Batch<'a> {
    pub(super) fn run(batch: &'a ReadBatch<'a>, limit: Duration) -> BatchOut {
        let Some(host) = batch.github else {
            return BatchOut {
                reads: Vec::new(),
                gone_servers: Vec::new(),
            };
        };
        if batch.repos.is_empty() {
            return BatchOut {
                reads: Vec::new(),
                gone_servers: Vec::new(),
            };
        }
        Self {
            host,
            repos: batch.repos,
            known: batch.known,
            merged: batch.merged,
            caches: batch.caches,
            kept: batch.kept,
            unread_logins: batch.unread_logins,
            ticket_keys: batch.ticket_keys,
            now: batch.now,
            clock: batch.clock,
            limit,
        }
        .execute(batch.conn)
    }

    fn execute(&self, conn: &Db) -> BatchOut {
        let servers = Servers::new(conn, self.repos);
        let (healthy, known_gone) = self.partition(&servers);
        let (unread, healthy) = self.without_login(healthy);
        let cached = self.load_cached(conn, &known_gone);
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let (mut collected, recovered) = thread::scope(|scope| {
            let known_tasks: Vec<_> = known_gone
                .into_iter()
                .map(|(server, indices)| {
                    let dispatch = dispatch.clone();
                    let servers = &servers;
                    let cached = &cached;
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            self.read_known_gone(server, indices, servers, cached)
                        })
                    })
                })
                .collect();
            let out = self.read_healthy(conn, &healthy, &servers, &dispatch);
            let recovered: Vec<RecoveredHost> = known_tasks
                .into_iter()
                .filter_map(|task| task.join().ok())
                .collect();
            (out, recovered)
        });
        collected.extend(unread);
        self.save_recovered(conn, recovered, &mut collected);
        let gone_servers = servers.finish(conn, self.now);
        BatchOut {
            reads: self.order(collected),
            gone_servers,
        }
    }

    fn partition(&self, servers: &Servers) -> (Vec<usize>, BTreeMap<String, Vec<usize>>) {
        let mut healthy = Vec::new();
        let mut known_gone: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (at, repo) in self.repos.iter().enumerate() {
            let server = repo.host_or_default();
            if servers.is_known_gone(server) {
                known_gone.entry(server.to_string()).or_default().push(at);
            } else {
                healthy.push(at);
            }
        }
        (healthy, known_gone)
    }

    fn without_login(&self, healthy: Vec<usize>) -> (Vec<IndexedRead>, Vec<usize>) {
        let mut unread = Vec::new();
        let mut rest = Vec::new();
        for at in healthy {
            match self.unread_login(at) {
                Some(login) if !login.reach.is_network() => {
                    unread.push(Self::login_failed(at, &self.repos[at], login));
                }
                _ => rest.push(at),
            }
        }
        (unread, rest)
    }

    fn unread_login(&self, at: usize) -> Option<&Unread> {
        let repo = &self.repos[at];
        if repo.me.is_some() {
            return None;
        }
        self.unread_logins.get(repo.host_or_default())
    }

    fn login_failed(at: usize, repo: &settings::Repo, login: &Unread) -> IndexedRead {
        let server = repo.host_or_default();
        IndexedRead {
            at,
            timed: Timed::default(),
            got: Err(Error::Failed {
                repo: repo.name.to_string(),
                why: format!(
                    "your GitHub login on {server} could not be read: {}",
                    login.why
                ),
                reach: login.reach,
                network: login.reach.is_network(),
            }),
        }
    }

    fn load_cached(
        &self,
        conn: &Db,
        known_gone: &BTreeMap<String, Vec<usize>>,
    ) -> HashMap<String, CachedHost> {
        let now = self.now;
        known_gone
            .keys()
            .map(|server| {
                let login = prw_core::login::LoginCache::get(server, now)
                    .or_else(|| LoginNote::on(conn).fresh(server, now).map(|(_, kept)| kept));
                let kept = LoginNote::on(conn).name(server);
                let teams = Repos::cached_teams(conn, server, now);
                (server.clone(), CachedHost { login, kept, teams })
            })
            .collect()
    }

    fn read_known_gone(
        &self,
        server: String,
        indices: Vec<usize>,
        servers: &Servers,
        cached: &HashMap<String, CachedHost>,
    ) -> RecoveredHost {
        if servers.probe_known(&server, self.host) {
            let why = Servers::why(&server);
            let reads = indices
                .into_iter()
                .map(|at| Self::offline_read(at, &self.repos[at], why.clone()))
                .collect();
            return RecoveredHost {
                server,
                login: None,
                teams: None,
                reads,
            };
        }
        let cached_host = cached.get(&server);
        let cached_login = cached_host.and_then(|c| c.login.clone());
        let kept = cached_host.and_then(|c| c.kept.clone());
        let cached_teams = cached_host.and_then(|c| c.teams.clone());
        let need_login =
            cached_login.is_none() && indices.iter().any(|&at| self.repos[at].me.is_none());
        let mut fetched_login = None;
        let mut unread = None;
        let login = if need_login {
            let read = prw_core::login::LoginCache::resolve(&server, self.host, self.now);
            match Login::choose(&server, read, || kept) {
                Login::Read(fetched) => {
                    fetched_login = Some(fetched.clone());
                    Some(fetched)
                }
                Login::Kept(kept) => Some(kept),
                Login::Unread(why) => {
                    unread = Some(why);
                    None
                }
            }
        } else {
            cached_login
        };
        let fetched_teams = if cached_teams.is_none() {
            self.host.my_teams(&self.repos[indices[0]]).ok()
        } else {
            None
        };
        let teams = cached_teams.or_else(|| fetched_teams.clone());
        let mut reads = Vec::with_capacity(indices.len());
        for at in indices {
            let mut repo = self.repos[at].clone();
            if repo.me.is_none() {
                if let Some(why) = &unread {
                    reads.push(Self::login_failed(at, &repo, why));
                    continue;
                }
                repo.me.clone_from(&login);
            }
            let mut probe = None;
            let (timed, got) = self
                .build_repo(&repo, at, teams.as_deref())
                .read_probing(&self.known[at], &mut probe);
            if got.is_ok() {
                servers.mark_worked(&server);
            }
            reads.push(IndexedRead { at, timed, got });
        }
        RecoveredHost {
            server,
            login: fetched_login,
            teams: fetched_teams,
            reads,
        }
    }

    fn read_healthy(
        &self,
        conn: &Db,
        healthy: &[usize],
        servers: &Servers,
        dispatch: &tracing::Dispatch,
    ) -> Vec<IndexedRead> {
        if healthy.is_empty() {
            return Vec::new();
        }
        let healthy_repos: Vec<&settings::Repo> =
            healthy.iter().map(|&at| &self.repos[at]).collect();
        let TeamsByHost {
            teams,
            alive,
            offline,
        } = Repos::teams_by_host_with(conn, self.host, &healthy_repos, self.now, Some(servers));
        let gate = HostGate::new(alive, offline);
        let workers = healthy.len().min(REPOS_AT_ONCE);
        let next = AtomicUsize::new(workers);
        thread::scope(|inner| {
            let tasks: Vec<_> = (0..workers)
                .map(|worker_id| {
                    let dispatch = dispatch.clone();
                    let next = &next;
                    let teams = &teams;
                    let gate = &gate;
                    inner.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            self.run_worker(worker_id, healthy, next, teams, gate, servers)
                        })
                    })
                })
                .collect();
            tasks
                .into_iter()
                .flat_map(|task| task.join().unwrap_or_default())
                .collect()
        })
    }

    fn run_worker(
        &self,
        worker_id: usize,
        healthy: &[usize],
        next: &AtomicUsize,
        teams: &HashMap<String, Option<Vec<String>>>,
        gate: &HostGate,
        servers: &Servers,
    ) -> Vec<IndexedRead> {
        let mut out = Vec::new();
        let mut pos = worker_id;
        while let Some(&at) = healthy.get(pos) {
            out.push(self.read_healthy_one(at, teams, gate, servers));
            pos = next.fetch_add(1, Ordering::Relaxed);
        }
        out
    }

    fn read_healthy_one(
        &self,
        at: usize,
        teams: &HashMap<String, Option<Vec<String>>>,
        gate: &HostGate,
        servers: &Servers,
    ) -> IndexedRead {
        let repo = &self.repos[at];
        let server = repo.host_or_default();
        if servers.should_skip(server) {
            return Self::offline_read(at, repo, Servers::why(server));
        }
        let mut probe = match gate.enter(&repo.host) {
            Turn::Offline(why) => return Self::offline_read(at, repo, why),
            Turn::Probe(guard) => Some(guard),
            Turn::Go => None,
        };
        let mine = teams.get(&repo.host).and_then(Option::as_deref);
        let (timed, got) = self
            .build_repo(repo, at, mine)
            .read_probing(&self.known[at], &mut probe);
        match &got {
            Ok(_) => servers.mark_worked(server),
            Err(err) if err.is_network() || matches!(err, Error::TimedOut { .. }) => {
                if servers.check_drop(server, self.host) {
                    let why = Servers::why(server);
                    if let Some(guard) = probe.take() {
                        guard.mark_offline(why);
                    } else {
                        gate.mark_offline(&repo.host, why);
                    }
                } else if let Some(guard) = probe.take() {
                    guard.mark_alive();
                }
            }
            Err(_) => {
                if let Some(guard) = probe.take() {
                    guard.mark_alive();
                }
            }
        }
        match self.unread_login(at) {
            Some(login) if got.is_ok() => IndexedRead {
                timed,
                ..Self::login_failed(at, repo, login)
            },
            _ => IndexedRead { at, timed, got },
        }
    }

    fn build_repo<'b>(
        &'b self,
        repo: &'b settings::Repo,
        at: usize,
        mine: Option<&'b [String]>,
    ) -> Repo<'b> {
        let mut builder = Repo::new(self.host, repo, self.limit)
            .with_teams(mine)
            .with_ticket_keys(self.ticket_keys)
            .with_kept(self.kept)
            .with_merged(&self.merged[at])
            .with_clock(self.clock);
        if let Some(cache) = self.caches.get(repo.name.as_str()) {
            builder = builder.with_probe_cache(cache);
        }
        builder
    }

    fn offline_read(at: usize, repo: &settings::Repo, why: String) -> IndexedRead {
        IndexedRead {
            at,
            timed: Timed::default(),
            got: Err(Error::Failed {
                repo: repo.name.to_string(),
                why,
                reach: Reach::Offline,
                network: true,
            }),
        }
    }

    fn save_recovered(
        &self,
        conn: &Db,
        recovered: Vec<RecoveredHost>,
        collected: &mut Vec<IndexedRead>,
    ) {
        let now = self.now;
        let notes = LoginNote::on(conn);
        for rec in recovered {
            if let Some(login) = rec.login {
                notes.keep(&rec.server, &login, now);
            }
            if let Some(slugs) = rec.teams {
                Self::save_teams(conn, &rec.server, slugs, now);
            }
            collected.extend(rec.reads);
        }
    }

    fn save_teams(conn: &Db, server: &str, teams: Vec<String>, now: i64) {
        if let Ok(text) = serde_json::to_string(&CachedTeams { at: now, teams }) {
            keep::Keep::on(conn)
                .note_put(TEAMS_NOTE, server, &text)
                .or_log("teams note");
        }
    }

    fn order(&self, mut collected: Vec<IndexedRead>) -> Vec<(Timed, Result<Got, Error>)> {
        collected.sort_by_key(|one| one.at);
        let mut ordered: Vec<Option<(Timed, Result<Got, Error>)>> =
            (0..self.repos.len()).map(|_| None).collect();
        for one in collected {
            ordered[one.at] = Some((one.timed, one.got));
        }
        ordered
            .into_iter()
            .map(|one| one.unwrap_or_else(|| (Timed::default(), Err(Error::Panicked))))
            .collect()
    }
}
