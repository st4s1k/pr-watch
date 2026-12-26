use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Mutex, PoisonError};

use prw_core::cli::provider::{MockProvider, Provider};
use prw_core::git::{Failed, Git, MockGit};
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::{
    Compared, GitHost, Keyed, MockGitHost, PrBatch, PrState, RepoDocument, Wrote,
};
use prw_core::jira::Fail;
use prw_core::notifier::{MockNotifier, Notifier};
use prw_core::programs::{MockPrograms, Programs};
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::{MockSessions, Sessions};
struct SystemClock;

impl prw_types::clocks::Clock for SystemClock {
    fn now(&self) -> i64 {
        prw_types::clock::now()
    }

    fn begin(&self) -> std::time::Instant {
        prw_types::clock::begin()
    }

    fn elapsed(&self, since: std::time::Instant) -> f64 {
        prw_types::clock::elapsed(since)
    }

    fn sleep(&self, secs: f64) -> prw_types::clocks::Sleeping {
        Box::pin(tokio::time::sleep(prw_types::clock::real(secs)))
    }
}
use prw_core::table::Who;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_core::tokens::Tokens;
use prw_pr::check::{Check, Progress};
use prw_pr::engine::{Ctx, PR};
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_push::note::PushNote;
use prw_store::check::Place;
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{self, Db};
use prw_types::clocks::Clock;
use prw_types::failure::refused;
use prw_types::statedir::StateDir;
use prw_types::PrNumber;
use serde_json::json;

use super::*;
use crate::checker::Checker;
use crate::livework::LiveWork;
use crate::parts::BackendParts;

const ONE: &str = "orders#7";
const TWO: &str = "orders#8";
const READ: &str = "aaaa111122223333444455556666777788889999";
const MINE: &str = "bbbb111122223333444455556666777788889999";
const LONG: Duration = Duration::from_secs(60);
const JOBS: usize = 8;
const STEADY_LOCKS: u64 = 21;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    Lands,
    Refused,
    QuitsBeforeTheWrite,
    QuitsAfterTheWrite,
    QuitsAfterTheRow,
}

impl Fate {
    fn quits(self, here: Fate) {
        assert!(self != here, "the app quits here");
    }
}

struct Remote {
    head: Mutex<String>,
    asked: Mutex<usize>,
    landed: Mutex<usize>,
    title: Mutex<String>,
    own_steps: Mutex<usize>,
}

impl Remote {
    fn new() -> Arc<Remote> {
        Arc::new(Remote {
            head: Mutex::new(READ.into()),
            asked: Mutex::new(0),
            landed: Mutex::new(0),
            title: Mutex::new("As it was".into()),
            own_steps: Mutex::new(0),
        })
    }

    fn landed(&self) -> usize {
        *self.landed.lock().unwrap()
    }

    fn asked(&self) -> usize {
        *self.asked.lock().unwrap()
    }

    fn take(&self, read: &str, fate: Fate) -> Result<(), Failed> {
        *self.asked.lock().unwrap() += 1;
        if fate == Fate::Refused {
            return Err(Failed::Said("remote rejected: protected branch".into()));
        }
        let mut head = self.head.lock().unwrap();
        if *head != read {
            return Err(Failed::Said("stale info".into()));
        }
        *head = MINE.into();
        *self.landed.lock().unwrap() += 1;
        Ok(())
    }
}

struct Parts {
    remote: Arc<Remote>,
    git: MockGit,
    host: MockGitHost,
    sessions: MockSessions,
    programs: MockPrograms,
    claude: std::sync::Arc<MockProvider>,
    sorting: crate::Sorting,
    notifier: MockNotifier,
    board: MockTicketBoard,
}

impl Parts {
    fn shared(remote: &Arc<Remote>, numbers: &'static [u64], fate: Fate) -> Arc<dyn BackendParts> {
        let mut board = MockTicketBoard::new();
        board
            .expect_sign_in()
            .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
        board
            .expect_check_login()
            .returning(|| Err(Fail::NoLogin("no login".into())));
        board.expect_site().return_const(String::new());
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        let claude = std::sync::Arc::new(MockProvider::new());
        Arc::new(Parts {
            remote: Arc::clone(remote),
            git: Self::git(remote, fate),
            host: Self::host(remote, numbers, fate),
            sessions,
            programs: MockPrograms::new(),
            sorting: crate::Sorting::new(std::sync::Arc::clone(&claude) as _),
            claude,
            notifier: MockNotifier::new(),
            board,
        })
    }

    fn git(remote: &Arc<Remote>, fate: Fate) -> MockGit {
        let mut git = MockGit::new();
        git.expect_resolve().returning(|_, _| None);
        git.expect_expanded_url().returning(|_| None);
        git.expect_worktrees().returning(|_| Ok(Vec::new()));
        git.expect_staged().returning(|_| Ok(false));
        git.expect_unsaved().returning(|_| Ok(false));
        git.expect_rebasing().return_const(false);
        git.expect_write_tree()
            .returning(|_| Err(Failed::Said("no tree here".into())));
        let (at, landed) = (Arc::clone(remote), Arc::clone(remote));
        git.expect_head().returning(move |_| {
            if landed.landed() > 0 {
                fate.quits(Fate::QuitsAfterTheWrite);
            }
            Ok(MINE.parse().unwrap())
        });
        git.expect_remote_head()
            .returning(move |_, _| Ok(at.head.lock().unwrap().parse().ok()));
        let remote = Arc::clone(remote);
        git.expect_push_leased().returning(move |_, _, read| {
            fate.quits(Fate::QuitsBeforeTheWrite);
            remote.take(read.as_str(), fate)
        });
        git
    }

    fn host(remote: &Arc<Remote>, numbers: &'static [u64], fate: Fate) -> MockGitHost {
        let mut host = MockGitHost::new();
        host.expect_my_teams().returning(|_| Ok(Vec::new()));
        host.expect_check_runs().returning(|_, _| Ok(Vec::new()));
        host.expect_branches().returning(|_, _| Ok(Vec::new()));
        host.expect_behind().returning(|_, _, _, _| {
            Ok(Compared {
                behind: 0,
                base: READ.parse().unwrap(),
            })
        });
        host.expect_clone_repo()
            .returning(|_, _| Err(Failed::Said("no clone here".into())));
        host.expect_state().return_const(PrState::Open);
        host.expect_login().returning(|_| Ok("me".parse().unwrap()));
        let asked = Arc::clone(remote);
        host.expect_prs().returning(move |_, wanted, _| {
            Ok(PrBatch {
                main: "main".into(),
                main_sha: READ.parse().ok(),
                prs: wanted
                    .iter()
                    .map(|number| Self::pr(&asked, number.get()))
                    .collect(),
            })
        });
        let remote_probe = Arc::clone(remote);
        host.expect_repo_probe().returning(move |_, _, _, _| {
            let title = remote_probe.title.lock().unwrap().clone();
            let head = remote_probe.head.lock().unwrap().clone();
            let mut prs = std::collections::HashMap::new();
            for number in numbers {
                let n = PrNumber::new(*number);
                prs.insert(
                    n,
                    prw_core::githost::PrSign {
                        number: n,
                        updated_at: title.clone(),
                        head_ref_oid: head.clone(),
                        base_ref_name: "main".into(),
                        mergeable: "MERGEABLE".into(),
                        merge_state_status: "CLEAN".into(),
                        ..Default::default()
                    },
                );
            }
            Ok(prw_core::githost::RepoProbe {
                main: "main".into(),
                main_sha: READ.parse().ok(),
                open: numbers.iter().copied().map(PrNumber::new).collect(),
                prs,
                ..Default::default()
            })
        });
        let remote = Arc::clone(remote);
        host.expect_repo_document().returning(move |_, _, _, _| {
            let prs = numbers.iter().map(|number| Self::pr(&remote, *number));
            Ok(RepoDocument {
                open: numbers.iter().copied().map(PrNumber::new).collect(),
                batch: PrBatch {
                    main: "main".into(),
                    main_sha: READ.parse().ok(),
                    prs: prs.collect(),
                },
                branches: Vec::new(),
                ..Default::default()
            })
        });
        host.expect_comment_once().returning(move |_, _, _| {
            fate.quits(Fate::QuitsAfterTheRow);
            Wrote::Done(String::new())
        });
        host
    }

    fn pr(remote: &Remote, number: u64) -> Keyed<PrNumber, RemotePr> {
        let mut node = testkit::Whole::pr();
        for talk in ["comments", "reviews", "reviewThreads", "reviewRequests"] {
            node[talk] = json!({"totalCount": 0, "nodes": []});
        }
        node["commits"]["nodes"][0]["commit"]["statusCheckRollup"] = json!(null);
        node["number"] = json!(number);
        node["title"] = json!(*remote.title.lock().unwrap());
        node["headRefOid"] = json!(*remote.head.lock().unwrap());
        node["headRefName"] = json!(format!("topic-{number}"));
        Keyed {
            key: PrNumber::new(number),
            result: Ok(Some(RemotePr::read(&node).unwrap())),
        }
    }
}

impl BackendParts for Parts {
    fn git(&self) -> Option<&dyn Git> {
        Some(&self.git)
    }
    fn git_or(&self) -> Result<&dyn Git, &str> {
        Ok(&self.git)
    }
    fn host(&self) -> Option<&dyn GitHost> {
        Some(&self.host)
    }
    fn host_or(&self) -> Result<&dyn GitHost, &str> {
        Ok(&self.host)
    }
    fn feed(&self) -> Option<&dyn ReleaseFeed> {
        None
    }
    fn sessions(&self) -> &dyn Sessions {
        &self.sessions
    }
    fn programs(&self) -> &dyn Programs {
        &self.programs
    }
    fn claude(&self) -> &dyn Provider {
        &*self.claude
    }
    fn sorting(&self) -> &crate::Sorting {
        &self.sorting
    }
    fn notifier(&self) -> &dyn Notifier {
        &self.notifier
    }
    fn board(&self) -> &dyn TicketBoard {
        &self.board
    }
    fn tokens(&self) -> &dyn Tokens {
        &crate::parts::NoTokens
    }
    fn watcher_clock(&self) -> Arc<dyn Clock> {
        Arc::new(SystemClock)
    }
    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(MockNotifier::new())
    }
    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        None
    }
    fn own_steps(&self, registry: &mut Registry) {
        let remote = Arc::clone(&self.remote);
        registry.add_step(Place::After, move |_| {
            *remote.own_steps.lock().unwrap() += 1;
        });
    }
}

#[derive(Default)]
struct Gated {
    ran: Mutex<Vec<String>>,
    entered: Mutex<Option<SyncSender<String>>>,
    gate: Mutex<Vec<(String, Receiver<()>)>>,
}

impl Gated {
    fn holding(&self, key: &str) -> SyncSender<()> {
        let (opens, waits) = sync_channel(1);
        self.gate.lock().unwrap().push((key.into(), waits));
        opens
    }

    fn entered(&self) -> Receiver<String> {
        let (tells, hears) = sync_channel(JOBS);
        *self.entered.lock().unwrap() = Some(tells);
        hears
    }

    fn times(&self, key: &str) -> usize {
        let ran = self.ran.lock().unwrap();
        ran.iter().filter(|at| *at == key).count()
    }
}

impl JobWork for Gated {
    fn run(&self, key: &str, _work: PrWork) -> Result<(), Failure> {
        self.ran.lock().unwrap().push(key.into());
        if let Some(tells) = &*self.entered.lock().unwrap() {
            tells.send(key.into()).unwrap();
        }
        let gate = {
            let mut gates = self.gate.lock().unwrap();
            let at = gates.iter().position(|(held, _)| held == key);
            at.map(|at| gates.remove(at).1)
        };
        if let Some(waits) = gate {
            let _ = waits.recv();
        }
        Err(refused("the job says why"))
    }
}

struct App {
    folder: PathBuf,
    state_dir: StateDir,
}

impl App {
    fn new(name: &str, numbers: &[u64]) -> App {
        let folder = std::env::temp_dir().join(format!("prw-prjobs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("worktree").join(".git")).unwrap();
        let state_dir = StateDir::new(&folder);
        let config = json!({"notifications": false, "auto_review": {"on": false},
            "repos": [{"repo": "acme/orders", "name": "orders", "me": "me"}]});
        std::fs::write(state_dir.config(), config.to_string()).unwrap();
        let app = App { folder, state_dir };
        for number in numbers {
            app.pushing(&format!("orders#{number}"));
        }
        app
    }

    fn with<T>(&self, act: impl FnOnce(&mut Ctx) -> T) -> T {
        let mut conn = self.conn();
        let registry = Checker::default_registry();
        let settings = prw_core::config::Settings::of(&self.state_dir);
        act(&mut Ctx::new(
            &mut conn,
            &registry,
            &self.state_dir,
            &settings,
        ))
    }

    fn conn(&self) -> Db {
        store::open(&self.state_dir.db()).unwrap()
    }

    fn pushing(&self, key: &str) {
        let picture = Picture {
            key: key.into(),
            mine: true,
            head: READ.parse().ok(),
            branch: "topic".into(),
            ..Picture::default()
        };
        let staged = keep::Staged {
            folder: self.folder.join("worktree").to_string_lossy().into_owned(),
            head: READ.parse().ok(),
            read: READ.parse().ok(),
        };
        self.with(|ctx| {
            let facts = serde_json::to_string(&picture).unwrap();
            let kept = keep::Keep::on(ctx.conn);
            kept.put_picture(PR, key, ctx.now, &facts).unwrap();
            kept.put_staged(key, &staged, ctx.now).unwrap();
            PullRequest::first_seen(ctx, key, PrEvent::SeenDraft, Pr::Draft).unwrap();
            for to in [Pr::InReview, Pr::Pushing] {
                let pr = PullRequest::load(ctx, key).unwrap();
                pr.enter(ctx, to, Who::App, "set up").unwrap();
            }
            PushNote::keep_for(ctx, key, "What the push brings.").unwrap();
        });
    }

    fn state(&self, key: &str) -> Pr {
        self.with(|ctx| PullRequest::load(ctx, key).unwrap().state())
    }

    fn title(&self, key: &str) -> String {
        self.with(|ctx| ctx.picture(key).unwrap().title)
    }

    fn act_locks(&self, registry: &Registry, keys: &[&str]) -> u64 {
        let mut conn = self.conn();
        let settings = prw_core::config::Settings::of(&self.state_dir);
        let repos = settings.watched();
        let mut found: Vec<Picture> = keys
            .iter()
            .filter_map(|key| Picture::kept(&conn, key))
            .collect();
        assert_eq!(found.len(), keys.len(), "a picture is missing");
        let mut ctx = Ctx::new(&mut conn, registry, &self.state_dir, &settings);
        let before = ctx.conn.read_locks();
        Checker::acted(&mut ctx.round(&repos, &[], &mut found), &[]);
        ctx.conn.read_locks() - before
    }

    fn moves(&self, key: &str) -> Vec<String> {
        self.conn()
            .rx()
            .query_map(
                "SELECT frm || ' ' || \"to\" || ' ' || \"by\" FROM moves \
                 WHERE tbl = 'pr' AND key = ?1 ORDER BY id",
                [key],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn check(&self, parts: &Arc<dyn BackendParts>, registry: Arc<Registry>) -> Vec<String> {
        let checker = Checker::new(self.state_dir.clone(), registry, Arc::clone(parts));
        let mut told = Vec::new();
        let report = checker.check(&mut |progress| {
            if let Progress::Act { lines } = progress {
                told.extend(lines.into_iter().map(|(text, _)| text));
            }
        });
        let report = report.unwrap_or_else(|why| panic!("{}", why.line));
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert!(report.unread.is_empty(), "{:?}", report.unread);
        assert!(!report.found.is_empty(), "no PR was read");
        told
    }

    fn jobs(work: Arc<dyn JobWork>) -> (PrJobs, Receiver<()>) {
        let (tells, hears) = sync_channel(JOBS);
        let tells = Mutex::new(tells);
        let ended = move || {
            let tells = tells.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = tells.send(());
        };
        let closing = CancellationToken::new();
        let jobs = PrJobs::new(InFlight::new(), work, closing, Arc::new(ended));
        (jobs, hears)
    }

    fn live(&self, parts: &Arc<dyn BackendParts>) -> PrJobs {
        let work = LiveWork {
            state_dir: self.state_dir.clone(),
            parts: Arc::clone(parts),
        };
        Self::jobs(Arc::new(work)).0
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn beside(parts: &Arc<dyn BackendParts>, jobs: &PrJobs) -> Arc<Registry> {
    Checker::registry_with(parts, Arc::new(jobs.clone()))
}

#[test]
fn check_during_running_job_reads_pr_skips_act_and_acts_after_job_ends() {
    let app = App::new("during", &[7, 8]);
    let remote = Remote::new();
    let parts = Parts::shared(&remote, &[7, 8], Fate::Lands);
    let work = Arc::new(Gated::default());
    let opens = work.holding(ONE);
    let (jobs, ended) = App::jobs(Arc::clone(&work) as Arc<dyn JobWork>);

    let told = app.check(&parts, beside(&parts, &jobs));
    assert!(jobs.is_running(ONE), "the round ended, its push runs on");
    let started = |told: &[String], named: &str| told.iter().any(|line| line.contains(named));
    assert!(started(&told, "orders #7 started"), "{told:?}");
    assert!(started(&told, "orders #8 started"), "{told:?}");
    ended.recv_timeout(LONG).unwrap();

    let before = app.moves(ONE);
    *remote.title.lock().unwrap() = "Said anew".into();
    let told = app.check(&parts, beside(&parts, &jobs));
    assert_eq!(app.title(ONE), "Said anew", "its facts are read");
    assert_eq!(app.moves(ONE), before, "no move is written");
    assert!(!started(&told, "orders #7"), "{told:?}");
    assert!(started(&told, "orders #8 started"), "{told:?}");
    ended.recv_timeout(LONG).unwrap();
    assert_eq!((work.times(ONE), work.times(TWO)), (1, 2));

    opens.send(()).unwrap();
    assert_eq!(jobs.left_after(LONG), 0);
    let told = app.check(&parts, beside(&parts, &jobs));
    assert!(started(&told, "orders #7 started"), "{told:?}");
    assert_eq!(jobs.left_after(LONG), 0);
    assert_eq!(work.times(ONE), 2);
}

#[test]
fn failed_job_releases_guard_records_once_and_does_not_reopen_check() {
    let app = App::new("failed", &[7]);
    let remote = Remote::new();
    let parts = Parts::shared(&remote, &[7], Fate::Refused);
    let jobs = app.live(&parts);

    app.check(&parts, beside(&parts, &jobs));
    assert_eq!(jobs.left_after(LONG), 0, "never running for ever");
    assert_eq!(app.state(ONE), Pr::YourCall);
    let refusals = |app: &App| {
        let moves = app.moves(ONE);
        moves
            .iter()
            .filter(|row| row.contains("pushing your_call"))
            .count()
    };
    assert_eq!(refusals(&app), 1, "{:?}", app.moves(ONE));

    app.check(&parts, beside(&parts, &jobs));
    assert_eq!(jobs.left_after(LONG), 0);
    assert_eq!(refusals(&app), 1, "no second record");
    assert_eq!(remote.asked(), 1, "no extra retry");
}

#[test]
fn quit_mid_job_leaves_no_stuck_running_and_push_does_not_repeat() {
    for (name, quit) in [
        ("before-write", Fate::QuitsBeforeTheWrite),
        ("after-write", Fate::QuitsAfterTheWrite),
        ("after-row", Fate::QuitsAfterTheRow),
    ] {
        let app = App::new(name, &[7]);
        let remote = Remote::new();
        let parts = Parts::shared(&remote, &[7], quit);
        let jobs = app.live(&parts);
        app.check(&parts, beside(&parts, &jobs));
        assert_eq!(jobs.left_after(LONG), 0, "{name}");
        let landed = usize::from(quit != Fate::QuitsBeforeTheWrite);
        assert_eq!(remote.landed(), landed, "{name}");
        assert_eq!(app.state(ONE), Pr::Pushing, "{name}: the job was cut off");

        let parts = Parts::shared(&remote, &[7], Fate::Lands);
        let jobs = app.live(&parts);
        assert!(!jobs.is_running(ONE), "{name}");
        app.check(&parts, beside(&parts, &jobs));
        assert_eq!(jobs.left_after(LONG), 0, "{name}");
        assert_eq!(remote.landed(), 1, "{name}: pushed once in all");
        assert_ne!(app.state(ONE), Pr::Pushing, "{name}");
    }
}

#[test]
fn two_asks_for_same_pr_run_one_job_while_other_prs_run_beside() {
    let work = Arc::new(Gated::default());
    let entered = work.entered();
    let opens = [work.holding(ONE), work.holding(TWO)];
    let (jobs, _ended) = App::jobs(Arc::clone(&work) as Arc<dyn JobWork>);

    assert_eq!(jobs.spawn(ONE, PrWork::Rebase), Some(Enqueued::Started));
    assert_eq!(jobs.spawn(TWO, PrWork::Push), Some(Enqueued::Started));
    let beside = [(); 2].map(|()| entered.recv_timeout(LONG).unwrap());
    assert_ne!(beside[0], beside[1], "both run at the same time");
    assert_eq!(
        jobs.spawn(ONE, PrWork::Push),
        Some(Enqueued::AlreadyRunning)
    );
    assert!(jobs.flights.try_enter(ONE).is_none(), "a press waits");

    for gate in opens {
        gate.send(()).unwrap();
    }
    assert_eq!(jobs.left_after(LONG), 0);
    assert_eq!((work.times(ONE), work.times(TWO)), (1, 1));
    assert!(jobs.flights.try_enter(ONE).is_some());
}

#[test]
fn a_press_works_on_its_own_pr_itself_and_a_check_leaves_that_pr() {
    let work = Arc::new(Gated::default());
    let (jobs, _ended) = App::jobs(Arc::clone(&work) as Arc<dyn JobWork>);
    let press = jobs.flights.try_enter(ONE).unwrap();
    let pressed = PressJobs(jobs.clone());

    assert!(!pressed.is_running(ONE), "its own press does not stop it");
    assert_eq!(pressed.spawn(ONE, PrWork::Push), None, "it does it itself");
    assert_eq!(pressed.spawn(TWO, PrWork::Push), Some(Enqueued::Started));
    assert!(jobs.is_running(ONE), "a check leaves the PR to the press");
    assert_eq!(
        jobs.spawn(ONE, PrWork::Push),
        Some(Enqueued::AlreadyRunning)
    );
    drop(press);
    assert_eq!(jobs.left_after(LONG), 0);
    assert_eq!((work.times(ONE), work.times(TWO)), (0, 1));
}

#[test]
fn a_check_with_jobs_runs_the_steps_the_app_adds() {
    let app = App::new("own-steps", &[7]);
    let remote = Remote::new();
    let parts = Parts::shared(&remote, &[7], Fate::Lands);
    let (jobs, _ended) = App::jobs(Arc::new(Gated::default()));

    app.check(&parts, beside(&parts, &jobs));
    assert_eq!(jobs.left_after(LONG), 0);
    assert_eq!(*remote.own_steps.lock().unwrap(), 1);
}

#[test]
fn no_job_starts_once_the_app_stops() {
    let work = Arc::new(Gated::default());
    let (jobs, _ended) = App::jobs(Arc::clone(&work) as Arc<dyn JobWork>);
    jobs.closing.cancel();
    assert_eq!(jobs.spawn(ONE, PrWork::Push), Some(Enqueued::Closing));
    assert!(!jobs.is_running(ONE));
    assert_eq!(work.times(ONE), 0);
}

#[test]
fn a_push_beside_the_round_leaves_the_same_card_as_one_inside_it() {
    let pushed = |name: &str, is_beside: bool| {
        let app = App::new(name, &[7]);
        let remote = Remote::new();
        let parts = Parts::shared(&remote, &[7], Fate::Lands);
        if is_beside {
            let jobs = app.live(&parts);
            app.check(&parts, beside(&parts, &jobs));
            assert_eq!(jobs.left_after(LONG), 0);
        } else {
            app.check(&parts, Checker::full_registry(&parts));
        }
        assert_eq!(remote.landed(), 1, "{name}");
        (app.state(ONE), app.moves(ONE))
    };
    assert_eq!(pushed("beside", true), pushed("inside", false));
}

#[test]
fn a_steady_round_of_four_prs_takes_no_more_read_locks_than_counted() {
    let app = App::new("steady", &[]);
    drop(app.conn());
    let remote = Remote::new();
    let parts = Parts::shared(&remote, &[7, 8, 9, 10], Fate::Lands);
    let registry = Checker::full_registry(&parts);
    app.check(&parts, Arc::clone(&registry));
    let locks = app.act_locks(
        &registry,
        &["orders#7", "orders#8", "orders#9", "orders#10"],
    );
    assert!(locks <= STEADY_LOCKS, "{locks} read locks");
}
