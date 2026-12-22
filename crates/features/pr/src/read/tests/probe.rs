use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prw_core::githost::remotepr::{RemotePr, Talk};
use prw_core::githost::{
    CheckRun, CommitAuthor, Compared, ContextSign, Detail, Edit, EndedPr, Facts, GitHost,
    HostComment, HostReview, Inline, Keyed, LineComment, MainRuns, MainRunsSign, MergeMethod,
    MergedReview, OpenPr, Posted, PrBatch, PrSign, PrState, RepoDocument, RepoProbe, ReviewEvent,
    RunFilter, RunJob, SignInRefused, Standing, Summary, Thread, ThreadSign, ThreadTalk, Unread,
    VisibleRepo, WorkflowRun, Wrote,
};
use prw_core::login::LoginCache;
use prw_core::reach::Reach;
use prw_core::spans::Spans;
use prw_core::table::Who;
use prw_core::tokens::TokenPlace;
use prw_core::HostError;
use prw_store::check::{AutoBranch, AutoWork};
use prw_store::keep::{Keep, NAMES_KEPT};
use prw_store::loginnote::LoginNote;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::clocks::{Clock, Sleeping};
use prw_types::commitsha::CommitSha;
use prw_types::prkey::PrKey;
use prw_types::reposlug::RepoSlug;
use prw_types::settings;
use prw_types::statedir::StateDir;
use prw_types::{GitLogin, PrNumber, TicketKey};
use serde_json::{json, Value};
use testkit::Whole;

use super::probe::{ProbePlan, RepoProbeCache, RepoStamp, ReusedPr, PR_SIGN, REPO_PROBE};
use super::Repos;
use crate::compare::KeptCompare;
use crate::engine::{Ctx, PR};
use crate::event::PrEvent;
use crate::mainred::Main;
use crate::picture::{BranchState, Picture};
use crate::pictures::Pictures;
use crate::pr::Pr;
use crate::register;
use crate::request::PullRequest;
use prw_types::fresh_dir;

const MAIN_OID: &str = "aaaa111122223333444455556666777788889999";
const MAIN_OID_TWO: &str = "bbbb111122223333444455556666777788889999";
const HEAD_OID: &str = "cccc111122223333444455556666777788889999";
const HEAD_OID_TWO: &str = "dddd222222223333444455556666777788889999";
const BASE_OID: &str = "eeee111122223333444455556666777788889999";

type ProbeHandler = Box<
    dyn Fn(&settings::Repo, &[PrNumber], &[PrNumber], Duration) -> Result<RepoProbe, HostError>
        + Send
        + Sync,
>;
type DocHandler = Box<
    dyn Fn(&settings::Repo, &[PrNumber], &[TicketKey], Duration) -> Result<RepoDocument, HostError>
        + Send
        + Sync,
>;
type PrsHandler =
    Box<dyn Fn(&settings::Repo, &[PrNumber], Duration) -> Result<PrBatch, HostError> + Send + Sync>;
type BranchesHandler = Box<
    dyn Fn(&settings::Repo, &[TicketKey], Duration) -> Result<Vec<String>, HostError> + Send + Sync,
>;
type BehindHandler =
    Box<dyn Fn(&settings::Repo, &str, &str, Duration) -> Result<Compared, HostError> + Send + Sync>;
type BranchTipsHandler = Box<
    dyn Fn(&settings::Repo, &[String], Duration) -> Result<Vec<Keyed<String, CommitSha>>, HostError>
        + Send
        + Sync,
>;

#[derive(Default)]
struct ProbeHost {
    probe_calls: AtomicUsize,
    doc_calls: AtomicUsize,
    prs_calls: AtomicUsize,
    branches_calls: AtomicUsize,
    behind_calls: AtomicUsize,
    last_prs: Mutex<Vec<PrNumber>>,
    last_branches_limit: Mutex<Option<Duration>>,
    on_probe: Option<ProbeHandler>,
    on_doc: Option<DocHandler>,
    on_prs: Option<PrsHandler>,
    on_branches: Option<BranchesHandler>,
    on_behind: Option<BehindHandler>,
    on_branch_tips: Option<BranchTipsHandler>,
    login: Option<Result<GitLogin, Unread>>,
}

impl ProbeHost {
    fn with_probe(
        mut self,
        f: impl Fn(&settings::Repo, &[PrNumber], &[PrNumber], Duration) -> Result<RepoProbe, HostError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.on_probe = Some(Box::new(f));
        self
    }

    fn with_doc(
        mut self,
        f: impl Fn(
                &settings::Repo,
                &[PrNumber],
                &[TicketKey],
                Duration,
            ) -> Result<RepoDocument, HostError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.on_doc = Some(Box::new(f));
        self
    }

    fn with_prs(
        mut self,
        f: impl Fn(&settings::Repo, &[PrNumber], Duration) -> Result<PrBatch, HostError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.on_prs = Some(Box::new(f));
        self
    }

    fn with_branches(
        mut self,
        f: impl Fn(&settings::Repo, &[TicketKey], Duration) -> Result<Vec<String>, HostError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.on_branches = Some(Box::new(f));
        self
    }

    fn with_behind(
        mut self,
        f: impl Fn(&settings::Repo, &str, &str, Duration) -> Result<Compared, HostError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.on_behind = Some(Box::new(f));
        self
    }

    fn with_branch_tips(
        mut self,
        f: impl Fn(
                &settings::Repo,
                &[String],
                Duration,
            ) -> Result<Vec<Keyed<String, CommitSha>>, HostError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        self.on_branch_tips = Some(Box::new(f));
        self
    }

    fn with_login(mut self, unread: Unread) -> Self {
        self.login = Some(Err(unread));
        self
    }

    fn signed_in_as(mut self, name: &str) -> Self {
        self.login = Some(Ok(name.parse().unwrap()));
        self
    }

    fn probe_calls(&self) -> usize {
        self.probe_calls.load(Ordering::SeqCst)
    }

    fn doc_calls(&self) -> usize {
        self.doc_calls.load(Ordering::SeqCst)
    }

    fn prs_calls(&self) -> usize {
        self.prs_calls.load(Ordering::SeqCst)
    }

    fn branches_calls(&self) -> usize {
        self.branches_calls.load(Ordering::SeqCst)
    }

    fn behind_calls(&self) -> usize {
        self.behind_calls.load(Ordering::SeqCst)
    }

    fn last_prs(&self) -> Vec<PrNumber> {
        self.last_prs.lock().unwrap().clone()
    }

    fn last_branches_limit(&self) -> Option<Duration> {
        *self.last_branches_limit.lock().unwrap()
    }
}

impl GitHost for ProbeHost {
    fn commits(&self, _: &settings::Repo, _: PrNumber) -> Result<Vec<CommitAuthor>, HostError> {
        unreachable!()
    }
    fn facts(&self, _: &settings::Repo, _: PrNumber) -> Result<Facts, HostError> {
        unreachable!()
    }
    fn standing(&self, _: &settings::Repo, _: PrNumber, _: &str) -> Result<Standing, HostError> {
        unreachable!()
    }
    fn review_off(&self, _: &settings::Repo, _: PrNumber, _: &str) -> bool {
        unreachable!()
    }
    fn compare(
        &self,
        _: &settings::Repo,
        _: PrNumber,
        _: &CommitSha,
        _: &CommitSha,
    ) -> Result<String, HostError> {
        unreachable!()
    }
    fn state(&self, _: &settings::Repo, _: PrNumber) -> PrState {
        unreachable!()
    }
    fn threads(&self, _: &settings::Repo, _: PrNumber) -> Result<Vec<Thread>, HostError> {
        unreachable!()
    }
    fn diff(&self, _: &settings::Repo, _: PrNumber) -> Result<String, HostError> {
        unreachable!()
    }
    fn files(&self, _: &settings::Repo, _: PrNumber) -> Result<Vec<String>, HostError> {
        unreachable!()
    }
    fn thread_starter(&self, _: &settings::Repo, _: &str) -> Result<Option<GitLogin>, HostError> {
        unreachable!()
    }
    fn comment_author(&self, _: &settings::Repo, _: &str) -> Result<Option<GitLogin>, HostError> {
        unreachable!()
    }
    fn job_log(&self, _: &settings::Repo, _: &str) -> Result<String, HostError> {
        unreachable!()
    }
    fn failed_runs(&self, _: &settings::Repo, _: &CommitSha) -> Result<Vec<String>, HostError> {
        unreachable!()
    }
    fn merged_reviews(&self, _: &settings::Repo, _: &str) -> Result<Vec<MergedReview>, HostError> {
        unreachable!()
    }
    fn failed_checks(&self, _: &settings::Repo, _: &str) -> Result<u64, HostError> {
        unreachable!()
    }
    fn my_teams(&self, _: &settings::Repo) -> Result<Vec<String>, HostError> {
        Ok(Vec::new())
    }
    fn open_numbers(&self, _: &settings::Repo, _: Duration) -> Result<Vec<PrNumber>, HostError> {
        unreachable!()
    }
    fn repo_document(
        &self,
        repo: &settings::Repo,
        numbers: &[PrNumber],
        keys: &[TicketKey],
        limit: Duration,
    ) -> Result<RepoDocument, HostError> {
        self.doc_calls.fetch_add(1, Ordering::SeqCst);
        let handler = self.on_doc.as_ref().expect("unexpected repo_document call");
        handler(repo, numbers, keys, limit)
    }
    fn repo_probe(
        &self,
        repo: &settings::Repo,
        numbers: &[PrNumber],
        merged: &[PrNumber],
        limit: Duration,
    ) -> Result<RepoProbe, HostError> {
        self.probe_calls.fetch_add(1, Ordering::SeqCst);
        let handler = self.on_probe.as_ref().expect("unexpected repo_probe call");
        handler(repo, numbers, merged, limit)
    }
    fn prs(
        &self,
        repo: &settings::Repo,
        numbers: &[PrNumber],
        limit: Duration,
    ) -> Result<PrBatch, HostError> {
        self.prs_calls.fetch_add(1, Ordering::SeqCst);
        *self.last_prs.lock().unwrap() = numbers.to_vec();
        let handler = self.on_prs.as_ref().expect("unexpected prs call");
        handler(repo, numbers, limit)
    }
    fn branch_tips(
        &self,
        repo: &settings::Repo,
        names: &[String],
        limit: Duration,
    ) -> Result<Vec<Keyed<String, CommitSha>>, HostError> {
        let handler = self
            .on_branch_tips
            .as_ref()
            .expect("unexpected branch_tips call");
        handler(repo, names, limit)
    }
    fn behind(
        &self,
        repo: &settings::Repo,
        tip: &str,
        head: &str,
        limit: Duration,
    ) -> Result<Compared, HostError> {
        self.behind_calls.fetch_add(1, Ordering::SeqCst);
        let handler = self.on_behind.as_ref().expect("unexpected behind call");
        handler(repo, tip, head, limit)
    }
    fn talk(&self, _: &settings::Repo, _: PrNumber) -> Result<Talk, HostError> {
        unreachable!()
    }
    fn reviews(&self, _: &settings::Repo, _: PrNumber) -> Result<Vec<HostReview>, HostError> {
        unreachable!()
    }
    fn conversation(&self, _: &settings::Repo, _: PrNumber) -> Result<Vec<HostComment>, HostError> {
        unreachable!()
    }
    fn line_comments(
        &self,
        _: &settings::Repo,
        _: PrNumber,
    ) -> Result<Vec<LineComment>, HostError> {
        unreachable!()
    }
    fn posted(&self, _: &settings::Repo, _: PrNumber) -> Result<Posted, HostError> {
        unreachable!()
    }
    fn summary(&self, _: &settings::Repo, _: PrNumber) -> Result<Summary, HostError> {
        unreachable!()
    }
    fn detail(&self, _: &settings::Repo, _: PrNumber) -> Result<Detail, HostError> {
        unreachable!()
    }
    fn thread_talk(&self, _: &settings::Repo, _: &str) -> Result<Option<ThreadTalk>, HostError> {
        unreachable!()
    }
    fn check_runs(&self, _: &settings::Repo, _: &str) -> Result<Vec<CheckRun>, HostError> {
        unreachable!()
    }
    fn open_prs(&self, _: &settings::Repo) -> Result<Vec<OpenPr>, HostError> {
        unreachable!()
    }
    fn search_prs(
        &self,
        _: &settings::Repo,
        _: &str,
        _: Option<String>,
    ) -> Result<Vec<OpenPr>, HostError> {
        unreachable!()
    }
    fn workflow_runs(
        &self,
        _: &settings::Repo,
        _: &RunFilter,
    ) -> Result<Vec<WorkflowRun>, HostError> {
        unreachable!()
    }
    fn run_jobs(
        &self,
        _: &settings::Repo,
        _: &str,
        _: Option<u32>,
    ) -> Result<Vec<RunJob>, HostError> {
        unreachable!()
    }
    fn repo_comments(&self, _: &settings::Repo, _: u32) -> Result<Vec<LineComment>, HostError> {
        unreachable!()
    }
    fn visible(&self, _: &str) -> Result<Vec<VisibleRepo>, HostError> {
        unreachable!()
    }
    fn my_ended(&self, _: &str, _: Option<String>) -> Result<Vec<EndedPr>, HostError> {
        unreachable!()
    }
    fn note(&self, _: &settings::Repo, _: PrNumber, _: &str) -> Wrote {
        unreachable!()
    }
    fn comment(&self, _: &settings::Repo, _: PrNumber, _: &str) -> Wrote {
        unreachable!()
    }
    fn comment_once(&self, _: &settings::Repo, _: PrNumber, _: &str) -> Wrote {
        unreachable!()
    }
    fn reply(&self, _: &settings::Repo, _: PrNumber, _: &str, _: &str) -> Wrote {
        unreachable!()
    }
    fn edit(&self, _: &settings::Repo, _: PrNumber, _: &Edit) -> Wrote {
        unreachable!()
    }
    fn set_base(&self, _: &settings::Repo, _: PrNumber, _: &str) -> Wrote {
        unreachable!()
    }
    fn approve(&self, _: &settings::Repo, _: PrNumber, _: &CommitSha) -> Wrote {
        unreachable!()
    }
    fn review(
        &self,
        _: &settings::Repo,
        _: PrNumber,
        _: ReviewEvent,
        _: &CommitSha,
        _: &str,
        _: &[Inline],
    ) -> Wrote {
        unreachable!()
    }
    fn edit_review(&self, _: &settings::Repo, _: PrNumber, _: &str, _: &str) -> Wrote {
        unreachable!()
    }
    fn dismiss(&self, _: &settings::Repo, _: PrNumber, _: &str, _: &str) -> Wrote {
        unreachable!()
    }
    fn hide_review(&self, _: &settings::Repo, _: PrNumber, _: &str) -> Wrote {
        unreachable!()
    }
    fn fold_notes_after_merge(&self, _: &settings::Repo, _: PrNumber) -> Result<(), HostError> {
        unreachable!()
    }
    fn fold_old_reviews(&self, _: &settings::Repo, _: PrNumber, _: &str) -> Result<(), HostError> {
        unreachable!()
    }
    fn ready(&self, _: &settings::Repo, _: PrNumber) -> Wrote {
        unreachable!()
    }
    fn merge(&self, _: &settings::Repo, _: PrNumber, _: MergeMethod, _: &CommitSha) -> Wrote {
        unreachable!()
    }
    fn request_reviewers(&self, _: &settings::Repo, _: PrNumber, _: &[GitLogin]) -> Wrote {
        unreachable!()
    }
    fn remove_reviewers(&self, _: &settings::Repo, _: PrNumber, _: &[GitLogin]) -> Wrote {
        unreachable!()
    }
    fn minimize(&self, _: &settings::Repo, _: &str) -> Wrote {
        unreachable!()
    }
    fn delete_comment(&self, _: &settings::Repo, _: &str) -> Wrote {
        unreachable!()
    }
    fn edit_comment(&self, _: &settings::Repo, _: &str, _: &str) -> Wrote {
        unreachable!()
    }
    fn edit_inline(&self, _: &settings::Repo, _: &str, _: &str) -> Wrote {
        unreachable!()
    }
    fn resolve(&self, _: &settings::Repo, _: &str) -> Wrote {
        unreachable!()
    }
    fn rerun_failed(&self, _: &settings::Repo, _: &str) -> Wrote {
        unreachable!()
    }
    fn branches_named(&self, _: &settings::Repo, _: &TicketKey) -> Result<Vec<String>, HostError> {
        unreachable!()
    }
    fn branches(&self, _: &settings::Repo, _: &[TicketKey]) -> Result<Vec<String>, HostError> {
        unreachable!()
    }
    fn branches_within(
        &self,
        repo: &settings::Repo,
        keys: &[TicketKey],
        limit: Duration,
    ) -> Result<Vec<String>, HostError> {
        self.branches_calls.fetch_add(1, Ordering::SeqCst);
        *self.last_branches_limit.lock().unwrap() = Some(limit);
        let handler = self
            .on_branches
            .as_ref()
            .expect("unexpected branches_within call");
        handler(repo, keys, limit)
    }
    fn open_prs_on(&self, _: &settings::Repo, _: &str) -> Result<Vec<String>, HostError> {
        unreachable!()
    }
    fn open_pr_on(&self, _: &settings::Repo, _: &str) -> Result<Option<String>, HostError> {
        unreachable!()
    }
    fn base_merged(&self, _: &settings::Repo, _: &str) -> Result<bool, HostError> {
        unreachable!()
    }
    fn delete_branch(&self, _: &settings::Repo, _: &str) -> Wrote {
        unreachable!()
    }
    fn create_pr(&self, _: &settings::Repo, _: &str, _: &str, _: &str, _: &Path, _: bool) -> Wrote {
        unreachable!()
    }
    fn merged_under(
        &self,
        _: &settings::Repo,
        _: &str,
        _: &str,
    ) -> Result<Option<(PrNumber, CommitSha)>, HostError> {
        unreachable!()
    }
    fn merged_into(
        &self,
        _: &settings::Repo,
        _: &str,
    ) -> Result<Vec<(PrNumber, CommitSha)>, HostError> {
        unreachable!()
    }
    fn code_holds(&self, _: &settings::Repo, _: &str) -> Result<bool, HostError> {
        unreachable!()
    }
    fn clone_repo(&self, _: &settings::Repo, _: &str) -> Result<(), prw_core::process::Failed> {
        unreachable!()
    }
    fn file_since(
        &self,
        _: &str,
        _: &RepoSlug,
        _: &str,
        _: Option<String>,
    ) -> Result<(Option<String>, String), HostError> {
        unreachable!()
    }
    fn login(&self, _: &str) -> Result<GitLogin, Unread> {
        self.login.clone().expect("unexpected login call")
    }
    fn unreadable(&self, _: &str, _: &RepoSlug) -> Option<Unread> {
        unreachable!()
    }
    fn quick_login(&self, _: &str) -> Result<Option<GitLogin>, prw_core::process::Failed> {
        unreachable!()
    }
    fn quick_repo(&self, _: &str, _: &RepoSlug) -> Result<(), prw_core::process::Failed> {
        unreachable!()
    }
    fn signed_in(&self, _: &str) -> bool {
        unreachable!()
    }
    fn unreachable(&self, _: &str) -> bool {
        false
    }
    fn sign_in(&self, _: &str, _: &str) -> Result<GitLogin, SignInRefused> {
        unreachable!()
    }
    fn credential(&self, _: &str) -> Option<String> {
        unreachable!()
    }
    fn token_place(&self, _: &str) -> TokenPlace {
        unreachable!()
    }
    fn token_page(&self, _: &str, _: &str) -> String {
        unreachable!()
    }
}

struct Sandbox {
    dir: std::path::PathBuf,
    state_dir: StateDir,
    conn: store::Db,
    reg: Registry,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let dir = fresh_dir(&format!("prw-probe-{name}"));
        let state_dir = StateDir::new(&dir);
        let conn = store::open(&state_dir.db()).unwrap();
        let mut reg = Registry::default();
        register(&mut reg);
        Self {
            dir,
            state_dir,
            conn,
            reg,
        }
    }

    fn ctx(&mut self, now: i64) -> Ctx<'_> {
        Ctx {
            conn: &mut self.conn,
            state_dir: &self.state_dir,
            reg: &self.reg,
            now,
            settings: prw_core::config::Settings::of(&self.state_dir),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            pictures: crate::pictureshelf::PictureShelf::new(),
        }
    }

    fn read(
        &mut self,
        now: i64,
        host: &dyn GitHost,
        repos: &[settings::Repo],
        keys: &[TicketKey],
        finish: bool,
    ) -> Repos {
        self.read_clocked(now, host, repos, keys, finish, None)
    }

    fn read_as_nobody(&mut self, now: i64, host: &ProbeHost) -> Repos {
        let logins = Repos::resolve_logins(&self.conn, vec![nobodys_orders()], Some(host), now);
        let state_dir = self.state_dir.clone();
        let mut ctx = self.ctx(now);
        Repos::read_with_keys(&mut ctx, &state_dir, &logins, Some(host), &[]).unwrap()
    }

    fn read_clocked(
        &mut self,
        now: i64,
        host: &dyn GitHost,
        repos: &[settings::Repo],
        keys: &[TicketKey],
        finish: bool,
        clock: Option<&dyn Clock>,
    ) -> Repos {
        let state_dir = self.state_dir.clone();
        let mut ctx = self.ctx(now);
        let mut read =
            Repos::read_with_clock(&mut ctx, &state_dir, repos, Some(host), keys, clock).unwrap();
        if finish {
            read.finish(&mut ctx, repos);
        }
        read
    }

    fn read_and_keep(&mut self, now: i64, host: &dyn GitHost, repos: &[settings::Repo]) -> Repos {
        let read = self.read(now, host, repos, &[], true);
        let mut ctx = self.ctx(now);
        Pictures::of(&read.found)
            .apply_beside(&mut ctx, &HashSet::new())
            .unwrap();
        read
    }

    fn sign_of(&self, number: u64) -> Option<String> {
        Keep::on(&self.conn)
            .note_get(PR_SIGN, &format!("orders#{number}"))
            .unwrap()
    }

    fn read_time_of(&self, number: u64) -> Option<i64> {
        Keep::on(&self.conn)
            .picture_at(PR, &format!("orders#{number}"))
            .unwrap()
    }

    fn stamp(&self) -> RepoStamp {
        let text = Keep::on(&self.conn)
            .note_get(REPO_PROBE, "orders")
            .unwrap()
            .unwrap();
        serde_json::from_str(&text).unwrap()
    }
}

struct StepClock {
    base: Instant,
    at_ms: Mutex<u64>,
    begun: Mutex<Vec<(Instant, u64)>>,
}

impl StepClock {
    fn new() -> Self {
        Self {
            base: prw_types::clock::begin(),
            at_ms: Mutex::new(0),
            begun: Mutex::new(Vec::new()),
        }
    }

    fn advance(&self, by: Duration) {
        *self.at_ms.lock().unwrap() += u64::try_from(by.as_millis()).unwrap();
    }
}

impl Clock for StepClock {
    fn now(&self) -> i64 {
        1_800_000_000
    }

    fn begin(&self) -> Instant {
        let mut begun = self.begun.lock().unwrap();
        let at = self.base + Duration::from_nanos(u64::try_from(begun.len()).unwrap());
        begun.push((at, *self.at_ms.lock().unwrap()));
        at
    }

    fn elapsed(&self, since: Instant) -> f64 {
        let now = *self.at_ms.lock().unwrap();
        let begun = self.begun.lock().unwrap();
        begun
            .iter()
            .find(|(at, _)| *at == since)
            .map_or(0.0, |(_, from)| {
                Duration::from_millis(now - from).as_secs_f64()
            })
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        Box::pin(std::future::ready(()))
    }
}

struct MovedRepo {
    old: Vec<PrSign>,
    moved: Vec<PrSign>,
    main_runs: MainRunsSign,
}

impl MovedRepo {
    fn seed(sb: &mut Sandbox, now: i64, count: u64) -> MovedRepo {
        cache_teams(&sb.conn, now, &[]);
        let old: Vec<PrSign> = (1..=count).map(base_sign).collect();
        for sign in &old {
            seed_open_pr(
                sb,
                now,
                &base_picture(sign.number.get(), "ann"),
                &sign.fingerprint(),
            );
        }
        let main_runs = base_main_runs();
        seed_warm_repo(
            &sb.conn,
            "orders",
            &RepoStamp {
                pushed_at: Some("2026-12-20T00:00:00Z".into()),
                open: old.iter().map(|sign| sign.number).collect(),
                ticket_keys: Vec::new(),
                branches: Vec::new(),
                main_runs: main_runs.fingerprint(),
                teams: Some(Vec::new()),
                force_full: false,
            },
            "2026-12-19T23:59:00Z",
        );
        let moved = old
            .iter()
            .map(|sign| PrSign {
                updated_at: "2026-12-20T02:00:00Z".into(),
                ..sign.clone()
            })
            .collect();
        MovedRepo {
            old,
            moved,
            main_runs,
        }
    }

    fn probe(signs: &[PrSign], main_runs: &MainRunsSign) -> RepoProbe {
        RepoProbe {
            main: "main".into(),
            main_sha: MAIN_OID.parse().ok(),
            pushed_at: "2026-12-20T00:00:00Z".into(),
            open: signs.iter().map(|sign| sign.number).collect(),
            main_runs: main_runs.clone(),
            prs: signs
                .iter()
                .map(|sign| (sign.number, sign.clone()))
                .collect(),
            merged_tips: HashMap::new(),
        }
    }

    fn answered(&self) -> RepoProbe {
        Self::probe(&self.moved, &self.main_runs)
    }

    fn read_batch(numbers: &[PrNumber]) -> PrBatch {
        let nodes: Vec<Value> = numbers
            .iter()
            .map(|number| pr_node(number.get(), &format!("Read {}", number.get())))
            .collect();
        batch_of(&nodes)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn orders() -> settings::Repo {
    settings::Repo {
        me: Some("me".parse().unwrap()),
        ..settings::Repo::at("", "acme/orders".parse().unwrap())
    }
}

fn cache_teams(conn: &store::Db, now: i64, teams: &[&str]) {
    Keep::on(conn)
        .note_put(
            "github_teams",
            "github.com",
            &json!({"at": now, "teams": teams}).to_string(),
        )
        .unwrap();
}

fn pr_node(number: u64, title: &str) -> Value {
    let mut node = Whole::pr();
    node["number"] = json!(number);
    node["title"] = json!(title);
    node["headRefOid"] = json!(HEAD_OID);
    node["baseRefName"] = json!("main");
    node
}

fn batch_of(nodes: &[Value]) -> PrBatch {
    PrBatch {
        main: "main".into(),
        main_sha: MAIN_OID.parse().ok(),
        prs: nodes
            .iter()
            .map(|node| Keyed {
                key: PrNumber::new(node["number"].as_u64().unwrap()),
                result: Ok(Some(RemotePr::read(node).expect("a whole node"))),
            })
            .collect(),
    }
}

fn base_sign(number: u64) -> PrSign {
    PrSign {
        number: PrNumber::new(number),
        updated_at: "2026-12-20T00:00:00Z".into(),
        head_ref_oid: HEAD_OID.into(),
        base_ref_name: "main".into(),
        base_ref_oid: BASE_OID.into(),
        mergeable: "MERGEABLE".into(),
        merge_state_status: "CLEAN".into(),
        review_decision: "REVIEW_REQUIRED".into(),
        threads_total: 1,
        threads: vec![ThreadSign {
            id: "T1".into(),
            is_resolved: false,
            is_outdated: false,
            comments_total: 1,
        }],
        contexts_total: 1,
        contexts: vec![ContextSign {
            kind: "CheckRun".into(),
            name: "test".into(),
            status: "COMPLETED".into(),
            conclusion: "SUCCESS".into(),
            state: String::new(),
        }],
        ..Default::default()
    }
}

fn base_main_runs() -> MainRunsSign {
    MainRunsSign {
        oid: MAIN_OID.into(),
        rollup_state: "SUCCESS".into(),
        contexts_total: 1,
        contexts: vec![ContextSign {
            kind: "CheckRun".into(),
            name: "build".into(),
            status: "COMPLETED".into(),
            conclusion: "SUCCESS".into(),
            state: String::new(),
        }],
    }
}

fn seed_open_pr(sb: &mut Sandbox, now: i64, pic: &Picture, sign_fp: &str) {
    let mut ctx = sb.ctx(now);
    PullRequest::first_seen(&mut ctx, &pic.key, PrEvent::SeenDraft, Pr::Draft).unwrap();
    let pr = PullRequest::load(&ctx, &pic.key).unwrap();
    pr.enter(&mut ctx, Pr::InReview, Who::App, "open").unwrap();
    let facts = serde_json::to_string(pic).unwrap();
    Keep::on(ctx.conn)
        .put_picture(PR, &pic.key, now - 60, &facts)
        .unwrap();
    Keep::on(ctx.conn)
        .note_put(PR_SIGN, &pic.key, sign_fp)
        .unwrap();
}

fn seed_warm_repo(conn: &store::Db, repo: &str, stamp: &RepoStamp, main_read_at: &str) {
    Keep::on(conn)
        .note_put(REPO_PROBE, repo, &serde_json::to_string(stamp).unwrap())
        .unwrap();
    Keep::on(conn)
        .note_put(
            "main-ci",
            repo,
            &json!({
                "state": "green",
                "sha": "aaaa111",
                "commit": MAIN_OID,
                "failing": [],
                "running": 0,
                "going": [],
                "redSince": null,
                "readAt": main_read_at,
                "error": null
            })
            .to_string(),
        )
        .unwrap();
}

fn base_picture(number: u64, author: &str) -> Picture {
    Picture {
        key: format!("orders#{number}"),
        author: author.into(),
        mine: author == "me",
        head: HEAD_OID.parse().ok(),
        base: "main".into(),
        main: "main".into(),
        merge_state: "CLEAN".into(),
        ..Picture::default()
    }
}

#[test]
fn quiet_round_probes_once_reuses_pictures_touches_picture_at_and_keeps_names() {
    let mut sb = Sandbox::new("quiet");
    let now = 1_800_000_000;
    let repos = [orders()];
    cache_teams(&sb.conn, now, &[]);
    let sign = base_sign(7);
    let pic = base_picture(7, "ann");
    seed_open_pr(&mut sb, now, &pic, &sign.fingerprint());
    let ann: GitLogin = "ann".parse().unwrap();
    Keep::on(&sb.conn)
        .put_names(&[(ann.clone(), "Ann Dev".into())], now - NAMES_KEPT - 10)
        .unwrap();
    let main_runs = base_main_runs();
    let stamp = RepoStamp {
        pushed_at: Some("2026-12-20T00:00:00Z".into()),
        open: vec![PrNumber::new(7)],
        ticket_keys: Vec::new(),
        branches: Vec::new(),
        main_runs: main_runs.fingerprint(),
        teams: Some(Vec::new()),
        force_full: false,
    };
    seed_warm_repo(&sb.conn, "orders", &stamp, "2026-12-19T23:59:00Z");

    let host = ProbeHost::default().with_probe(move |_, _, _, _| {
        let mut prs = HashMap::new();
        prs.insert(PrNumber::new(7), sign.clone());
        Ok(RepoProbe {
            main: "main".into(),
            main_sha: MAIN_OID.parse().ok(),
            pushed_at: "2026-12-20T00:00:00Z".into(),
            open: vec![PrNumber::new(7)],
            main_runs: main_runs.clone(),
            prs,
            merged_tips: HashMap::new(),
        })
    });

    let read = sb.read(now, &host, &repos, &[], true);
    let mut ctx = sb.ctx(now);
    Keep::on(ctx.conn).put_names(&read.names, ctx.now).unwrap();
    Pictures::of(&read.found)
        .apply_beside(&mut ctx, &HashSet::new())
        .unwrap();

    assert_eq!(host.probe_calls(), 1);
    assert_eq!(host.doc_calls(), 0);
    assert_eq!(host.prs_calls(), 0);
    assert_eq!(host.branches_calls(), 0);
    assert_eq!(read.found.len(), 1);
    assert_eq!(read.found[0].key, "orders#7");
    assert_eq!(
        Keep::on(ctx.conn).picture_at(PR, "orders#7").unwrap(),
        Some(now)
    );
    assert_eq!(
        Keep::on(ctx.conn).name_of(&ann).unwrap().as_deref(),
        Some("Ann Dev")
    );
}

#[test]
fn a_reused_pr_knows_what_it_ran_only_when_the_look_saw_all_its_checks() {
    let number = PrNumber::new(7);
    for (checks, ran) in [(100, Some(vec!["test".to_string()])), (101, None)] {
        let sign = PrSign {
            contexts_total: checks,
            ..base_sign(7)
        };
        assert_eq!(ReusedPr::probed(number, &sign).ran, ran, "{checks} checks");
    }
    assert_eq!(ReusedPr::kept(number).ran, None);
}

fn seed_quiet(sb: &mut Sandbox, now: i64, sign: &PrSign, main_runs: &MainRunsSign) {
    cache_teams(&sb.conn, now, &[]);
    let picture = base_picture(sign.number.get(), "ann");
    seed_open_pr(sb, now, &picture, &sign.fingerprint());
    seed_warm_repo(
        &sb.conn,
        "orders",
        &RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![sign.number],
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        },
        "2026-12-19T23:59:00Z",
    );
}

#[test]
fn a_pr_with_exactly_100_checks_and_an_equal_sign_is_reused() {
    let mut sb = Sandbox::new("checks-100");
    let now = 1_800_000_000;
    let sign = PrSign {
        contexts_total: 100,
        ..base_sign(7)
    };
    let main_runs = base_main_runs();
    seed_quiet(&mut sb, now, &sign, &main_runs);
    let probed = MovedRepo::probe(&[sign], &main_runs);
    let host = ProbeHost::default().with_probe(move |_, _, _, _| Ok(probed.clone()));

    let read = sb.read(now, &host, &[orders()], &[], false);

    assert_eq!(host.probe_calls(), 1);
    assert_eq!(host.doc_calls(), 0);
    assert_eq!(host.prs_calls(), 0);
    assert_eq!(read.found.len(), 1);
}

#[test]
fn main_with_more_than_100_checks_is_read_though_its_sign_is_equal() {
    let now = 1_800_000_000;
    for (checks, reads) in [(100, 0), (101, 1)] {
        let mut sb = Sandbox::new(&format!("main-checks-{checks}"));
        let sign = base_sign(7);
        let main_runs = MainRunsSign {
            contexts_total: checks,
            ..base_main_runs()
        };
        seed_quiet(&mut sb, now, &sign, &main_runs);
        let probed = MovedRepo::probe(&[sign], &main_runs);
        let host = ProbeHost::default()
            .with_probe(move |_, _, _, _| Ok(probed.clone()))
            .with_doc(|_, numbers, _, _| {
                assert_eq!(numbers, &[]);
                Ok(RepoDocument {
                    open: vec![PrNumber::new(7)],
                    batch: PrBatch::default(),
                    branches: Vec::new(),
                    main_runs: MainRuns(Ok(Vec::new())),
                })
            });

        let _ = sb.read(now, &host, &[orders()], &[], false);

        assert_eq!(host.doc_calls(), reads, "{checks} checks");
        assert_eq!(host.prs_calls(), 0, "{checks} checks");
    }
}

#[test]
fn moved_pr_reads_only_that_pr_in_full_and_reuses_others() {
    struct SignMutation {
        label: &'static str,
        apply: fn(&mut PrSign),
        full: bool,
    }

    let mutations = [
        SignMutation {
            label: "updated_at",
            apply: |s| {
                s.updated_at = "2026-12-20T02:00:00Z".into();
            },
            full: true,
        },
        SignMutation {
            label: "head_oid",
            apply: |s| {
                s.head_ref_oid = HEAD_OID_TWO.into();
            },
            full: true,
        },
        SignMutation {
            label: "thread_resolved",
            apply: |s| {
                s.threads[0].is_resolved = true;
            },
            full: true,
        },
        SignMutation {
            label: "check_names",
            apply: |s| {
                s.contexts.push(ContextSign {
                    kind: "CheckRun".into(),
                    name: "lint".into(),
                    status: "COMPLETED".into(),
                    conclusion: "SUCCESS".into(),
                    state: String::new(),
                });
            },
            full: true,
        },
        SignMutation {
            label: "merge_state_status: the probe carries it, no full read",
            apply: |s| {
                s.merge_state_status = "BLOCKED".into();
            },
            full: false,
        },
    ];

    for mutation in mutations {
        let label = mutation.label;
        let full = mutation.full;
        let mut sb = Sandbox::new(&format!("moved-{label}"));
        let now = 1_800_000_000;
        let repos = [orders()];
        cache_teams(&sb.conn, now, &[]);
        let s7 = base_sign(7);
        let s8 = base_sign(8);
        seed_open_pr(&mut sb, now, &base_picture(7, "me"), &s7.fingerprint());
        seed_open_pr(&mut sb, now, &base_picture(8, "ann"), &s8.fingerprint());
        let main_runs = base_main_runs();
        let stamp = RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![PrNumber::new(7), PrNumber::new(8)],
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        };
        seed_warm_repo(&sb.conn, "orders", &stamp, "2026-12-19T23:59:00Z");

        let mut moved7 = s7.clone();
        (mutation.apply)(&mut moved7);
        let host = ProbeHost::default()
            .with_probe(move |_, _, _, _| {
                let mut prs = HashMap::new();
                prs.insert(PrNumber::new(7), moved7.clone());
                prs.insert(PrNumber::new(8), s8.clone());
                Ok(RepoProbe {
                    main: "main".into(),
                    main_sha: MAIN_OID.parse().ok(),
                    pushed_at: "2026-12-20T00:00:00Z".into(),
                    open: vec![PrNumber::new(7), PrNumber::new(8)],
                    main_runs: main_runs.clone(),
                    prs,
                    merged_tips: HashMap::new(),
                })
            })
            .with_prs(move |_, _, _| Ok(batch_of(&[pr_node(7, &format!("Updated {label}"))])))
            .with_behind(|_, _, _, _| {
                Ok(Compared {
                    behind: 0,
                    base: BASE_OID.parse().unwrap(),
                })
            });

        let read = sb.read(now, &host, &repos, &[], true);
        assert_eq!(host.probe_calls(), 1, "{label}");
        assert_eq!(host.doc_calls(), 0, "{label}");
        assert_eq!(read.found.len(), 2, "{label}");
        let p7 = read.found.iter().find(|p| p.key == "orders#7").unwrap();
        if full {
            assert_eq!(host.prs_calls(), 1, "{label}");
            assert_eq!(host.last_prs(), vec![PrNumber::new(7)], "{label}");
            assert_eq!(p7.title, format!("Updated {label}"));
        } else {
            assert_eq!(host.prs_calls(), 0, "{label}");
            assert_eq!(p7.merge_state, "BLOCKED", "{label}");
        }
        assert!(read.found.iter().any(|p| p.key == "orders#8"));
    }
}

#[test]
fn new_pr_is_read_in_full_and_gone_pr_prunes_its_sign() {
    let mut sb = Sandbox::new("new-gone");
    let now = 1_800_000_000;
    let repos = [orders()];
    cache_teams(&sb.conn, now, &[]);
    let s7 = base_sign(7);
    seed_open_pr(&mut sb, now, &base_picture(7, "me"), &s7.fingerprint());
    let main_runs = base_main_runs();
    let stamp = RepoStamp {
        pushed_at: Some("2026-12-20T00:00:00Z".into()),
        open: vec![PrNumber::new(7)],
        ticket_keys: Vec::new(),
        branches: Vec::new(),
        main_runs: main_runs.fingerprint(),
        teams: Some(Vec::new()),
        force_full: false,
    };
    seed_warm_repo(&sb.conn, "orders", &stamp, "2026-12-19T23:59:00Z");

    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                pushed_at: "2026-12-20T00:00:00Z".into(),
                open: vec![PrNumber::new(9)],
                main_runs: main_runs.clone(),
                prs: HashMap::new(),
                merged_tips: HashMap::new(),
            })
        })
        .with_prs(|_, _, _| {
            let mut closed7 = pr_node(7, "Closed 7");
            closed7["closed"] = json!(true);
            let open9 = pr_node(9, "New 9");
            Ok(batch_of(&[closed7, open9]))
        });

    let read = sb.read(now, &host, &repos, &[], true);
    assert_eq!(host.probe_calls(), 1);
    assert_eq!(host.doc_calls(), 0);
    assert_eq!(host.prs_calls(), 1);
    assert_eq!(host.last_prs(), vec![PrNumber::new(7), PrNumber::new(9)]);
    assert_eq!(read.found.len(), 2);
    assert!(Keep::on(&sb.conn)
        .note_get(PR_SIGN, "orders#7")
        .unwrap()
        .is_none());
}

#[test]
fn forced_conditions_read_full_despite_equal_sign() {
    let cases = [
        "unsure",
        "hide_refused",
        "team_ask_unread",
        "threads_over_100",
        "checks_over_100",
        "teams_changed",
    ];
    for case in cases {
        let mut sb = Sandbox::new(&format!("forced-{case}"));
        let now = 1_800_000_000;
        let repos = [orders()];
        let cached_teams = if case == "teams_changed" {
            vec!["platform".to_string()]
        } else {
            Vec::new()
        };
        cache_teams(
            &sb.conn,
            now,
            &cached_teams.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let mut sign = base_sign(7);
        match case {
            "threads_over_100" => sign.threads_total = 101,
            "checks_over_100" => sign.contexts_total = 101,
            _ => {}
        }
        let mut pic = base_picture(7, "ann");
        match case {
            "unsure" => pic.flags.unsure = true,
            "hide_refused" => pic.hide_refused = vec!["refused".into()],
            "team_ask_unread" => pic.team_ask.unread = true,
            _ => {}
        }
        seed_open_pr(&mut sb, now, &pic, &sign.fingerprint());
        let main_runs = base_main_runs();
        let stamp = RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![PrNumber::new(7)],
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        };
        seed_warm_repo(&sb.conn, "orders", &stamp, "2026-12-19T23:59:00Z");

        let host = ProbeHost::default()
            .with_probe(move |_, _, _, _| {
                let mut prs = HashMap::new();
                prs.insert(PrNumber::new(7), sign.clone());
                Ok(RepoProbe {
                    main: "main".into(),
                    main_sha: MAIN_OID.parse().ok(),
                    pushed_at: "2026-12-20T00:00:00Z".into(),
                    open: vec![PrNumber::new(7)],
                    main_runs: main_runs.clone(),
                    prs,
                    merged_tips: HashMap::new(),
                })
            })
            .with_prs(move |_, _, _| Ok(batch_of(&[pr_node(7, &format!("Forced {case}"))])));

        let read = sb.read(now, &host, &repos, &[], false);
        assert_eq!(host.probe_calls(), 1, "{case}");
        assert_eq!(host.doc_calls(), 0, "{case}");
        assert_eq!(host.prs_calls(), 1, "{case}");
        assert_eq!(host.last_prs(), vec![PrNumber::new(7)], "{case}");
        assert_eq!(read.found[0].title, format!("Forced {case}"), "{case}");
    }
}

#[test]
fn cold_start_skips_probe_and_failures_preserve_fingerprints_and_a_timed_out_probe_keeps_the_stamp_true(
) {
    let mut sb = Sandbox::new("cold-fail");
    let now = 1_800_000_000;
    let repos = [orders()];
    cache_teams(&sb.conn, now, &[]);

    let cold_host = ProbeHost::default()
        .with_doc(|_, _, _, _| {
            Ok(RepoDocument {
                open: vec![PrNumber::new(7)],
                batch: PrBatch::default(),
                branches: Vec::new(),
                main_runs: MainRuns(Ok(Vec::new())),
            })
        })
        .with_prs(|_, _, _| Ok(batch_of(&[pr_node(7, "Cold")])));
    {
        let read = sb.read(now, &cold_host, &repos, &[], true);
        let mut ctx = sb.ctx(now);
        Pictures::of(&read.found)
            .apply_beside(&mut ctx, &HashSet::new())
            .unwrap();
    }
    assert_eq!(cold_host.probe_calls(), 0);
    assert_eq!(cold_host.doc_calls(), 1);
    let stamp_text = Keep::on(&sb.conn)
        .note_get(REPO_PROBE, "orders")
        .unwrap()
        .unwrap();
    let stamp: RepoStamp = serde_json::from_str(&stamp_text).unwrap();
    assert!(!stamp.force_full);

    let s7 = base_sign(7);
    let orig_fp = s7.fingerprint();
    Keep::on(&sb.conn)
        .note_put(PR_SIGN, "orders#7", &orig_fp)
        .unwrap();

    let fail_probe_host = ProbeHost::default().with_probe(|_, _, _, _| Err(HostError::TimedOut));
    let _ = sb.read(now + 60, &fail_probe_host, &repos, &[], false);
    assert_eq!(fail_probe_host.probe_calls(), 1);
    assert_eq!(fail_probe_host.doc_calls(), 0);
    assert_eq!(
        Keep::on(&sb.conn)
            .note_get(PR_SIGN, "orders#7")
            .unwrap()
            .as_deref(),
        Some(orig_fp.as_str())
    );
    let after_fail: RepoStamp = serde_json::from_str(
        &Keep::on(&sb.conn)
            .note_get(REPO_PROBE, "orders")
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert!(!after_fail.force_full);

    let main_runs = base_main_runs();
    let still = s7.clone();
    let quiet_runs = main_runs.clone();
    let recover_host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), still.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                pushed_at: "2026-12-20T00:00:00Z".into(),
                open: vec![PrNumber::new(7)],
                main_runs: quiet_runs.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_doc(|_, numbers, _, _| {
            Ok(RepoDocument {
                open: vec![PrNumber::new(7)],
                batch: if numbers.is_empty() {
                    PrBatch::default()
                } else {
                    batch_of(&[pr_node(7, "Recovered")])
                },
                branches: Vec::new(),
                main_runs: MainRuns(Ok(Vec::new())),
            })
        });
    let _ = sb.read(now + 120, &recover_host, &repos, &[], true);
    assert_eq!(recover_host.probe_calls(), 1);
    assert_eq!(recover_host.doc_calls(), 1);
    assert_eq!(recover_host.prs_calls(), 0);

    seed_warm_repo(
        &sb.conn,
        "orders",
        &RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![PrNumber::new(7)],
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        },
        "2026-12-19T23:59:00Z",
    );
    Keep::on(&sb.conn)
        .note_put(PR_SIGN, "orders#7", &orig_fp)
        .unwrap();
    let mut moved_sign = s7;
    moved_sign.updated_at = "2026-12-20T09:00:00Z".into();
    let fail_prs_host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), moved_sign.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                pushed_at: "2026-12-20T00:00:00Z".into(),
                open: vec![PrNumber::new(7)],
                main_runs: main_runs.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_prs(|_, _, _| Err(HostError::Said("HTTP 502".into())));
    let _ = sb.read(now + 180, &fail_prs_host, &repos, &[], false);
    assert_eq!(fail_prs_host.probe_calls(), 1);
    assert_eq!(fail_prs_host.prs_calls(), 1);
    assert_eq!(
        Keep::on(&sb.conn)
            .note_get(PR_SIGN, "orders#7")
            .unwrap()
            .as_deref(),
        Some(orig_fp.as_str())
    );
}

#[test]
fn cold_read_after_probe_failure_clears_stale_pr_sign() {
    let mut sb = Sandbox::new("cold-clears-sign");
    let now = 1_800_000_000;
    let repos = [orders()];
    cache_teams(&sb.conn, now, &[]);
    let green_sign = base_sign(7);
    seed_open_pr(
        &mut sb,
        now,
        &base_picture(7, "ann"),
        &green_sign.fingerprint(),
    );
    let main_runs = base_main_runs();
    seed_warm_repo(
        &sb.conn,
        "orders",
        &RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![PrNumber::new(7)],
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        },
        "2026-12-19T23:59:00Z",
    );

    let fail_probe = ProbeHost::default().with_probe(|_, _, _, _| {
        Err(HostError::Garbled {
            what: "probe".into(),
            why: serde_json::from_str::<u8>("").unwrap_err(),
        })
    });
    let _ = sb.read(now + 60, &fail_probe, &repos, &[], false);

    let mid_cold = ProbeHost::default().with_doc(|_, _, _, _| {
        Ok(RepoDocument {
            open: vec![PrNumber::new(7)],
            batch: batch_of(&[pr_node(7, "Mid check")]),
            branches: Vec::new(),
            main_runs: MainRuns(Ok(Vec::new())),
        })
    });
    let read2 = sb.read(now + 120, &mid_cold, &repos, &[], true);
    assert_eq!(read2.found[0].title, "Mid check");
    assert!(Keep::on(&sb.conn)
        .note_get(PR_SIGN, "orders#7")
        .unwrap()
        .is_none());

    let same_green = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), green_sign.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                pushed_at: "2026-12-20T00:00:00Z".into(),
                open: vec![PrNumber::new(7)],
                main_runs: main_runs.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_doc(|_, numbers, _, _| {
            assert_eq!(numbers, &[PrNumber::new(7)]);
            Ok(RepoDocument {
                open: vec![PrNumber::new(7)],
                batch: batch_of(&[pr_node(7, "Green again")]),
                branches: Vec::new(),
                main_runs: MainRuns(Ok(Vec::new())),
            })
        });
    let read3 = sb.read(now + 180, &same_green, &repos, &[], true);
    assert_eq!(same_green.doc_calls(), 1);
    assert_eq!(same_green.prs_calls(), 0);
    assert_eq!(read3.found[0].title, "Green again");
}

#[test]
fn cut_pr_after_teams_change_keeps_prior_stamp_teams_so_next_check_retries() {
    let mut sb = Sandbox::new("cut-teams");
    let now = 1_800_000_000;
    let repos = [orders()];
    cache_teams(&sb.conn, now, &["platform"]);
    let sign = base_sign(7);
    seed_open_pr(&mut sb, now, &base_picture(7, "ann"), &sign.fingerprint());
    let main_runs = base_main_runs();
    seed_warm_repo(
        &sb.conn,
        "orders",
        &RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![PrNumber::new(7)],
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        },
        "2026-12-19T23:59:00Z",
    );

    let sign1 = sign.clone();
    let mr1 = main_runs.clone();
    let cut_host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), sign1.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                pushed_at: "2026-12-20T00:00:00Z".into(),
                open: vec![PrNumber::new(7)],
                main_runs: mr1.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_prs(|_, _, _| {
            Ok(PrBatch {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                prs: vec![Keyed {
                    key: PrNumber::new(7),
                    result: Err(HostError::Garbled {
                        what: "cut".into(),
                        why: serde_json::from_str::<u8>("").unwrap_err(),
                    }),
                }],
            })
        });
    let _ = sb.read(now + 60, &cut_host, &repos, &[], true);
    let stamp1: RepoStamp = serde_json::from_str(
        &Keep::on(&sb.conn)
            .note_get(REPO_PROBE, "orders")
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(stamp1.teams, Some(Vec::new()));

    let retry_host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), sign.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                pushed_at: "2026-12-20T00:00:00Z".into(),
                open: vec![PrNumber::new(7)],
                main_runs: main_runs.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_prs(|_, _, _| Ok(batch_of(&[pr_node(7, "Teams refreshed")])));
    let read2 = sb.read(now + 120, &retry_host, &repos, &[], true);
    assert_eq!(retry_host.prs_calls(), 1);
    assert_eq!(retry_host.last_prs(), vec![PrNumber::new(7)]);
    assert_eq!(read2.found[0].title, "Teams refreshed");
    let stamp2: RepoStamp = serde_json::from_str(
        &Keep::on(&sb.conn)
            .note_get(REPO_PROBE, "orders")
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(stamp2.teams, Some(vec!["platform".into()]));
}

#[test]
fn reused_pr_feeds_ran_to_fill_missing_and_updates_behind_when_main_moves() {
    let mut sb = Sandbox::new("behind-ran");
    let now = 1_800_000_000;
    let repos = [orders()];
    cache_teams(&sb.conn, now, &[]);
    let s7 = PrSign {
        merge_state_status: "BLOCKED".into(),
        ..base_sign(7)
    };
    let mut s8 = base_sign(8);
    s8.contexts.push(ContextSign {
        kind: "CheckRun".into(),
        name: "lint".into(),
        status: "COMPLETED".into(),
        conclusion: "SUCCESS".into(),
        state: String::new(),
    });
    let mut pic7 = base_picture(7, "me");
    pic7.merge_state = "BLOCKED".into();
    pic7.stale_main = Some(crate::picture::StaleMain {
        state: "red".into(),
        text: String::new(),
        at: String::new(),
    });
    pic7.compared = Some(KeptCompare {
        tip: MAIN_OID.parse().unwrap(),
        head: HEAD_OID.parse().unwrap(),
        into: "main".into(),
        behind: 1,
        base: BASE_OID.parse().unwrap(),
    });
    let pic8 = base_picture(8, "ann");
    seed_open_pr(&mut sb, now, &pic7, &s7.fingerprint());
    seed_open_pr(&mut sb, now, &pic8, &s8.fingerprint());
    let main_runs = base_main_runs();
    seed_warm_repo(
        &sb.conn,
        "orders",
        &RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![PrNumber::new(7), PrNumber::new(8)],
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        },
        "2026-12-19T23:59:00Z",
    );

    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), s7.clone());
            prs.insert(PrNumber::new(8), s8.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID_TWO.parse().ok(),
                pushed_at: "2026-12-20T00:00:00Z".into(),
                open: vec![PrNumber::new(7), PrNumber::new(8)],
                main_runs: main_runs.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_behind(|_, tip, _, _| {
            assert_eq!(tip, MAIN_OID_TWO);
            Ok(Compared {
                behind: 5,
                base: BASE_OID.parse().unwrap(),
            })
        });

    let read = sb.read(now, &host, &repos, &[], false);
    assert_eq!(host.probe_calls(), 1);
    assert_eq!(host.doc_calls(), 0);
    assert_eq!(host.prs_calls(), 0);
    assert_eq!(host.behind_calls(), 1);
    let p7 = read.found.iter().find(|p| p.key == "orders#7").unwrap();
    assert_eq!(p7.missing_checks, vec!["lint"]);
    assert_eq!(p7.behind_by, 5);
}

#[test]
fn main_runs_and_branches_are_gated_by_probe_signs() {
    let mut sb = Sandbox::new("gating");
    let now = 1_800_000_000;
    let repos = [orders()];
    let key: TicketKey = "ACME-12".parse().unwrap();
    cache_teams(&sb.conn, now, &[]);
    let s7 = base_sign(7);
    seed_open_pr(&mut sb, now, &base_picture(7, "ann"), &s7.fingerprint());
    let main_runs = base_main_runs();
    seed_warm_repo(
        &sb.conn,
        "orders",
        &RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: vec![PrNumber::new(7)],
            ticket_keys: vec!["ACME-12".into()],
            branches: vec!["feat/ACME-12".into()],
            main_runs: main_runs.fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        },
        "2026-12-19T23:59:00Z",
    );

    let s7_a = s7.clone();
    let mr_a = main_runs.clone();
    let host_quiet = ProbeHost::default().with_probe(move |_, _, _, _| {
        let mut prs = HashMap::new();
        prs.insert(PrNumber::new(7), s7_a.clone());
        Ok(RepoProbe {
            main: "main".into(),
            main_sha: MAIN_OID.parse().ok(),
            pushed_at: "2026-12-20T00:00:00Z".into(),
            open: vec![PrNumber::new(7)],
            main_runs: mr_a.clone(),
            prs,
            merged_tips: HashMap::new(),
        })
    });
    {
        let read = sb.read(now, &host_quiet, &repos, std::slice::from_ref(&key), true);
        assert_eq!(host_quiet.probe_calls(), 1);
        assert_eq!(host_quiet.doc_calls(), 0);
        assert_eq!(host_quiet.branches_calls(), 0);
        assert_eq!(host_quiet.prs_calls(), 0);
        assert_eq!(
            read.branches.get("orders").map(Vec::as_slice),
            Some(&["feat/ACME-12".to_string()][..])
        );
        let ci = Main::of("orders").ci(&sb.conn).unwrap();
        assert_eq!(ci["state"], "green");
        assert_eq!(ci["readAt"], prw_types::clock::stamp(now));
    }

    let s7_b = s7.clone();
    let mr_b = main_runs.clone();
    let host_pushed = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), s7_b.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID.parse().ok(),
                pushed_at: "2026-12-20T00:05:00Z".into(),
                open: vec![PrNumber::new(7)],
                main_runs: mr_b.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_branches(|_, _, _| Ok(vec!["feat/ACME-12-v2".into()]));
    {
        let read = sb.read(
            now + 60,
            &host_pushed,
            &repos,
            std::slice::from_ref(&key),
            true,
        );
        assert_eq!(host_pushed.probe_calls(), 1);
        assert_eq!(host_pushed.doc_calls(), 0);
        assert_eq!(host_pushed.prs_calls(), 0);
        assert_eq!(host_pushed.branches_calls(), 1);
        assert!(
            host_pushed.last_branches_limit().unwrap() <= Duration::from_secs(super::LIMIT_SECS)
        );
        assert_eq!(
            read.branches.get("orders").map(Vec::as_slice),
            Some(&["feat/ACME-12-v2".to_string()][..])
        );
    }

    let s7_c = s7;
    let mut mr_c = main_runs;
    mr_c.oid = MAIN_OID_TWO.into();
    let host_main = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            let mut prs = HashMap::new();
            prs.insert(PrNumber::new(7), s7_c.clone());
            Ok(RepoProbe {
                main: "main".into(),
                main_sha: MAIN_OID_TWO.parse().ok(),
                pushed_at: "2026-12-20T00:05:00Z".into(),
                open: vec![PrNumber::new(7)],
                main_runs: mr_c.clone(),
                prs,
                merged_tips: HashMap::new(),
            })
        })
        .with_doc(|_, numbers, keys, _| {
            assert_eq!(numbers, &[]);
            assert_eq!(keys, &[]);
            Ok(RepoDocument {
                open: vec![PrNumber::new(7)],
                batch: PrBatch::default(),
                branches: Vec::new(),
                main_runs: MainRuns(Ok(vec![prw_core::githost::CheckRun {
                    name: Some("build".into()),
                    status: "COMPLETED".into(),
                    conclusion: "FAILURE".into(),
                    sha: MAIN_OID_TWO.into(),
                    ..Default::default()
                }])),
            })
        });
    {
        let _ = sb.read(
            now + 120,
            &host_main,
            &repos,
            std::slice::from_ref(&key),
            true,
        );
        assert_eq!(host_main.probe_calls(), 1);
        assert_eq!(host_main.doc_calls(), 1);
        assert_eq!(host_main.prs_calls(), 0);
        assert_eq!(host_main.branches_calls(), 0);
        let ci = Main::of("orders").ci(&sb.conn).unwrap();
        assert_eq!(ci["state"], "red");
    }
}

#[test]
fn a_cut_followup_keeps_the_batches_that_finished() {
    let mut sb = Sandbox::new("cut-followup");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 14);
    let probed = repo.answered();
    let cut = std::sync::Arc::new(Mutex::new(Vec::new()));
    let cut_prs = std::sync::Arc::clone(&cut);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(move |_, numbers, _| {
            if numbers.len() == PrBatch::SIZE {
                return Ok(MovedRepo::read_batch(numbers));
            }
            cut_prs.lock().unwrap().extend_from_slice(numbers);
            Err(HostError::TimedOut)
        });

    let read = sb.read_and_keep(now, &host, &repos);

    let cut = cut.lock().unwrap().clone();
    assert_eq!(host.prs_calls(), 2);
    assert_eq!(cut.len(), 4);
    assert!(read.failed.is_empty(), "{:?}", read.failed);
    assert!(read.slow.is_empty(), "{:?}", read.slow);
    let row = read.timed.iter().find(|row| row.name == "orders").unwrap();
    assert!(row.error.is_none() && row.skipped.is_none());
    for (old, moved) in repo.old.iter().zip(&repo.moved) {
        let kept = if cut.contains(&old.number) {
            old
        } else {
            moved
        };
        assert_eq!(sb.sign_of(old.number.get()), Some(kept.fingerprint()));
    }
    let waiting: Vec<PrNumber> = read
        .unread
        .iter()
        .filter(|(name, _, why)| name == "orders" && why.contains(&HostError::TimedOut.to_string()))
        .map(|(_, number, _)| *number)
        .collect();
    assert_eq!(waiting, cut);
    assert_eq!(read.found.len(), 10);
    for number in &cut {
        let key = format!("orders#{}", number.get());
        assert!(read.found.iter().all(|picture| picture.key != key), "{key}");
    }
    let finished = repo
        .moved
        .iter()
        .find(|sign| !cut.contains(&sign.number))
        .unwrap()
        .number;
    assert!(read.found.iter().any(
        |picture| picture.key == format!("orders#{}", finished.get())
            && picture.title == format!("Read {}", finished.get())
    ));

    let probed = repo.answered();
    let next = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));
    let _ = sb.read_and_keep(now + 60, &next, &repos);
    assert_eq!(next.doc_calls(), 0);
    assert_eq!(next.prs_calls(), 1);
    assert_eq!(next.last_prs(), cut);
}

#[test]
fn a_cut_pr_keeps_its_read_time_until_a_check_reads_it() {
    let mut sb = Sandbox::new("cut-read-time");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 14);
    let seeded = sb.read_time_of(1);
    let probed = repo.answered();
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| {
            if numbers.len() == PrBatch::SIZE {
                return Ok(MovedRepo::read_batch(numbers));
            }
            Err(HostError::TimedOut)
        });

    let read = sb.read_and_keep(now + 60, &host, &repos);

    let cut: Vec<u64> = read
        .unread
        .iter()
        .map(|(_, number, _)| number.get())
        .collect();
    assert_eq!(cut.len(), 4);
    assert_eq!(seeded, Some(now - 60));
    for number in 1..=14 {
        let expected = if cut.contains(&number) {
            seeded
        } else {
            Some(now + 60)
        };
        assert_eq!(sb.read_time_of(number), expected, "#{number}");
    }

    let probed = repo.answered();
    let next = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));
    let read = sb.read_and_keep(now + 120, &next, &repos);
    assert!(read.unread.is_empty(), "{:?}", read.unread);
    let asked: Vec<u64> = next.last_prs().iter().map(|number| number.get()).collect();
    assert_eq!(asked, cut);
    for number in cut {
        assert_eq!(sb.read_time_of(number), Some(now + 120), "#{number}");
    }
}

#[test]
fn only_the_prs_whose_whole_read_failed_are_cut_though_the_light_read_calls_them_clean() {
    let mut sb = Sandbox::new("cut-keys");
    let now = 1_800_000_000;
    let web = settings::Repo {
        me: Some("me".parse().unwrap()),
        ..settings::Repo::at("", "acme/web".parse().unwrap())
    };
    let repos = [orders(), web];
    let repo = MovedRepo::seed(&mut sb, now, 14);
    let web_pr = Picture {
        key: "web#3".into(),
        ..base_picture(3, "me")
    };
    seed_open_pr(&mut sb, now, &web_pr, &base_sign(3).fingerprint());
    let clean: Vec<PrSign> = repo
        .moved
        .iter()
        .map(|sign| PrSign {
            mergeable: "MERGEABLE".into(),
            merge_state_status: "CLEAN".into(),
            ..sign.clone()
        })
        .collect();
    let probed = MovedRepo::probe(&clean, &repo.main_runs);
    let failed: Arc<Mutex<Vec<PrNumber>>> = Arc::default();
    let failing = Arc::clone(&failed);
    let host = ProbeHost::default()
        .with_probe(move |repo, _, _, _| {
            if repo.name.as_str() == "web" {
                return Err(HostError::Said("HTTP 502".into()));
            }
            Ok(probed.clone())
        })
        .with_doc(|_, _, _, _| Err(HostError::Said("HTTP 502".into())))
        .with_prs(move |_, numbers, _| {
            if numbers.len() == PrBatch::SIZE {
                return Ok(MovedRepo::read_batch(numbers));
            }
            failing.lock().unwrap().extend(numbers);
            Err(HostError::TimedOut)
        });

    let read = sb.read_and_keep(now + 60, &host, &repos);

    let failed_repos: Vec<String> = read
        .unread_repos()
        .into_iter()
        .map(|one| one.repo)
        .collect();
    assert_eq!(failed_repos, ["web"]);
    let expected: Vec<PrKey> = failed
        .lock()
        .unwrap()
        .iter()
        .map(|number| format!("orders#{number}").parse().unwrap())
        .collect();
    assert_eq!(expected.len(), 4);
    assert_eq!(read.cut_prs(), expected);
}

#[test]
fn the_prs_of_a_failed_repo_document_keep_their_read_time() {
    let mut sb = Sandbox::new("doc-read-time");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 12);
    let mut main_moved = repo.main_runs.clone();
    main_moved.oid = MAIN_OID_TWO.into();
    let probed = MovedRepo::probe(&repo.moved, &main_moved);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_doc(|_, _, _, _| Err(HostError::Said("HTTP 502".into())))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));

    let read = sb.read_and_keep(now + 60, &host, &repos);

    let cut: Vec<u64> = read
        .unread
        .iter()
        .map(|(_, number, _)| number.get())
        .collect();
    assert_eq!(cut.len(), PrBatch::SIZE);
    for number in 1..=12 {
        let expected = if cut.contains(&number) {
            now - 60
        } else {
            now + 60
        };
        assert_eq!(sb.read_time_of(number), Some(expected), "#{number}");
    }
}

#[test]
fn a_cut_pr_still_gives_its_head_to_the_pr_above_it() {
    let mut sb = Sandbox::new("cut-base");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 11);
    let below = Picture {
        branch: "below".into(),
        head: HEAD_OID_TWO.parse().ok(),
        ..base_picture(9, "me")
    };
    Keep::on(&sb.conn)
        .put_picture(
            PR,
            &below.key,
            now - 60,
            &serde_json::to_string(&below).unwrap(),
        )
        .unwrap();
    let probed = repo.answered();
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| {
            if numbers.len() < PrBatch::SIZE {
                return Err(HostError::TimedOut);
            }
            let nodes: Vec<Value> = numbers
                .iter()
                .map(|number| {
                    let mut node = pr_node(number.get(), "Above");
                    if number.get() == 1 {
                        node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]
                            ["nodes"][1]["state"] = json!("FAILURE");
                        node["baseRefName"] = json!("below");
                    }
                    node
                })
                .collect();
            Ok(batch_of(&nodes))
        })
        .with_behind(|_, tip, _, _| {
            Ok(Compared {
                behind: if tip == HEAD_OID_TWO { 3 } else { 0 },
                base: BASE_OID.parse().unwrap(),
            })
        });

    let read = sb.read(now, &host, &repos, &[], false);

    let waiting: Vec<u64> = read
        .unread
        .iter()
        .map(|(_, number, _)| number.get())
        .collect();
    assert_eq!(waiting, [9]);
    let above = card(&read, 1);
    assert_eq!(above.base_pr, PrNumber::new(9));
    assert_eq!(above.behind_by, 3);
}

#[test]
fn a_cut_pr_with_more_than_100_checks_names_none_of_its_own_as_missing() {
    let mut sb = Sandbox::new("cut-long-checks");
    let now = 1_800_000_000;
    let mut repo = MovedRepo::seed(&mut sb, now, 11);
    let long = PrSign {
        merge_state_status: "BLOCKED".into(),
        contexts_total: 101,
        ..base_sign(9)
    };
    let blocked = Picture {
        merge_state: "BLOCKED".into(),
        ..base_picture(9, "me")
    };
    let keep = Keep::on(&sb.conn);
    keep.put_picture(
        PR,
        &blocked.key,
        now - 60,
        &serde_json::to_string(&blocked).unwrap(),
    )
    .unwrap();
    keep.note_put(PR_SIGN, &blocked.key, &long.fingerprint())
        .unwrap();
    repo.moved[8] = long;
    let probed = repo.answered();
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| {
            if numbers.contains(&PrNumber::new(9)) {
                return Err(HostError::TimedOut);
            }
            let nodes: Vec<Value> = numbers
                .iter()
                .map(|number| {
                    let mut node = pr_node(number.get(), "Read");
                    node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]
                        ["nodes"][0]["name"] = json!("late");
                    node
                })
                .collect();
            Ok(batch_of(&nodes))
        })
        .with_behind(|_, _, _, _| {
            Ok(Compared {
                behind: 0,
                base: BASE_OID.parse().unwrap(),
            })
        });

    let read = sb.read_and_keep(now, &host, &[orders()]);

    let waiting: Vec<u64> = read
        .unread
        .iter()
        .map(|(_, number, _)| number.get())
        .collect();
    let kept = Keep::on(&sb.conn).picture(PR, "orders#9").unwrap().unwrap();
    let kept: Picture = serde_json::from_str(&kept).unwrap();
    assert_eq!(kept.missing_checks, Vec::<String>::new());
    assert_eq!(waiting, [9]);
    assert_eq!(read.found.len(), 10);
}

#[test]
fn followups_get_their_own_time_after_a_slow_probe() {
    let mut sb = Sandbox::new("own-time");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 1);
    let clock = std::sync::Arc::new(StepClock::new());
    let given = std::sync::Arc::new(Mutex::new(None));
    let probed = repo.answered();
    let at_probe = std::sync::Arc::clone(&clock);
    let at_prs = std::sync::Arc::clone(&clock);
    let given_prs = std::sync::Arc::clone(&given);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            at_probe.advance(Duration::from_secs(7));
            Ok(probed.clone())
        })
        .with_prs(move |_, numbers, left| {
            *given_prs.lock().unwrap() = Some(left);
            let needs = Duration::from_secs(3);
            if left < needs {
                at_prs.advance(left);
                return Err(HostError::TimedOut);
            }
            at_prs.advance(needs);
            Ok(MovedRepo::read_batch(numbers))
        });

    let read = sb.read_clocked(now, &host, &repos, &[], true, Some(clock.as_ref()));

    assert_eq!(*given.lock().unwrap(), Some(Duration::from_secs(7)));
    assert!(read.slow.is_empty(), "{:?}", read.slow);
    assert!(read.unread.is_empty(), "{:?}", read.unread);
    let read_one = read.found.iter().find(|p| p.key == "orders#1").unwrap();
    assert_eq!(read_one.title, "Read 1");
    assert_eq!(sb.sign_of(1), Some(repo.moved[0].fingerprint()));
}

fn followups_run_out_after_a_probe_of(name: &str, probe_took: Duration) -> String {
    let mut sb = Sandbox::new(name);
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 1);
    let clock = std::sync::Arc::new(StepClock::new());
    let probed = repo.answered();
    let at_probe = std::sync::Arc::clone(&clock);
    let at_prs = std::sync::Arc::clone(&clock);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            at_probe.advance(probe_took);
            Ok(probed.clone())
        })
        .with_prs(move |_, _, left| {
            at_prs.advance(left);
            Err(HostError::TimedOut)
        });

    let read = sb.read_clocked(now, &host, &repos, &[], true, Some(clock.as_ref()));

    assert_eq!(read.slow.len(), 1, "{:?}", read.slow);
    read.slow[0].1.clone()
}

const SLOW_ORDERS: &str = "reading orders took over 8 s: stopped, tried again at the next check";

#[test]
fn followups_out_of_time_after_a_slow_probe_name_the_repo_limit() {
    let why = followups_run_out_after_a_probe_of("slow-probe-limit", Duration::from_millis(6500));

    assert_eq!(why, SLOW_ORDERS);
}

#[test]
fn followups_out_of_time_after_a_quick_probe_name_the_same_limit() {
    let why = followups_run_out_after_a_probe_of("quick-probe-limit", Duration::from_secs(5));

    assert_eq!(why, SLOW_ORDERS);
}

#[test]
fn a_repo_too_slow_whatever_its_probe_took_is_still_failing_after_the_half_hour() {
    let after_slow = followups_run_out_after_a_probe_of("stuck-slow", Duration::from_millis(6500));
    let after_quick = followups_run_out_after_a_probe_of("stuck-quick", Duration::from_secs(5));
    let mut conn = store::open(Path::new(":memory:")).unwrap();
    let log = super::faillog::Faillog::of("orders");
    let noon = 1_800_000_000;

    assert!(log.slow(&mut conn, &after_slow, noon).is_none());
    assert!(log.slow(&mut conn, &after_quick, noon + 60).is_some());
    let (line, still) = log
        .slow(&mut conn, &after_slow, noon + 60 + 31 * 60)
        .unwrap();

    assert!(still, "{line}");
    assert!(line.starts_with("orders still failing since "), "{line}");
}

#[test]
fn a_failed_doc_job_asks_main_runs_again_next_check() {
    let mut sb = Sandbox::new("doc-fails");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 12);
    let mut main_moved = repo.main_runs.clone();
    main_moved.oid = MAIN_OID_TWO.into();
    let probed = MovedRepo::probe(&repo.moved, &main_moved);
    let cut = std::sync::Arc::new(Mutex::new(Vec::new()));
    let cut_doc = std::sync::Arc::clone(&cut);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_doc(move |_, numbers, _, _| {
            cut_doc.lock().unwrap().extend_from_slice(numbers);
            Err(HostError::Said("HTTP 502".into()))
        })
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));

    let read = sb.read_and_keep(now, &host, &repos);

    let cut = cut.lock().unwrap().clone();
    assert_eq!(cut.len(), PrBatch::SIZE);
    assert_eq!(host.doc_calls(), 1);
    assert_eq!(host.prs_calls(), 1);
    assert!(read.failed.is_empty(), "{:?}", read.failed);
    assert!(read.slow.is_empty(), "{:?}", read.slow);
    assert_eq!(sb.stamp().main_runs, repo.main_runs.fingerprint());
    for (old, moved) in repo.old.iter().zip(&repo.moved) {
        let kept = if cut.contains(&old.number) {
            old
        } else {
            moved
        };
        assert_eq!(sb.sign_of(old.number.get()), Some(kept.fingerprint()));
    }
    let waiting: Vec<PrNumber> = read.unread.iter().map(|(_, number, _)| *number).collect();
    assert_eq!(waiting, cut);

    let probed = MovedRepo::probe(&repo.moved, &main_moved);
    let next = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_doc(|_, numbers, _, _| {
            Ok(RepoDocument {
                open: numbers.to_vec(),
                batch: MovedRepo::read_batch(numbers),
                branches: Vec::new(),
                main_runs: MainRuns(Ok(Vec::new())),
            })
        });
    let _ = sb.read_and_keep(now + 60, &next, &repos);
    assert_eq!(next.doc_calls(), 1);
    assert_eq!(next.prs_calls(), 0);
    assert_eq!(sb.stamp().main_runs, main_moved.fingerprint());
    let ci = Main::of("orders").ci(&sb.conn).unwrap();
    assert_eq!(ci["state"], "none", "{ci}");
    assert!(ci["error"].is_null(), "{ci}");
}

#[test]
fn a_timed_out_probe_keeps_the_repo_warm() {
    let mut sb = Sandbox::new("probe-timeout-warm");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 1);
    let late = ProbeHost::default().with_probe(|_, _, _, _| Err(HostError::TimedOut));

    let _ = sb.read(now, &late, &repos, &[], false);

    assert!(!sb.stamp().force_full);
    let quiet = MovedRepo::probe(&repo.old, &repo.main_runs);
    let next = ProbeHost::default().with_probe(move |_, _, _, _| Ok(quiet.clone()));
    let _ = sb.read(now + 60, &next, &repos, &[], true);
    assert_eq!(next.probe_calls(), 1);
    assert_eq!(next.doc_calls(), 0);
}

#[test]
fn a_garbled_probe_still_reads_cold_next_check() {
    let mut sb = Sandbox::new("probe-garbled-cold");
    let now = 1_800_000_000;
    let repos = [orders()];
    let _ = MovedRepo::seed(&mut sb, now, 1);
    let garbled = ProbeHost::default().with_probe(|_, _, _, _| {
        Err(HostError::Garbled {
            what: "probe".into(),
            why: serde_json::from_str::<u8>("").unwrap_err(),
        })
    });

    let _ = sb.read(now, &garbled, &repos, &[], true);

    assert!(sb.stamp().force_full);
    let cold = ProbeHost::default().with_doc(|_, numbers, _, _| {
        Ok(RepoDocument {
            open: numbers.to_vec(),
            batch: MovedRepo::read_batch(numbers),
            branches: Vec::new(),
            main_runs: MainRuns(Ok(Vec::new())),
        })
    });
    let _ = sb.read(now + 60, &cold, &repos, &[], true);
    assert_eq!(cold.probe_calls(), 0);
    assert_eq!(cold.doc_calls(), 1);
}

#[test]
fn a_probe_that_never_answers_still_ends_the_repo_at_its_limit() {
    let mut sb = Sandbox::new("probe-never");
    let now = 1_800_000_000;
    let repos = [orders()];
    let _ = MovedRepo::seed(&mut sb, now, 1);
    let clock = std::sync::Arc::new(StepClock::new());
    let given = std::sync::Arc::new(Mutex::new(None));
    let waits = std::sync::Arc::clone(&clock);
    let given_probe = std::sync::Arc::clone(&given);
    let host = ProbeHost::default().with_probe(move |_, _, _, left| {
        *given_probe.lock().unwrap() = Some(left);
        waits.advance(left);
        Err(HostError::TimedOut)
    });

    let read = sb.read_clocked(now, &host, &repos, &[], true, Some(clock.as_ref()));

    assert_eq!(
        *given.lock().unwrap(),
        Some(Duration::from_secs(super::LIMIT_SECS))
    );
    assert_eq!(host.doc_calls() + host.prs_calls(), 0);
    assert_eq!(read.slow.len(), 1, "{:?}", read.slow);
    assert_eq!(read.slow[0].0, "orders");
    assert!(read
        .unread
        .iter()
        .any(|(name, number, _)| name == "orders" && number.get() == 1));
}

#[test]
fn a_repo_whose_followups_all_fail_ends_failed_as_before() {
    let mut sb = Sandbox::new("followups-all-fail");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 14);
    let probed = repo.answered();
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, _, _| Err(HostError::Said("HTTP 502".into())));

    let read = sb.read_and_keep(now, &host, &repos);

    assert_eq!(read.failed.len(), 1, "{:?}", read.failed);
    assert_eq!(read.failed[0].0, "orders");
    assert_eq!(read.found.len(), 0);
    assert_eq!(read.unread.len(), 14);
    assert!(Keep::on(&sb.conn)
        .note_get(prw_store::keep::READ_WELL, "orders")
        .unwrap()
        .is_none());
    for sign in &repo.old {
        assert_eq!(sb.sign_of(sign.number.get()), Some(sign.fingerprint()));
    }
}

#[test]
fn a_failed_login_read_uses_the_name_kept_before() {
    LoginCache::clear();
    let sb = Sandbox::new("login-kept-before");
    let now = 1_800_000_000;
    let kept_at = now - 2 * LoginCache::TTL;
    LoginNote::on(&sb.conn).keep("github.com", &"alice".parse().unwrap(), kept_at);
    let host = ProbeHost::default().with_login(Unread {
        why: "HTTP 502: Bad Gateway".into(),
        reach: Reach::Answered,
    });

    let logins = Repos::resolve_logins(&sb.conn, vec![nobodys_orders()], Some(&host), now);

    assert_eq!(
        logins.repos[0].me.as_ref().map(GitLogin::as_str),
        Some("alice")
    );
    assert_eq!(LoginNote::on(&sb.conn).time("github.com"), Some(kept_at));
    assert_eq!(LoginCache::get("github.com", now), None);
}

#[test]
fn a_failed_login_read_with_no_kept_name_fails_the_repo_and_says_the_login() {
    let host = one_pr_host().with_login(Unread {
        why: "the login read went wrong".into(),
        reach: Reach::Answered,
    });

    let read = read_with_login("login-unread-answered", &host);

    assert!(
        read.found.is_empty(),
        "{:?}",
        read.found.iter().map(|one| one.mine).collect::<Vec<_>>()
    );
    assert_eq!(host.doc_calls(), 0);
    assert_eq!(read.failed.len(), 1, "{:?}", read.failed);
    assert_eq!(read.failed[0].0, "orders");
    assert!(read.failed[0].1.contains("login"), "{:?}", read.failed);
    assert!(read.skipped.is_empty(), "{:?}", read.skipped);
}

#[test]
fn a_login_read_that_fails_on_the_network_leaves_the_repo_read_so_a_dead_host_waits() {
    let host = ProbeHost::default()
        .with_login(Unread {
            why: "could not resolve host: api.github.com".into(),
            reach: Reach::Offline,
        })
        .with_doc(|_, _, _, _| {
            Err(HostError::Unreached {
                reach: Reach::Offline,
                why: "could not resolve host: api.github.com".into(),
            })
        });

    let read = read_with_login("login-unread-offline", &host);

    assert_eq!(host.doc_calls(), 1);
    assert!(read.found.is_empty(), "{:?}", read.found.len());
    assert_eq!(read.skipped.len(), 1, "{:?}", read.skipped);
    assert_eq!(read.skipped[0].0, "orders");
    assert!(read.failed.is_empty(), "{:?}", read.failed);
}

#[test]
fn a_timed_out_login_read_fails_the_repo_though_the_repo_itself_can_be_read() {
    let host = one_pr_host().with_login(timed_out());

    let read = read_with_login("login-unread-lost", &host);

    assert!(
        read.found.is_empty(),
        "{:?}",
        read.found.iter().map(|one| one.mine).collect::<Vec<_>>()
    );
    assert_eq!(read.failed.len(), 1, "{:?}", read.failed);
    let (repo, why) = &read.failed[0];
    assert_eq!(repo, "orders");
    assert!(
        why.contains("your GitHub login on github.com could not be read: timed out"),
        "{why}"
    );
    assert!(read.skipped.is_empty(), "{:?}", read.skipped);
    let unread = read.unread_repos();
    assert_eq!(unread.len(), 1, "{unread:?}");
    assert_eq!(unread[0].repo, "orders");
    assert!(!read.timed[0].calls.is_empty());
    assert!(read.gone_servers.is_empty(), "{:?}", read.gone_servers);
}

#[test]
fn the_check_after_a_timed_out_login_read_shows_your_own_pr_as_yours() {
    LoginCache::clear();
    let mut sb = Sandbox::new("login-lost-then-read");
    let now = 1_800_000_000;
    let first = sb.read_as_nobody(now, &one_pr_host().with_login(timed_out()));
    assert!(first.found.is_empty(), "{:?}", first.found.len());

    let read = sb.read_as_nobody(now + 60, &one_pr_host().signed_in_as("me"));

    assert_eq!(read.found.len(), 1, "{:?}", read.failed);
    assert!(read.found[0].mine);
    assert_eq!(read.unread_repos(), []);
}

#[test]
fn a_timed_out_login_read_reads_the_repo_with_the_name_kept_before() {
    LoginCache::clear();
    let mut sb = Sandbox::new("login-lost-kept-before");
    let now = 1_800_000_000;
    LoginNote::on(&sb.conn).keep(
        "github.com",
        &"me".parse().unwrap(),
        now - 2 * LoginCache::TTL,
    );

    let read = sb.read_as_nobody(now, &one_pr_host().with_login(timed_out()));

    assert_eq!(read.found.len(), 1, "{:?}", read.failed);
    assert!(read.found[0].mine);
    assert_eq!(read.unread_repos(), []);
}

fn timed_out() -> Unread {
    Unread {
        why: "timed out".into(),
        reach: Reach::Lost,
    }
}

fn nobodys_orders() -> settings::Repo {
    settings::Repo {
        me: None,
        ..orders()
    }
}

fn one_pr_host() -> ProbeHost {
    ProbeHost::default()
        .with_doc(|_, _, _, _| {
            Ok(RepoDocument {
                open: vec![PrNumber::new(301)],
                ..Default::default()
            })
        })
        .with_prs(|_, _, _| {
            let pull = RemotePr::read(&Whole::pr()).expect("a whole node");
            Ok(PrBatch {
                main: "main".into(),
                main_sha: None,
                prs: vec![Keyed {
                    key: PrNumber::new(301),
                    result: Ok(Some(pull)),
                }],
            })
        })
}

fn read_with_login(name: &str, host: &ProbeHost) -> Repos {
    LoginCache::clear();
    Sandbox::new(name).read_as_nobody(1_800_000_000, host)
}

#[test]
fn a_failed_branches_job_keeps_the_old_branch_stamp_and_asks_again() {
    let mut sb = Sandbox::new("branches-fail");
    let now = 1_800_000_000;
    let repos = [orders()];
    let key: TicketKey = "ACME-12".parse().unwrap();
    let repo = MovedRepo::seed(&mut sb, now, 1);
    let old = RepoStamp {
        ticket_keys: vec!["ACME-12".into()],
        branches: vec!["feat/ACME-12".into()],
        ..sb.stamp()
    };
    seed_warm_repo(&sb.conn, "orders", &old, "2026-12-19T23:59:00Z");
    let pushed = RepoProbe {
        pushed_at: "2026-12-20T00:05:00Z".into(),
        ..repo.answered()
    };
    let first = pushed.clone();
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(first.clone()))
        .with_branches(|_, _, _| Err(HostError::Said("HTTP 502".into())))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));

    let read = sb.read(now, &host, &repos, std::slice::from_ref(&key), true);

    assert_eq!(host.branches_calls(), 1);
    assert!(read.failed.is_empty(), "{:?}", read.failed);
    assert_eq!(
        read.branches.get("orders").map(Vec::as_slice),
        Some(&["feat/ACME-12".to_string()][..])
    );
    assert_eq!(
        read.branches_cut,
        HashMap::from([("orders".to_string(), "HTTP 502".to_string())])
    );
    let kept = sb.stamp();
    assert_eq!(kept.pushed_at, old.pushed_at);
    assert_eq!(kept.branches, old.branches);

    let next = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(pushed.clone()))
        .with_branches(|_, _, _| Ok(vec!["feat/ACME-12-v2".into()]))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));
    let read = sb.read(now + 60, &next, &repos, std::slice::from_ref(&key), true);
    assert_eq!(next.branches_calls(), 1);
    assert!(read.branches_cut.is_empty(), "{:?}", read.branches_cut);
    assert_eq!(sb.stamp().branches, vec!["feat/ACME-12-v2".to_string()]);
    assert_eq!(
        sb.stamp().pushed_at.as_deref(),
        Some("2026-12-20T00:05:00Z")
    );
}

fn read_with_a_failed_document(name: &str, prs: Result<(), &'static str>) -> (Sandbox, Repos) {
    let mut sb = Sandbox::new(name);
    let now = 1_800_000_000;
    let key: TicketKey = "ACME-12".parse().unwrap();
    let repo = MovedRepo::seed(&mut sb, now, PrBatch::SIZE as u64 + 2);
    let mut main_moved = repo.main_runs.clone();
    main_moved.oid = MAIN_OID_TWO.into();
    let probed = MovedRepo::probe(&repo.moved, &main_moved);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_doc(|_, _, _, _| Err(HostError::Said("HTTP 502".into())))
        .with_prs(move |_, numbers, _| {
            prs.map(|()| MovedRepo::read_batch(numbers))
                .map_err(|why| HostError::Said(why.into()))
        });

    let read = sb.read(now, &host, &[orders()], std::slice::from_ref(&key), true);

    assert_eq!(host.doc_calls(), 1);
    assert_eq!(host.prs_calls(), 1);
    assert_eq!(host.branches_calls(), 0);
    (sb, read)
}

#[test]
fn a_failed_document_that_carried_the_branches_names_the_repo_as_cut() {
    let (_sb, read) = read_with_a_failed_document("doc-carries-branches", Ok(()));

    assert!(read.failed.is_empty(), "{:?}", read.failed);
    assert!(read.branches.contains_key("orders"));
    assert_eq!(
        read.branches_cut,
        HashMap::from([("orders".to_string(), "HTTP 502".to_string())])
    );
}

#[test]
fn a_failed_document_leaves_mains_note_at_its_last_read_with_the_error() {
    let (sb, _) = read_with_a_failed_document("doc-carries-main-runs", Ok(()));

    let ci = Main::of("orders").ci(&sb.conn).unwrap();
    assert_eq!(ci["state"], "green", "{ci}");
    assert_eq!(ci["readAt"], "2026-12-19T23:59:00Z", "{ci}");
    assert_eq!(ci["error"], "HTTP 502", "{ci}");
}

#[test]
fn a_repo_that_answered_nothing_is_unread_and_not_named_as_cut() {
    let (_sb, read) = read_with_a_failed_document("doc-and-prs-fail", Err("HTTP 502"));

    assert_eq!(read.failed.len(), 1, "{:?}", read.failed);
    assert_eq!(read.failed[0].0, "orders");
    assert!(!read.branches.contains_key("orders"));
    assert!(read.branches_cut.is_empty(), "{:?}", read.branches_cut);
}

#[test]
fn the_followup_limit_stops_at_the_repo_limit_after_a_fast_probe() {
    let mut sb = Sandbox::new("fast-probe-limit");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 1);
    let clock = std::sync::Arc::new(StepClock::new());
    let given = std::sync::Arc::new(Mutex::new(None));
    let probed = repo.answered();
    let at_probe = std::sync::Arc::clone(&clock);
    let given_prs = std::sync::Arc::clone(&given);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| {
            at_probe.advance(Duration::from_secs(1));
            Ok(probed.clone())
        })
        .with_prs(move |_, numbers, left| {
            *given_prs.lock().unwrap() = Some(left);
            Ok(MovedRepo::read_batch(numbers))
        });

    let _ = sb.read_clocked(now, &host, &repos, &[], true, Some(clock.as_ref()));

    assert_eq!(
        *given.lock().unwrap(),
        Some(Duration::from_secs(super::LIMIT_SECS))
    );
}

fn seed_blocked(sb: &mut Sandbox, now: i64, numbers: &[u64]) -> Vec<PrSign> {
    cache_teams(&sb.conn, now, &[]);
    let signs: Vec<PrSign> = numbers
        .iter()
        .map(|&number| PrSign {
            merge_state_status: "BLOCKED".into(),
            ..base_sign(number)
        })
        .collect();
    for sign in &signs {
        let picture = Picture {
            merge_state: "BLOCKED".into(),
            ..base_picture(sign.number.get(), "ann")
        };
        seed_open_pr(sb, now, &picture, &sign.fingerprint());
    }
    seed_warm_repo(
        &sb.conn,
        "orders",
        &RepoStamp {
            pushed_at: Some("2026-12-20T00:00:00Z".into()),
            open: signs.iter().map(|sign| sign.number).collect(),
            ticket_keys: Vec::new(),
            branches: Vec::new(),
            main_runs: base_main_runs().fingerprint(),
            teams: Some(Vec::new()),
            force_full: false,
        },
        "2026-12-19T23:59:00Z",
    );
    signs
}

fn merge_answered(signs: &[PrSign], mergeable: &str, merge_state: &str) -> Vec<PrSign> {
    signs
        .iter()
        .map(|sign| PrSign {
            mergeable: mergeable.into(),
            merge_state_status: merge_state.into(),
            ..sign.clone()
        })
        .collect()
}

fn card(read: &Repos, number: u64) -> &Picture {
    read.found
        .iter()
        .find(|picture| picture.key == format!("orders#{number}"))
        .unwrap()
}

#[test]
fn a_push_to_main_reads_no_pr_in_full() {
    let mut sb = Sandbox::new("push-unknown");
    let now = 1_800_000_000;
    let repos = [orders()];
    let signs = seed_blocked(&mut sb, now, &[7, 8]);
    let probed = MovedRepo::probe(
        &merge_answered(&signs, "UNKNOWN", "UNKNOWN"),
        &base_main_runs(),
    );
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));

    let read = sb.read(now, &host, &repos, &[], false);

    assert_eq!(host.prs_calls(), 0);
    assert_eq!(host.doc_calls(), 0);
    assert_eq!(read.found.len(), 2);
    for number in [7, 8] {
        let picture = card(&read, number);
        assert!(picture.flags.unsure, "#{number}");
        assert_eq!(picture.merge_state, "UNKNOWN", "#{number}");
        assert!(!picture.main_diff.conflicts, "#{number}");
        assert!(!picture.main_diff.behind_main, "#{number}");
    }
}

#[test]
fn a_known_merge_answer_patches_the_kept_card() {
    let mut sb = Sandbox::new("merge-answer");
    let now = 1_800_000_000;
    let repos = [orders()];
    let signs = seed_blocked(&mut sb, now, &[7, 8]);
    let mut answered = merge_answered(&signs[..1], "CONFLICTING", "DIRTY");
    answered.extend(merge_answered(&signs[1..], "MERGEABLE", "BEHIND"));
    let probed = MovedRepo::probe(&answered, &base_main_runs());
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));

    let read = sb.read(now, &host, &repos, &[], false);

    assert_eq!(host.prs_calls(), 0);
    assert_eq!(host.doc_calls(), 0);
    let p7 = card(&read, 7);
    assert!(p7.main_diff.conflicts);
    assert!(!p7.main_diff.behind_main);
    assert!(!p7.flags.unsure);
    assert_eq!(p7.merge_state, "DIRTY");
    let p8 = card(&read, 8);
    assert!(p8.main_diff.behind_main);
    assert!(!p8.main_diff.conflicts);
    assert!(!p8.flags.unsure);
    assert_eq!(p8.merge_state, "BEHIND");
}

#[test]
fn an_unsure_card_is_still_read_in_full_next_check() {
    let mut sb = Sandbox::new("unsure-next");
    let now = 1_800_000_000;
    let repos = [orders()];
    let signs = seed_blocked(&mut sb, now, &[7, 8]);
    let unknown = MovedRepo::probe(
        &merge_answered(&signs, "UNKNOWN", "UNKNOWN"),
        &base_main_runs(),
    );
    let pushed = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(unknown.clone()))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));
    let _ = sb.read_and_keep(now, &pushed, &repos);
    assert_eq!(pushed.prs_calls(), 0);

    let again = MovedRepo::probe(&signs, &base_main_runs());
    let checked = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(again.clone()))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)))
        .with_behind(|_, _, _, _| {
            Ok(Compared {
                behind: 0,
                base: BASE_OID.parse().unwrap(),
            })
        });
    let read = sb.read_and_keep(now + 60, &checked, &repos);
    assert_eq!(checked.prs_calls(), 1);
    assert_eq!(checked.last_prs(), vec![PrNumber::new(7), PrNumber::new(8)]);
    assert_eq!(card(&read, 7).title, "Read 7");
    assert!(!card(&read, 7).flags.unsure);

    let same = MovedRepo::probe(&signs, &base_main_runs());
    let quiet = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(same.clone()))
        .with_behind(|_, _, _, _| {
            Ok(Compared {
                behind: 0,
                base: BASE_OID.parse().unwrap(),
            })
        });
    let _ = sb.read_and_keep(now + 120, &quiet, &repos);
    assert_eq!(quiet.prs_calls(), 0);
    assert_eq!(quiet.doc_calls(), 0);
}

#[test]
fn followup_labels_count_from_eleven_after_the_doc_job() {
    let mut sb = Sandbox::new("followup-labels");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 24);
    let mut main_moved = repo.main_runs.clone();
    main_moved.oid = MAIN_OID_TWO.into();
    let probed = MovedRepo::probe(&repo.moved, &main_moved);
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_doc(|_, numbers, _, _| {
            Ok(RepoDocument {
                open: numbers.to_vec(),
                batch: MovedRepo::read_batch(numbers),
                branches: Vec::new(),
                main_runs: MainRuns(Ok(Vec::new())),
            })
        })
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));

    let read = sb.read(now, &host, &repos, &[], false);

    let row = read.timed.iter().find(|row| row.name == "orders").unwrap();
    let names: Vec<&str> = row
        .calls
        .iter()
        .map(|call| call.name.as_str())
        .filter(|name| *name != "probe")
        .collect();
    assert_eq!(names, ["open PRs", "PRs 11–20", "PRs 21–24"]);
}

#[test]
fn a_sign_moves_with_every_part_but_the_merge_answer() {
    struct Part {
        label: &'static str,
        apply: fn(&mut PrSign),
    }

    let base = PrSign {
        reviews_total: 1,
        comments_total: 1,
        commit_oid: HEAD_OID.into(),
        rollup_state: "SUCCESS".into(),
        ..base_sign(7)
    };
    let same = [
        Part {
            label: "mergeable",
            apply: |s| {
                s.mergeable = "UNKNOWN".into();
            },
        },
        Part {
            label: "merge_state_status",
            apply: |s| {
                s.merge_state_status = "UNKNOWN".into();
            },
        },
    ];
    for Part { label, apply } in same {
        let mut moved = base.clone();
        apply(&mut moved);
        assert_eq!(moved.fingerprint(), base.fingerprint(), "{label}");
    }
    let moves = [
        Part {
            label: "number",
            apply: |s| {
                s.number = PrNumber::new(8);
            },
        },
        Part {
            label: "updated_at",
            apply: |s| {
                s.updated_at = "2026-12-20T02:00:00Z".into();
            },
        },
        Part {
            label: "head_ref_oid",
            apply: |s| {
                s.head_ref_oid = HEAD_OID_TWO.into();
            },
        },
        Part {
            label: "base_ref_name",
            apply: |s| {
                s.base_ref_name = "release".into();
            },
        },
        Part {
            label: "base_ref_oid",
            apply: |s| {
                s.base_ref_oid = MAIN_OID.into();
            },
        },
        Part {
            label: "is_draft",
            apply: |s| {
                s.is_draft = true;
            },
        },
        Part {
            label: "closed",
            apply: |s| {
                s.closed = true;
            },
        },
        Part {
            label: "merged",
            apply: |s| {
                s.merged = true;
            },
        },
        Part {
            label: "review_decision",
            apply: |s| {
                s.review_decision = "APPROVED".into();
            },
        },
        Part {
            label: "review_requests_total",
            apply: |s| {
                s.review_requests_total = 2;
            },
        },
        Part {
            label: "timeline_total",
            apply: |s| {
                s.timeline_total = 3;
            },
        },
        Part {
            label: "threads_total",
            apply: |s| {
                s.threads_total = 2;
            },
        },
        Part {
            label: "threads",
            apply: |s| {
                s.threads[0].is_outdated = true;
            },
        },
        Part {
            label: "comments_total",
            apply: |s| {
                s.comments_total = 2;
            },
        },
        Part {
            label: "comments",
            apply: |s| {
                s.comments.push(prw_core::githost::CommentSign {
                    id: "C1".into(),
                    is_minimized: false,
                });
            },
        },
        Part {
            label: "reviews_total",
            apply: |s| {
                s.reviews_total = 2;
            },
        },
        Part {
            label: "reviews",
            apply: |s| {
                s.reviews.push(prw_core::githost::ReviewSign {
                    id: "R1".into(),
                    state: "APPROVED".into(),
                });
            },
        },
        Part {
            label: "commit_oid",
            apply: |s| {
                s.commit_oid = HEAD_OID_TWO.into();
            },
        },
        Part {
            label: "rollup_state",
            apply: |s| {
                s.rollup_state = "FAILURE".into();
            },
        },
        Part {
            label: "contexts_total",
            apply: |s| {
                s.contexts_total = 2;
            },
        },
        Part {
            label: "contexts",
            apply: |s| {
                s.contexts[0].conclusion = "FAILURE".into();
            },
        },
    ];
    for Part { label, apply } in moves {
        let mut moved = base.clone();
        apply(&mut moved);
        assert_ne!(moved.fingerprint(), base.fingerprint(), "{label}");
    }
}

#[test]
fn a_push_to_main_reads_each_open_pr_in_full_once() {
    let mut sb = Sandbox::new("push-once");
    let now = 1_800_000_000;
    let repos = [orders()];
    let numbers: Vec<u64> = (1..=24).collect();
    let signs = seed_blocked(&mut sb, now, &numbers);
    let mut main_moved = base_main_runs();
    main_moved.oid = MAIN_OID_TWO.into();
    let read_in_full = std::sync::Arc::new(AtomicUsize::new(0));
    let checks = [
        merge_answered(&signs, "UNKNOWN", "UNKNOWN"),
        signs.clone(),
        signs.clone(),
    ];
    for (at, answered) in (0_i64..).zip(checks) {
        let probed = RepoProbe {
            main_sha: MAIN_OID_TWO.parse().ok(),
            ..MovedRepo::probe(&answered, &main_moved)
        };
        let by_doc = std::sync::Arc::clone(&read_in_full);
        let by_prs = std::sync::Arc::clone(&read_in_full);
        let host = ProbeHost::default()
            .with_probe(move |_, _, _, _| Ok(probed.clone()))
            .with_doc(move |_, numbers, _, _| {
                by_doc.fetch_add(numbers.len(), Ordering::SeqCst);
                Ok(RepoDocument {
                    open: numbers.to_vec(),
                    batch: MovedRepo::read_batch(numbers),
                    branches: Vec::new(),
                    main_runs: MainRuns(Ok(Vec::new())),
                })
            })
            .with_prs(move |_, numbers, _| {
                by_prs.fetch_add(numbers.len(), Ordering::SeqCst);
                Ok(MovedRepo::read_batch(numbers))
            })
            .with_behind(|_, _, _, _| {
                Ok(Compared {
                    behind: 0,
                    base: BASE_OID.parse().unwrap(),
                })
            });
        let read = sb.read_and_keep(now + 60 * at, &host, &repos);
        assert!(read.failed.is_empty(), "{:?}", read.failed);
    }

    assert_eq!(read_in_full.load(Ordering::SeqCst), 24);
}

fn read_lines(lines: &[serde_json::Map<String, Value>]) -> Vec<&serde_json::Map<String, Value>> {
    lines
        .iter()
        .filter(|line| line["span"] == "github.read")
        .collect()
}

#[test]
fn each_read_of_a_warm_repo_writes_a_line_with_its_repo_and_name() {
    let mut sb = Sandbox::new("read-lines");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 1);
    let probed = repo.answered();
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| Ok(MovedRepo::read_batch(numbers)));
    let state = sb.state_dir.clone();

    let (read, lines) = Spans::caught(&state, || sb.read(now, &host, &repos, &[], true));

    let row = read.timed.iter().find(|row| row.name == "orders").unwrap();
    let names: Vec<&str> = row.calls.iter().map(|call| call.name.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    let reads = read_lines(&lines);
    let written: Vec<&str> = reads
        .iter()
        .map(|line| line["read"].as_str().unwrap())
        .collect();
    assert_eq!(written, names);
    for line in reads {
        assert_eq!(line["repo"], repos[0].name.to_string(), "{line:?}");
        assert_eq!(line["ok"], true, "{line:?}");
        assert!(line.get("why").is_none(), "{line:?}");
        assert!(line["ms"].as_f64().is_some(), "{line:?}");
    }
}

#[test]
fn base_tip_read_writes_base_without_the_branch_name() {
    let mut sb = Sandbox::new("read-line-base");
    let now = 1_800_000_000;
    let repos = [orders()];
    let repo = MovedRepo::seed(&mut sb, now, 1);
    let probed = repo.answered();
    let host = ProbeHost::default()
        .with_probe(move |_, _, _, _| Ok(probed.clone()))
        .with_prs(|_, numbers, _| {
            let nodes: Vec<Value> = numbers
                .iter()
                .map(|number| {
                    let mut node = pr_node(number.get(), "Mine");
                    node["baseRefName"] = json!("release/2.1");
                    node["commits"]["nodes"][0]["commit"]["statusCheckRollup"] = json!(null);
                    node
                })
                .collect();
            Ok(batch_of(&nodes))
        })
        .with_branch_tips(|_, names, _| {
            Ok(names
                .iter()
                .map(|name| Keyed {
                    key: name.clone(),
                    result: Ok(BASE_OID.parse().ok()),
                })
                .collect())
        })
        .with_behind(|_, _, _, _| {
            Ok(Compared {
                behind: 0,
                base: BASE_OID.parse().unwrap(),
            })
        });
    let state = sb.state_dir.clone();

    let (read, lines) = Spans::caught(&state, || sb.read(now, &host, &repos, &[], true));

    let row = read.timed.iter().find(|row| row.name == "orders").unwrap();
    assert!(
        row.calls.iter().any(|call| call.name == "release/2.1 base"),
        "{:?}",
        row.calls
            .iter()
            .map(|call| call.name.as_str())
            .collect::<Vec<_>>()
    );
    let reads = read_lines(&lines);
    let base_lines: Vec<_> = reads.iter().filter(|line| line["read"] == "base").collect();
    assert_eq!(base_lines.len(), 1, "{reads:?}");
    let raw = serde_json::to_string(&lines).unwrap();
    assert!(!raw.contains("release/2.1"), "{raw}");
}

#[test]
fn a_read_that_timed_out_or_failed_says_which_without_the_error_text() {
    let cases = [
        (HostError::TimedOut, "timeout"),
        (
            HostError::Said("HTTP 502 from acme/orders".into()),
            "failed",
        ),
    ];
    for (error, why) in cases {
        let mut sb = Sandbox::new(&format!("read-line-{why}"));
        let now = 1_800_000_000;
        let repos = [orders()];
        let _ = MovedRepo::seed(&mut sb, now, 1);
        let answer = Mutex::new(Some(error));
        let host = ProbeHost::default()
            .with_probe(move |_, _, _, _| Err(answer.lock().unwrap().take().unwrap()));
        let state = sb.state_dir.clone();

        let (_, lines) = Spans::caught(&state, || sb.read(now, &host, &repos, &[], true));

        let reads = read_lines(&lines);
        assert_eq!(reads.len(), 1, "{why}: {lines:?}");
        assert_eq!(reads[0]["read"], "probe", "{why}");
        assert_eq!(reads[0]["repo"], repos[0].name.to_string(), "{why}");
        assert_eq!(reads[0]["ok"], false, "{why}");
        assert_eq!(reads[0]["why"], why);
        let raw = serde_json::to_string(&reads).unwrap();
        assert!(!raw.contains("502"), "{raw}");
    }
}

enum MergedRead {
    Reused,
    Whole,
}

fn merged_read(kept: BranchState, tip_now: Option<&str>) -> MergedRead {
    let merged = PrNumber::new(7);
    let mut picture = base_picture(7, "ann");
    picture.merged = true;
    picture.branch_state = kept;
    let cache = RepoProbeCache {
        pictures: HashMap::from([(merged, picture)]),
        ..RepoProbeCache::default()
    };
    let mut probe = MovedRepo::probe(&[], &base_main_runs());
    probe
        .merged_tips
        .insert(merged, tip_now.map(|tip| tip.parse().unwrap()));
    let plan = ProbePlan::of(&cache, &probe, &[], &[merged], &[], Some(&[]));
    let reused: Vec<PrNumber> = plan.reused.iter().map(|one| one.number).collect();
    match (reused.as_slice(), plan.need_full.as_slice()) {
        ([one], []) if *one == merged => MergedRead::Reused,
        ([], [one]) if *one == merged => MergedRead::Whole,
        (reused, whole) => panic!("reused {reused:?}, whole {whole:?}"),
    }
}

fn branch_kept_at(tip: Option<&str>) -> BranchState {
    BranchState {
        branch_there: true,
        branch_tip: tip.map(|tip| tip.parse().unwrap()),
        ..BranchState::default()
    }
}

#[test]
fn a_merged_pr_is_read_whole_again_only_when_its_branch_moved_or_went() {
    let same = merged_read(branch_kept_at(Some(HEAD_OID)), Some(HEAD_OID));
    assert!(matches!(same, MergedRead::Reused), "the same tip");
    let moved = merged_read(branch_kept_at(Some(HEAD_OID)), Some(HEAD_OID_TWO));
    assert!(matches!(moved, MergedRead::Whole), "a push after the merge");
    let gone = merged_read(branch_kept_at(Some(HEAD_OID)), None);
    assert!(matches!(gone, MergedRead::Whole), "deleted since");
    let still_gone = merged_read(BranchState::default(), None);
    assert!(matches!(still_gone, MergedRead::Reused), "still deleted");
}

#[test]
fn a_merged_picture_kept_before_the_tip_was_read_is_read_whole_once() {
    let there = merged_read(branch_kept_at(None), Some(HEAD_OID));
    assert!(matches!(there, MergedRead::Whole), "its branch is there");
    let gone = merged_read(branch_kept_at(None), None);
    assert!(matches!(gone, MergedRead::Whole), "its branch went since");
}

#[test]
fn a_merged_pr_keeps_its_old_tip_until_the_whole_read_that_names_the_push_works() {
    let mut sb = Sandbox::new("merged-tip-kept");
    let now = 1_800_000_000;
    let repos = [orders()];
    let _ = MovedRepo::seed(&mut sb, now, 0);
    let number = PrNumber::new(7);
    let mut picture = base_picture(7, "ann");
    picture.merged = true;
    picture.branch_state = branch_kept_at(Some(HEAD_OID));
    seed_open_pr(&mut sb, now, &picture, "");
    let mut ctx = sb.ctx(now);
    let pr = PullRequest::load(&ctx, &picture.key).unwrap();
    pr.enter(&mut ctx, Pr::Merged, Who::Check, "merged")
        .unwrap();

    let kept_tip = |sb: &Sandbox| {
        let kept = Keep::on(&sb.conn).picture(PR, "orders#7").unwrap();
        let kept: Picture = serde_json::from_str(&kept.unwrap()).unwrap();
        kept.branch_state.branch_tip
    };
    let moved = || {
        ProbeHost::default().with_probe(move |_, _, _, _| {
            let mut probe = MovedRepo::probe(&[], &base_main_runs());
            probe.merged_tips.insert(number, HEAD_OID_TWO.parse().ok());
            Ok(probe)
        })
    };

    let no_pr = moved().with_prs(|_, _, _| Err(HostError::Said("HTTP 502".into())));
    let _ = sb.read_and_keep(now + 60, &no_pr, &repos);
    assert_eq!(no_pr.last_prs(), [number]);
    assert_eq!(kept_tip(&sb), HEAD_OID.parse().ok());

    let no_document = moved().with_doc(move |_, numbers, _, _| {
        assert_eq!(numbers, [number]);
        Err(HostError::Said("HTTP 502".into()))
    });
    let _ = sb.read_and_keep(now + 120, &no_document, &repos);
    assert_eq!(no_document.doc_calls(), 1);
    assert_eq!(kept_tip(&sb), HEAD_OID.parse().ok());

    let working = moved().with_doc(move |_, numbers, _, _| {
        assert_eq!(numbers, [number]);
        let mut node = pr_node(7, "Merged");
        node["merged"] = json!(true);
        node["closed"] = json!(true);
        node["headRef"]["target"] = json!({"oid": HEAD_OID_TWO, "history": {"nodes": [
            {"oid": HEAD_OID_TWO, "messageHeadline": "Pushed after the merge"},
            {"oid": HEAD_OID, "messageHeadline": "Merged"},
        ]}});
        Ok(RepoDocument {
            open: Vec::new(),
            batch: batch_of(&[node]),
            branches: Vec::new(),
            main_runs: MainRuns(Ok(Vec::new())),
        })
    });
    let _ = sb.read_and_keep(now + 180, &working, &repos);
    assert_eq!(kept_tip(&sb), HEAD_OID_TWO.parse().ok());
}
