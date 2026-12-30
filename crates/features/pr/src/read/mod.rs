mod ask;
mod batch;
mod behind;
mod faillog;
mod hostgate;
mod logins;
mod node;
mod probe;
mod repo;
mod servers;

use logins::Login;
pub use logins::Logins;
pub use node::Node;
pub use probe::PR_SIGN;
pub use servers::Servers;

use prw_core::config::Settings;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::check::{Call, JiraStep, RepoRead, Report};
use crate::compare::KeptCompare;
use crate::cutread::CutRead;
use crate::engine::{Answer, Ctx};
use crate::mainred::{MainRead, Reads};
use crate::opening::Opening;
use crate::picture::Picture;
use crate::readers::Readers;
use crate::request::PullRequest;
use crate::Error;
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_core::notify::Notice;
use prw_core::process;
use prw_core::reach::Reach;
use prw_core::standin::StandIn;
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

use self::batch::{Batch, BatchOut};
use self::faillog::Faillog;
use self::probe::{ProbeCache, RepoProbeCache, REPO_PROBE};
use self::repo::{Got, Timed};

pub const LIMIT_SECS: u64 = 12;
pub(super) const PROBE_AND_FOLLOWUPS_WITHIN_ROUND_SECS: u64 = 18;
pub(super) const FOLLOWUPS_AT_LEAST_SECS: u64 = 4;
pub(super) const REPOS_AT_ONCE: usize = 6;
const CACHE_TTL: i64 = 3600;
pub(super) const TEAMS_NOTE: &str = "github_teams";

#[derive(Serialize, Deserialize)]
pub(super) struct CachedTeams {
    pub(super) at: i64,
    pub(super) teams: Vec<String>,
}

fn limit() -> Duration {
    StandIn("PRW_REPO_LIMIT_SECS").secs_or(LIMIT_SECS)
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
    cut: Vec<CutRead>,
    pub slow: Vec<(String, String)>,
    stuck: Vec<(String, String)>,
    worked: Vec<String>,
    pub seen: HashSet<String>,
    pub names: Vec<(prw_types::GitLogin, String)>,
    unread: Vec<(String, prw_types::PrNumber, String)>,
    pub main_shas: HashMap<String, CommitSha>,
    main_runs: HashMap<String, MainRead>,
    pub branches: HashMap<String, Vec<String>>,
    pub branches_cut: HashMap<String, String>,
    pub branch_keys: Vec<prw_types::TicketKey>,
    main: Vec<Notice>,
    pub gone_servers: Vec<String>,
}

pub(super) struct TeamsByHost {
    pub(super) teams: HashMap<String, Option<Vec<String>>>,
    pub(super) alive: HashSet<String>,
    pub(super) offline: HashMap<String, String>,
}

pub(super) struct ReadBatch<'a> {
    pub(super) conn: &'a Db,
    pub(super) github: Option<&'a dyn GitHost>,
    pub(super) repos: &'a [settings::Repo],
    pub(super) known: &'a [Vec<prw_types::PrNumber>],
    pub(super) merged: &'a [Vec<prw_types::PrNumber>],
    pub(super) caches: &'a HashMap<String, RepoProbeCache>,
    pub(super) kept: &'a HashMap<String, KeptCompare>,
    pub(super) unread_logins: &'a HashMap<String, prw_core::githost::Unread>,
    pub(super) ticket_keys: &'a [prw_types::TicketKey],
    pub(super) now: i64,
    pub(super) clock: Option<&'a dyn prw_types::clocks::Clock>,
}
impl Repos {
    pub(super) fn cached_teams(conn: &Db, host: &str, now: i64) -> Option<Vec<String>> {
        let text = keep::Keep::on(conn).note_get(TEAMS_NOTE, host).ok()??;
        let cached: CachedTeams = serde_json::from_str(&text).ok()?;
        (now - cached.at < CACHE_TTL).then_some(cached.teams)
    }

    fn teams_for_host(
        conn: &Db,
        host: &dyn GitHost,
        repo: &settings::Repo,
        now: i64,
    ) -> Result<Vec<String>, prw_core::HostError> {
        let host_key = repo.host_or_default();
        if let Some(slugs) = Self::cached_teams(conn, host_key, now) {
            return Ok(slugs);
        }
        let slugs = host.my_teams(repo)?;
        if let Ok(text) = serde_json::to_string(&CachedTeams {
            at: now,
            teams: slugs.clone(),
        }) {
            keep::Keep::on(conn)
                .note_put(TEAMS_NOTE, host_key, &text)
                .or_log("teams note");
        }
        Ok(slugs)
    }

    #[cfg(test)]
    fn teams_by_host(
        conn: &Db,
        host: &dyn GitHost,
        repos: &[settings::Repo],
        now: i64,
    ) -> TeamsByHost {
        let refs: Vec<&settings::Repo> = repos.iter().collect();
        Self::teams_by_host_with(conn, host, &refs, now, None)
    }

    pub(super) fn teams_by_host_with(
        conn: &Db,
        host: &dyn GitHost,
        repos: &[&settings::Repo],
        now: i64,
        servers: Option<&Servers>,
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
            if servers.is_some_and(|s| s.should_skip(host_key)) {
                offline.insert(repo.host.clone(), Servers::why(host_key));
                teams.insert(repo.host.clone(), None);
                continue;
            }
            let slugs = match Self::teams_for_host(conn, host, repo, now) {
                Ok(slugs) => {
                    alive.insert(repo.host.clone());
                    Some(slugs)
                }
                Err(why) => {
                    if why.reach() == Reach::Offline {
                        let gone = match servers {
                            Some(s) => s.check_drop(host_key, host),
                            None => true,
                        };
                        if gone {
                            offline.insert(repo.host.clone(), Servers::why(host_key));
                        }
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
            unread_logins: &HashMap::new(),
            ticket_keys,
            now,
            clock: None,
        })
        .reads
    }

    fn read_all_with_clock(batch: &ReadBatch<'_>) -> BatchOut {
        Batch::run(batch, limit())
    }

    pub fn resolve_logins(
        conn: &Db,
        repos: Vec<settings::Repo>,
        account: Option<&dyn GitHost>,
        now: i64,
    ) -> Logins {
        let _part =
            tracing::info_span!(target: "spans", "check.part", step = "github", part = "logins")
                .entered();
        let mut cache: HashMap<String, Option<prw_types::GitLogin>> = HashMap::new();
        let mut unread = HashMap::new();
        let notes = LoginNote::on(conn);
        let repos = repos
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
                    if Servers::known_gone(conn, &host).is_some() {
                        return None;
                    }
                    let read = prw_core::login::LoginCache::resolve(&host, account?, now);
                    match Login::choose(&host, read, || notes.name(&host)) {
                        Login::Read(fetched) => {
                            notes.keep(&host, &fetched, now);
                            Some(fetched)
                        }
                        Login::Kept(kept) => Some(kept),
                        Login::Unread(why) => {
                            unread.insert(host.clone(), why);
                            None
                        }
                    }
                });
                repo.me.clone_from(login);
                repo
            })
            .collect();
        Logins { repos, unread }
    }

    pub fn read_with_keys(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        logins: &Logins,
        github: Option<&dyn GitHost>,
        ticket_keys: &[prw_types::TicketKey],
    ) -> Result<Repos, Failure> {
        let Logins { repos, unread } = logins;
        Self::read_logins(ctx, state_dir, repos, unread, github, ticket_keys, None)
    }

    pub fn read_with_clock(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[settings::Repo],
        github: Option<&dyn GitHost>,
        ticket_keys: &[prw_types::TicketKey],
        clock: Option<&dyn prw_types::clocks::Clock>,
    ) -> Result<Repos, Failure> {
        let unread = HashMap::new();
        Self::read_logins(ctx, state_dir, repos, &unread, github, ticket_keys, clock)
    }

    fn read_logins(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repos: &[settings::Repo],
        unread_logins: &HashMap<String, prw_core::githost::Unread>,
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
        let loaded = ProbeCache::load(ctx.conn, &ctx.pictures, repos, &open, &again);
        let BatchOut {
            reads,
            gone_servers,
        } = Self::read_all_with_clock(&ReadBatch {
            conn: ctx.conn,
            github,
            repos,
            known: &known,
            merged: &merged,
            caches: &loaded.caches,
            kept: &loaded.kept_compares,
            unread_logins,
            ticket_keys,
            now: ctx.now,
            clock,
        });
        if process::is_halted() {
            return Err(usage("the check was ended"));
        }
        let mut read = Repos {
            branch_keys: ticket_keys.to_vec(),
            gone_servers,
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
        if self.is_gone(repo) {
            return self.add_gone(ctx, repo, known, took.read_cold_next, one);
        }
        match read {
            Ok(mut got) => {
                got.drop_cut();
                one.prs = got.pictures.len();
                Self::persist_probe(ctx, repo, &got);
                self.take(&repo.name, got);
                if let Some(line) = Faillog::of(repo.name.as_str()).worked(ctx.conn, ctx.now) {
                    log::action(&line);
                    self.worked.push(repo.name.to_string());
                }
            }
            Err(err @ Error::TimedOut { .. }) => {
                if took.read_cold_next {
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
                if took.read_cold_next {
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

    fn is_gone(&self, repo: &settings::Repo) -> bool {
        self.gone_servers
            .iter()
            .any(|host| host == repo.host_or_default())
    }

    fn add_gone(
        &mut self,
        ctx: &mut Ctx,
        repo: &settings::Repo,
        known: &[prw_types::PrNumber],
        read_cold_next: bool,
        mut one: RepoRead,
    ) {
        if read_cold_next {
            ProbeCache::mark_force_full(ctx.conn, repo.name.as_str());
        }
        let why = Servers::why(repo.host_or_default());
        one.network = true;
        one.skipped = Some(why.clone());
        self.unread.extend(
            known
                .iter()
                .map(|number| (repo.name.to_string(), *number, why.clone())),
        );
        self.unread_failed.push(FailedRepo {
            repo: repo.name.to_string(),
            why: why.clone(),
            network: true,
        });
        self.skipped.push((repo.name.to_string(), why));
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

    fn take(&mut self, repo: &prw_types::RepoName, got: Got) {
        self.found.extend(got.pictures);
        self.names.extend(got.names);
        if let Some(sha) = got.main_sha {
            self.main_shas.insert(repo.to_string(), sha);
        }
        self.main_runs.insert(repo.to_string(), got.main_runs);
        self.branches.insert(repo.to_string(), got.branches);
        if let Some(why) = got.branches_cut {
            self.branches_cut.insert(repo.to_string(), why);
        }
        for (number, why) in got.cut {
            log::action(&format!(
                "{repo}#{number}: GitHub's answer was not whole ({why}): it waits for the next check"
            ));
            self.unread.push((repo.to_string(), number, why.clone()));
            self.cut.push(CutRead {
                pr: PrKey::new(repo.clone(), number),
                why,
            });
        }
    }

    pub fn finish(&mut self, ctx: &mut Ctx, repos: &[settings::Repo]) {
        self.before = self
            .found
            .iter()
            .filter_map(|picture| {
                let kept = ctx.pictures.kept(ctx.conn, &picture.key)?;
                Some((picture.key.clone(), (*kept).clone()))
            })
            .collect();
        CutRead::forget_read_whole(ctx.conn, &self.found).or_log("cut-read del");
        for cut in &self.cut {
            cut.keep(ctx.conn).or_log("cut-read put");
        }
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
        let cut_prs = self.cut_prs();
        let mut round = ctx.round(repos, &unread, &mut self.found);
        round.cut_prs = &cut_prs;
        round.main_shas = &self.main_shas;
        round.run(Place::Read);
        self.main = Reads::of(&self.main_runs, &unread).check(ctx.conn, repos, ctx.now);
        let mut round = ctx.round(repos, &unread, &mut self.found);
        round.cut_prs = &cut_prs;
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

    pub fn cut_prs(&self) -> Vec<PrKey> {
        self.cut.iter().map(|cut| cut.pr.clone()).collect()
    }

    fn keep_unread(&mut self, now: i64) {
        for picture in &mut self.found {
            picture.merge_facts.head_at = now;
            let Some(before) = self.before.get(&picture.key) else {
                continue;
            };
            picture.merge_facts.not_compared = before.merge_facts.not_compared;
            let same_head = picture.head == before.head;
            if same_head && before.merge_facts.head_at > 0 {
                picture.merge_facts.head_at = before.merge_facts.head_at;
            }
            if picture.flags.unsure && (same_head || picture.mine) {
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
            slack: JiraStep::skipped("off"),
            main: self.main,
            gone_servers: self.gone_servers,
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
