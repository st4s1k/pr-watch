mod ask;
mod behind;
mod faillog;
mod hostgate;
mod node;
mod probe;
mod repo;

pub use node::Node;

use prw_core::config::Settings;
use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::Duration;

use crate::check::{Call, JiraStep, RepoRead, Report};
use crate::compare::KeptCompare;
use crate::engine::{Answer, Ctx, PR};
use crate::opening::Opening;
use crate::picture::Picture;
use crate::readers::Readers;
use crate::request::PullRequest;
use crate::Error;
use prw_core::githost::{GitHost, MainRuns};
use prw_core::log::{self, OrLog};
use prw_core::notify::Notice;
use prw_core::process;
use prw_core::reach::Reach;
use prw_store::check::{FailedRepo, Place};
use prw_store::keep;
use prw_store::loginnote::LoginNote;
use prw_store::store::Db;
use prw_types::commitsha::CommitSha;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::settings;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};

use self::faillog::Faillog;
use self::hostgate::{HostGate, Turn};
use self::probe::{ProbeCache, RepoProbeCache, PR_SIGN, REPO_PROBE};
use self::repo::{Got, Repo, Timed};

pub const LIMIT_SECS: u64 = 8;
const REPOS_AT_ONCE: usize = 12;
const CACHE_TTL: i64 = 3600;
const TEAMS_NOTE: &str = "github_teams";

#[derive(Serialize, Deserialize)]
struct CachedTeams {
    at: i64,
    teams: Vec<String>,
}

fn limit() -> Duration {
    let secs = std::env::var("PRW_REPO_LIMIT_SECS")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs(secs.unwrap_or(LIMIT_SECS))
}

fn waits(reach: Reach) -> bool {
    matches!(reach, Reach::Turned | Reach::Offline)
}

fn numbers_of(keys: &[String], repo: &settings::Repo) -> Vec<prw_types::PrNumber> {
    keys.iter()
        .filter_map(|key| PrKey::number_in(key, &repo.name))
        .collect()
}

#[derive(Default)]
pub struct Repos {
    pub found: Vec<Picture>,
    before: HashMap<String, Picture>,
    pub timed: Vec<RepoRead>,
    pub failed: Vec<(String, String)>,
    pub skipped: Vec<(String, String)>,
    unread_failed: Vec<FailedRepo>,
    pub slow: Vec<(String, String)>,
    stuck: Vec<(String, String)>,
    worked: Vec<String>,
    pub seen: HashSet<String>,
    pub names: Vec<(prw_types::GitLogin, String)>,
    unread: Vec<(String, prw_types::PrNumber, String)>,
    pub main_shas: HashMap<String, CommitSha>,
    main_runs: HashMap<String, MainRuns>,
    main_runs_unchanged: HashSet<String>,
    pub branches: HashMap<String, Vec<String>>,
    pub branch_keys: Vec<prw_types::TicketKey>,
    main: Vec<Notice>,
}

struct TeamsByHost {
    teams: HashMap<String, Option<Vec<String>>>,
    alive: HashSet<String>,
    offline: HashMap<String, String>,
}

struct ReadBatch<'a> {
    conn: &'a Db,
    github: Option<&'a dyn GitHost>,
    repos: &'a [settings::Repo],
    known: &'a [Vec<prw_types::PrNumber>],
    merged: &'a [Vec<prw_types::PrNumber>],
    caches: &'a HashMap<String, RepoProbeCache>,
    kept: &'a HashMap<String, KeptCompare>,
    ticket_keys: &'a [prw_types::TicketKey],
    now: i64,
    clock: Option<&'a dyn prw_types::clocks::Clock>,
}
impl Repos {
    pub fn main_shas(&self) -> &HashMap<String, CommitSha> {
        &self.main_shas
    }

    fn cached_teams(conn: &Db, host: &str, now: i64) -> Option<Vec<String>> {
        let text = keep::Keep::on(conn).note_get(TEAMS_NOTE, host).ok()??;
        let cached: CachedTeams = serde_json::from_str(&text).ok()?;
        (now - cached.at < CACHE_TTL).then_some(cached.teams)
    }

    fn teams_by_host(
        conn: &Db,
        host: &dyn GitHost,
        repos: &[settings::Repo],
        now: i64,
    ) -> TeamsByHost {
        let _part =
            tracing::info_span!(target: "spans", "check.part", step = "github", part = "teams")
                .entered();
        let mut teams = HashMap::new();
        let mut alive = HashSet::new();
        let mut offline = HashMap::new();
        for repo in repos {
            if teams.contains_key(&repo.host) {
                continue;
            }
            let host_key = repo.host_or_default();
            if let Some(slugs) = Self::cached_teams(conn, host_key, now) {
                alive.insert(repo.host.clone());
                teams.insert(repo.host.clone(), Some(slugs));
                continue;
            }
            let slugs = match host.my_teams(repo) {
                Ok(slugs) => {
                    alive.insert(repo.host.clone());
                    if let Ok(text) = serde_json::to_string(&CachedTeams {
                        at: now,
                        teams: slugs.clone(),
                    }) {
                        keep::Keep::on(conn)
                            .note_put(TEAMS_NOTE, host_key, &text)
                            .or_log("teams note");
                    }
                    Some(slugs)
                }
                Err(why) => {
                    if why.reach() == Reach::Offline {
                        offline.insert(repo.host.clone(), why.to_string());
                    }
                    log::action(&format!("{host_key}: team asks not read ({why})"));
                    None
                }
            };
            teams.insert(repo.host.clone(), slugs);
        }
        TeamsByHost {
            teams,
            alive,
            offline,
        }
    }

    #[cfg(test)]
    fn read_all(
        conn: &Db,
        github: Option<&dyn GitHost>,
        repos: &[settings::Repo],
        known: &[Vec<prw_types::PrNumber>],
        again: &[String],
        ticket_keys: &[prw_types::TicketKey],
        now: i64,
    ) -> Vec<(Timed, Result<Got, Error>)> {
        let merged: Vec<Vec<prw_types::PrNumber>> =
            repos.iter().map(|repo| numbers_of(again, repo)).collect();
        let caches = HashMap::new();
        Self::read_all_with_clock(&ReadBatch {
            conn,
            github,
            repos,
            known,
            merged: &merged,
            caches: &caches,
            kept: &HashMap::new(),
            ticket_keys,
            now,
            clock: None,
        })
    }

    fn read_all_with_clock(batch: &ReadBatch<'_>) -> Vec<(Timed, Result<Got, Error>)> {
        let &ReadBatch {
            conn,
            github,
            repos,
            known,
            merged,
            caches,
            kept,
            ticket_keys,
            now,
            clock,
        } = batch;
        let Some(host) = github else {
            return Vec::new();
        };
        if repos.is_empty() {
            return Vec::new();
        }
        let limit = limit();
        let TeamsByHost {
            teams,
            alive,
            offline,
        } = Self::teams_by_host(conn, host, repos, now);
        let gate = HostGate::new(alive, offline);
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        let workers = repos.len().min(REPOS_AT_ONCE);
        let next = std::sync::atomic::AtomicUsize::new(workers);
        let mut collected: Vec<(usize, Timed, Result<Got, Error>)> = thread::scope(|scope| {
            let tasks: Vec<_> = (0..workers)
                .map(|worker_id| {
                    let dispatch = dispatch.clone();
                    let next = &next;
                    let teams = &teams;
                    let gate = &gate;
                    scope.spawn(move || {
                        tracing::dispatcher::with_default(&dispatch, || {
                            let mut out = Vec::new();
                            let mut at = worker_id;
                            while let Some(repo) = repos.get(at) {
                                let probe = match gate.enter(&repo.host) {
                                    Turn::Offline(why) => {
                                        out.push((
                                            at,
                                            Timed::default(),
                                            Err(Error::Failed {
                                                repo: repo.name.to_string(),
                                                why,
                                                reach: Reach::Offline,
                                                network: true,
                                            }),
                                        ));
                                        at =
                                            next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                        continue;
                                    }
                                    Turn::Probe(guard) => Some(guard),
                                    Turn::Go => None,
                                };
                                let mine = teams.get(&repo.host).and_then(Option::as_deref);
                                let mut builder = Repo::new(host, repo, limit)
                                    .with_teams(mine)
                                    .with_ticket_keys(ticket_keys)
                                    .with_kept(kept)
                                    .with_merged(&merged[at])
                                    .with_clock(clock);
                                if let Some(cache) = caches.get(repo.name.as_str()) {
                                    builder = builder.with_probe_cache(cache);
                                }
                                let (timed, got) = builder.read_probing(&known[at], probe);
                                if let Err(ref err) = got {
                                    if err.reach() == Reach::Offline {
                                        gate.mark_offline(&repo.host, err.to_string());
                                    }
                                }
                                out.push((at, timed, got));
                                at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            }
                            out
                        })
                    })
                })
                .collect();
            tasks
                .into_iter()
                .flat_map(|task| task.join().unwrap_or_default())
                .collect()
        });
        collected.sort_by_key(|(at, _, _)| *at);
        let mut ordered: Vec<Option<(Timed, Result<Got, Error>)>> =
            (0..repos.len()).map(|_| None).collect();
        for (at, timed, got) in collected {
            ordered[at] = Some((timed, got));
        }
        ordered
            .into_iter()
            .map(|one| one.unwrap_or_else(|| (Timed::default(), Err(Error::Panicked))))
            .collect()
    }

    pub fn resolve_logins(
        conn: &Db,
        repos: Vec<settings::Repo>,
        account: Option<&dyn GitHost>,
        now: i64,
    ) -> Vec<settings::Repo> {
        let _part =
            tracing::info_span!(target: "spans", "check.part", step = "github", part = "logins")
                .entered();
        let mut cache: HashMap<String, Option<prw_types::GitLogin>> = HashMap::new();
        let notes = LoginNote::on(conn);
        repos
            .into_iter()
            .map(|mut repo| {
                let host = repo.host_or_default().to_string();
                if let Some(me) = &repo.me {
                    notes.keep_name(&host, me);
                    return repo;
                }
                let login = cache.entry(host.clone()).or_insert_with(|| {
                    if let Some(mem) = prw_core::login::LoginCache::get(&host, now) {
                        if notes.name(&host).as_ref() != Some(&mem) {
                            notes.keep(&host, &mem, now);
                        }
                        return Some(mem);
                    }
                    if let Some((at, kept)) = notes.fresh(&host, now) {
                        prw_core::login::LoginCache::put(&host, kept.clone(), at);
                        return Some(kept);
                    }
                    let fetched = account
                        .and_then(|a| prw_core::login::LoginCache::resolve(&host, a, now).ok())?;
                    notes.keep(&host, &fetched, now);
                    Some(fetched)
                });
                repo.me.clone_from(login);
                repo
            })
            .collect()
    }

    pub fn read(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[settings::Repo],
        github: Option<&dyn GitHost>,
    ) -> Result<Repos, Failure> {
        Self::read_with_keys(ctx, state_dir, repos, github, &[])
    }

    pub fn read_with_keys(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[settings::Repo],
        github: Option<&dyn GitHost>,
        ticket_keys: &[prw_types::TicketKey],
    ) -> Result<Repos, Failure> {
        Self::read_with_clock(ctx, state_dir, repos, github, ticket_keys, None)
    }

    pub fn read_with_clock(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[settings::Repo],
        github: Option<&dyn GitHost>,
        ticket_keys: &[prw_types::TicketKey],
        clock: Option<&dyn prw_types::clocks::Clock>,
    ) -> Result<Repos, Failure> {
        let open = PullRequest::open_keys(ctx)?;
        let known: Vec<Vec<prw_types::PrNumber>> =
            repos.iter().map(|repo| numbers_of(&open, repo)).collect();
        let again = ctx.merged_to_read_again(Settings::of(state_dir).merged_keep())?;
        let merged: Vec<Vec<prw_types::PrNumber>> =
            repos.iter().map(|repo| numbers_of(&again, repo)).collect();
        let loaded = ProbeCache::load(ctx.conn, repos, &open, &again);
        let reads = Self::read_all_with_clock(&ReadBatch {
            conn: ctx.conn,
            github,
            repos,
            known: &known,
            merged: &merged,
            caches: &loaded.caches,
            kept: &loaded.kept_compares,
            ticket_keys,
            now: ctx.now,
            clock,
        });
        if process::is_halted() {
            return Err(usage("the check was stopped at its limit"));
        }
        let mut read = Repos {
            branch_keys: ticket_keys.to_vec(),
            ..Repos::default()
        };
        for ((repo, known), (took, one)) in repos.iter().zip(&known).zip(reads) {
            if !known.is_empty() {
                read.seen.insert(repo.name.to_string());
            }
            read.add(ctx, repo, known, took, one);
        }
        Ok(read)
    }

    fn add(
        &mut self,
        ctx: &mut Ctx,
        repo: &settings::Repo,
        known: &[prw_types::PrNumber],
        took: Timed,
        read: Result<Got, Error>,
    ) {
        let mut one = RepoRead {
            name: repo.name.to_string(),
            start: took.start,
            end: took.end,
            error: None,
            skipped: None,
            network: false,
            prs: 0,
            calls: took.calls,
        };
        match read {
            Ok(got) => {
                one.prs = got.pictures.len();
                Self::persist_probe(ctx, repo, &got);
                self.take(repo.name.as_str(), got);
                if let Some(line) = Faillog::of(repo.name.as_str()).worked(ctx.conn, ctx.now) {
                    log::action(&line);
                    self.worked.push(repo.name.to_string());
                }
            }
            Err(err @ Error::TimedOut { .. }) => {
                if took.probe_failed {
                    ProbeCache::mark_force_full(ctx.conn, repo.name.as_str());
                }
                let why = err.to_string();
                if let Some((line, still)) =
                    Faillog::of(repo.name.as_str()).slow(ctx.conn, &why, ctx.now)
                {
                    log::action(&line);
                    if still {
                        self.stuck.push((repo.name.to_string(), line));
                    }
                }
                self.unread.extend(
                    known
                        .iter()
                        .map(|number| (repo.name.to_string(), *number, why.clone())),
                );
                self.unread_failed.push(FailedRepo {
                    repo: repo.name.to_string(),
                    why: why.clone(),
                    network: false,
                });
                self.slow.push((repo.name.to_string(), why.clone()));
                one.skipped = Some(why);
            }
            Err(error) => {
                if took.probe_failed {
                    ProbeCache::mark_force_full(ctx.conn, repo.name.as_str());
                }
                Faillog::of(repo.name.as_str()).clear_slow(ctx.conn);
                let reach = error.reach();
                let network = error.is_network();
                let why = error.to_string();
                let waits = waits(reach);
                one.network = network;
                if let Some((line, still)) =
                    Faillog::of(repo.name.as_str()).failed(ctx.conn, &why, network, ctx.now)
                {
                    log::action(&line);
                    if waits && still {
                        self.stuck.push((repo.name.to_string(), line));
                    }
                }
                self.unread.extend(
                    known
                        .iter()
                        .map(|number| (repo.name.to_string(), *number, why.clone())),
                );
                self.unread_failed.push(FailedRepo {
                    repo: repo.name.to_string(),
                    why: why.clone(),
                    network,
                });
                if waits {
                    self.skipped.push((repo.name.to_string(), why.clone()));
                    one.skipped = Some(why);
                } else {
                    one.error = Some(why.clone());
                    self.failed.push((repo.name.to_string(), why));
                }
            }
        }
        self.timed.push(one);
    }

    fn persist_probe(ctx: &mut Ctx, repo: &settings::Repo, got: &Got) {
        let keep = keep::Keep::on(ctx.conn);
        let Ok(repo_name) = repo.name.as_str().parse::<prw_types::reporef::RepoRef>() else {
            return;
        };
        for (number, fp) in &got.new_signs {
            let key = PrKey::of(repo_name.clone(), *number).to_string();
            keep.note_put(PR_SIGN, &key, fp).or_log("pr-sign put");
        }
        for number in &got.ended_signs {
            let key = PrKey::of(repo_name.clone(), *number).to_string();
            keep.note_del(PR_SIGN, &key).or_log("pr-sign del");
        }
        if let Some(ref stamp) = got.next_stamp {
            if let Ok(text) = serde_json::to_string(stamp) {
                keep.note_put(REPO_PROBE, repo.name.as_str(), &text)
                    .or_log("repo-probe put");
            }
        }
    }

    fn take(&mut self, repo: &str, got: Got) {
        self.found.extend(got.pictures);
        self.names.extend(got.names);
        if let Some(sha) = got.main_sha {
            self.main_shas.insert(repo.to_string(), sha);
        }
        if got.main_runs_unchanged {
            self.main_runs_unchanged.insert(repo.to_string());
        }
        self.main_runs.insert(repo.to_string(), got.main_runs);
        self.branches.insert(repo.to_string(), got.branches);
        for (number, why) in got.cut {
            log::action(&format!(
                "{repo}#{number}: {why}: it waits for the next check"
            ));
            self.unread.push((repo.to_string(), number, why));
        }
    }

    pub fn finish(&mut self, ctx: &mut Ctx, repos: &[settings::Repo]) {
        self.before = self
            .found
            .iter()
            .filter_map(|picture| {
                let facts = keep::Keep::on(ctx.conn).picture(PR, &picture.key).ok()??;
                Some((picture.key.clone(), serde_json::from_str(&facts).ok()?))
            })
            .collect();
        self.keep_unread(ctx.now);
        ctx.mute_settled(&mut self.found);
        self.found.iter_mut().for_each(|picture| {
            picture.settle_closed(ctx.conn);
            if picture.merged || picture.closed {
                keep::Keep::on(ctx.conn)
                    .note_del(PR_SIGN, &picture.key)
                    .or_log("pr-sign del");
            }
            Readers::forget_gone(picture, ctx.conn);
            Opening::on(ctx.conn)
                .adopt(picture)
                .or_log("adopt pr-opening");
            picture.read_app_draft(ctx.conn);
        });
        let unread = self.unread_repos();
        let mut round = ctx.round(repos, &unread, &mut self.found);
        round.main_shas = &self.main_shas;
        round.run(Place::Read);
        self.main = crate::mainred::Reads::of(&self.main_runs, &unread)
            .with_unchanged(&self.main_runs_unchanged)
            .check(ctx.conn, repos, ctx.now);
        let mut round = ctx.round(repos, &unread, &mut self.found);
        round.main_shas = &self.main_shas;
        round.run(Place::Base);
    }

    pub fn unread_repos(&self) -> Vec<FailedRepo> {
        let mut out = self.unread_failed.clone();
        for (repo, why) in &self.slow {
            if !out.iter().any(|one| one.repo == *repo) {
                out.push(FailedRepo {
                    repo: repo.clone(),
                    why: why.clone(),
                    network: false,
                });
            }
        }
        out
    }

    fn keep_unread(&mut self, now: i64) {
        for picture in &mut self.found {
            picture.merge_facts.head_at = now;
            let Some(before) = self.before.get(&picture.key) else {
                continue;
            };
            picture.merge_facts.not_compared = before.merge_facts.not_compared;
            if picture.head == before.head && before.merge_facts.head_at > 0 {
                picture.merge_facts.head_at = before.merge_facts.head_at;
            }
            if picture.flags.unsure {
                picture.main_diff.conflicts = before.main_diff.conflicts;
            }
            if picture.team_ask.unread {
                picture.team_ask.team_requested = before.team_ask.team_requested;
            }
        }
    }

    pub fn report(
        self,
        repos: usize,
        names: usize,
        answers: Vec<Answer>,
        jira: JiraStep,
    ) -> Report {
        let calls: Vec<&Call> = self.timed.iter().flat_map(|one| &one.calls).collect();
        let ticket_of = |key: &str| {
            let read = self.found.iter().find(|picture| picture.key == key);
            read.and_then(|picture| picture.ticket.as_ref())
                .map_or_else(String::new, ToString::to_string)
        };
        Report {
            repos,
            calls: calls.len(),
            names,
            prs: answers
                .into_iter()
                .map(|answer| {
                    let ticket = ticket_of(&answer.key);
                    (answer, ticket)
                })
                .collect(),
            read: self.timed,
            unread: self.unread,
            seen: self.seen,
            failed: self.failed,
            slow: self.slow,
            stuck: self.stuck,
            worked: self.worked,
            found: self.found,
            before: self.before,
            jira,
            main: self.main,
        }
    }
}

#[cfg(test)]
#[path = "tests/unknown.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/slow.rs"]
mod slow_tests;

#[cfg(test)]
#[path = "tests/probe.rs"]
mod probe_tests;
