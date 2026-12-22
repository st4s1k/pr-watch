use std::fs;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use prw_action::action::{Button, FixButton, LoopButton, Tell};
use prw_answers::actions::Pressed;
use prw_answers::merged::{MergedBranch, MergedPr, MergedPress};
use prw_answers::refusal::Refusal;
use prw_core::cli::provider::{MockProvider, Provider};
use prw_core::git::{Failed, Git, MockGit};
use prw_core::githost::{GitHost, HostComment, Keyed, MockGitHost, PrState, Wrote};
use prw_core::log::Logs;
use prw_core::notifier::{MockNotifier, Notifier};
use prw_core::programs::{MockPrograms, Programs};
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::{MockSessions, Sessions};
use prw_core::table::Who;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_core::tokens::Tokens;
use prw_pr::commentbefore::{Before, CommentBefore, Kept};
use prw_pr::engine::PR;
use prw_pr::event::PrEvent;
use prw_pr::lane::CtxLane;
use prw_pr::picture::{BranchState, Picture};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::applock::AppLock;
use prw_store::chat::Chat;
use prw_store::keep;
use prw_types::clocks::Clock;
use prw_types::footer::Footer;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::PressLane;
use crate::action::Buttons;
use crate::cardbuttons::CardButtons;
use crate::chatundo::ChatUndo;
use crate::checker::Checker;
use crate::fixpress::FixPress;
use crate::mergepress::MergePress;
use crate::parts::BackendParts;
use crate::runtime::tests::{Jobs, StillClock};
use crate::runtime::AppRuntime;
use prw_types::fresh_dir;

const KEY: &str = "orders#167";
const OFFER: &str = "review-offered";
const OFFERED: &str = "a000167";
const TIP: &str = "a000167";
const LOCK: &str = "review-lock";

struct Parts {
    git: MockGit,
    sessions: MockSessions,
    programs: MockPrograms,
    claude: std::sync::Arc<MockProvider>,
    sorting: crate::Sorting,
    notifier: MockNotifier,
    board: MockTicketBoard,
    host: MockGitHost,
    live: bool,
    check: Option<Inside>,
}

impl Parts {
    fn with(host: MockGitHost) -> Self {
        Self::of(host, MockGit::new(), false)
    }

    fn host(calls: impl FnOnce(&mut MockGitHost)) -> Self {
        let mut host = MockGitHost::new();
        calls(&mut host);
        Self::with(host)
    }

    fn of(host: MockGitHost, mut git: MockGit, live: bool) -> Self {
        git.expect_newest_tag().returning(|_| None);
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        let mut board = MockTicketBoard::new();
        board.expect_site().returning(String::new);
        board.expect_check_login().returning(|| Ok(()));
        board.expect_all_statuses().returning(|| Ok(Vec::new()));
        board.expect_me().returning(|| {
            Err(prw_core::jira::Fail::Failed {
                status: None,
                line: "no Jira here".into(),
            })
        });
        board
            .expect_sign_in()
            .returning(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved));
        let claude = std::sync::Arc::new(MockProvider::new());
        Self {
            git,
            sessions,
            programs: MockPrograms::new(),
            sorting: crate::Sorting::new(std::sync::Arc::clone(&claude) as _),
            claude,
            notifier: MockNotifier::new(),
            board,
            host,
            live,
            check: None,
        }
    }

    pub(super) fn pair(live: bool, setup: impl FnOnce(&mut MockGitHost, &mut MockGit)) -> Self {
        let (mut github, mut git) = (MockGitHost::new(), MockGit::new());
        setup(&mut github, &mut git);
        Self::of(github, git, live)
    }
}

impl BackendParts for Parts {
    fn git(&self) -> Option<&dyn Git> {
        self.live.then_some(&self.git as &dyn Git)
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        Ok(&self.git)
    }

    fn host(&self) -> Option<&dyn GitHost> {
        self.live.then_some(&self.host as &dyn GitHost)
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
        Arc::new(StillClock)
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(MockNotifier::new())
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
        if let Some(check) = &self.check {
            check.hold();
        }
        None
    }
}

struct Gate {
    entered: mpsc::Receiver<()>,
    go: mpsc::SyncSender<()>,
}

struct Inside {
    entered: mpsc::SyncSender<()>,
    go: Mutex<mpsc::Receiver<()>>,
}

impl Gate {
    fn pair() -> (Gate, Inside) {
        let (entered_tx, entered) = mpsc::sync_channel(8);
        let (go, go_rx) = mpsc::sync_channel(8);
        let inside = Inside {
            entered: entered_tx,
            go: Mutex::new(go_rx),
        };
        (Gate { entered, go }, inside)
    }

    fn wait_inside(&self) {
        self.entered
            .recv_timeout(Duration::from_secs(10))
            .expect("the host was never asked");
    }

    fn let_go(&self) {
        let _ = self.go.send(());
    }

    fn stays_empty(&self) {
        let entered = self.entered.recv_timeout(Duration::from_millis(500));
        assert_eq!(entered, Err(mpsc::RecvTimeoutError::Timeout));
    }
}

impl Inside {
    fn hold(&self) {
        let _ = self.entered.send(());
        let _ = self
            .go
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(10));
    }
}

struct Lean {
    runtime: Arc<AppRuntime>,
    dir: std::path::PathBuf,
}

struct Seed {
    state: Pr,
    shape: fn(&mut Picture),
    stopped: bool,
}

impl Seed {
    fn of(state: Pr) -> Seed {
        Seed {
            state,
            shape: |_| {},
            stopped: false,
        }
    }
}

impl Lean {
    async fn start(name: &str, parts: Parts) -> Lean {
        let (dir, state_dir, lock) = Self::home(name);
        let runtime = AppRuntime::start(state_dir, Arc::new(parts), lock, None, None)
            .await
            .unwrap();
        Lean { runtime, dir }
    }

    async fn start_idle(name: &str, parts: Parts) -> Lean {
        let (dir, state_dir, lock) = Self::home(name);
        let runtime = AppRuntime::start_idle(state_dir, Arc::new(parts), lock)
            .await
            .unwrap();
        Lean { runtime, dir }
    }

    fn home(name: &str) -> (std::path::PathBuf, StateDir, AppLock) {
        let dir = fresh_dir(&format!("prw-presses-{name}"));
        std::env::set_var("HOME", &dir);
        std::env::set_var("PR_WATCH_DEV_HOME", &dir);
        let state_dir = StateDir::new(&dir);
        fs::write(state_dir.config(), "{}").unwrap();
        prw_core::config::Settings::put(
            &state_dir,
            &["repos"],
            json!([{"repo": "acme/orders", "name": "orders"}]),
        )
        .unwrap();
        Logs::new(&state_dir).init();
        prw_store::power::Power::of(&state_dir).set(false).unwrap();
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        (dir, state_dir, lock)
    }

    async fn seed(&self, state: Pr) {
        self.seed_as(Seed::of(state)).await;
    }

    async fn seed_as(&self, seed: Seed) {
        let Seed {
            state,
            shape,
            stopped,
        } = seed;
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || {
            PressLane::on(&rt).write(move |ctx| {
                let mut picture = Picture {
                    key: KEY.into(),
                    mine: true,
                    branch: "feature/x-167".into(),
                    branch_state: BranchState {
                        branch_there: true,
                        branch_tip: TIP.parse().ok(),
                        ..BranchState::default()
                    },
                    ..Picture::default()
                };
                shape(&mut picture);
                let facts = serde_json::to_string(&picture).unwrap();
                keep::Keep::on(ctx.conn)
                    .put_picture(PR, KEY, ctx.now, &facts)
                    .unwrap();
                PullRequest::first_seen(ctx, KEY, PrEvent::SeenDraft, Pr::Draft).unwrap();
                let pr = PullRequest::load(ctx, KEY).unwrap();
                pr.enter(ctx, Pr::InReview, Who::App, "set up").unwrap();
                let steps = match state {
                    Pr::InReview => vec![],
                    Pr::MergeRefused => vec![Pr::Merging, Pr::MergeRefused],
                    other => vec![other],
                };
                for step in steps {
                    let pr = PullRequest::load(ctx, KEY).unwrap();
                    let who = if step.has_ended() {
                        Who::Check
                    } else {
                        Who::App
                    };
                    pr.enter(ctx, step, who, "set up").unwrap();
                }
                if stopped {
                    PullRequest::load(ctx, KEY).unwrap().stop(ctx).unwrap();
                }
                keep::Replies::on(ctx.conn)
                    .put(ctx.reg, KEY, "t-1", "thanks", ctx.now)
                    .unwrap();
                keep::Keep::on(ctx.conn)
                    .note_put(OFFER, KEY, OFFERED)
                    .unwrap();
            })
        })
        .await
        .unwrap()
        .unwrap();
    }

    async fn offer(&self, head: &'static str) {
        self.runtime
            .job(move |conn| keep::Keep::on(conn).note_put(OFFER, KEY, head))
            .await
            .unwrap()
            .unwrap();
    }

    async fn start_review(&self) {
        self.runtime
            .job(|conn| {
                keep::Keep::on(conn).note_put(LOCK, KEY, &json!({"head": OFFERED}).to_string())
            })
            .await
            .unwrap()
            .unwrap();
    }

    async fn offered(&self) -> Option<String> {
        self.runtime
            .job(|conn| keep::Keep::on(conn).note_get(OFFER, KEY))
            .await
            .unwrap()
            .unwrap()
    }

    fn press(
        &self,
        press: fn(&AppRuntime) -> (u16, Value),
    ) -> tokio::task::JoinHandle<(u16, Value)> {
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || press(&rt))
    }

    async fn end(self) {
        self.runtime.shutdown("test").await;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

async fn a_second_write_comes_back_at_once(runtime: &Arc<AppRuntime>) -> bool {
    let second = tokio::time::timeout(Duration::from_millis(100), runtime.job(|_| 7)).await;
    matches!(second, Ok(Ok(7)))
}

fn typed_reply(outcome: Result<String, Refusal>) -> (u16, Value) {
    match outcome {
        Ok(message) => (200, json!({"ok": true, "message": message})),
        Err(refusal) => refusal.status_and_json(),
    }
}

fn approve(rt: &AppRuntime) -> (u16, Value) {
    typed_reply(MergePress::approve_typed(
        rt,
        &KEY.parse().unwrap(),
        OFFERED,
    ))
}

fn post(rt: &AppRuntime) -> (u16, Value) {
    typed_reply(FixPress::post_typed(rt, &KEY.parse().unwrap(), "t-1"))
}

fn mark_ready(rt: &AppRuntime) -> (u16, Value) {
    let button = Button::Fix(FixButton::MarkReady(KEY.parse().unwrap()));
    let (ok, body) = CardButtons::held_button(rt, button).unwrap().unwrap();
    (u16::from(ok), body)
}

fn stands_at_tip(github: &mut MockGitHost) {
    github.expect_branch_tips().returning(|_, names, _| {
        Ok(names
            .iter()
            .map(|name| Keyed {
                key: name.clone(),
                result: Ok(TIP.parse().ok()),
            })
            .collect())
    });
}

fn at_tip(pr: MergedPr) -> MergedBranch {
    MergedBranch {
        pr,
        tip: TIP.parse().ok(),
    }
}

fn delete_branch(rt: &AppRuntime) -> (u16, Value) {
    typed_reply(
        MergePress::merged_press_typed(
            rt,
            &MergedPress::Branch(at_tip(MergedPr {
                repo: "orders".into(),
                pr: prw_types::PrNumber::new(167),
            })),
        )
        .map(|pressed| pressed.message),
    )
}

fn merged_list(numbers: &[u64]) -> Vec<MergedPr> {
    numbers
        .iter()
        .map(|number| MergedPr {
            repo: "orders".into(),
            pr: prw_types::PrNumber::new(*number),
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_list_press_names_what_was_refused_and_wakes_the_reader_when_one_was_done() {
    let parts = Parts::host(|github| {
        github.expect_open_prs_on().returning(|_, _| Ok(vec![]));
        stands_at_tip(github);
        github
            .expect_delete_branch()
            .times(1)
            .returning(|_, _| Wrote::Done(String::new()));
    });
    let lean = Lean::start_idle("list", parts).await;
    lean.seed(Pr::Merged).await;
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || {
        let refused = |press: MergedPress| -> Vec<MergedPr> {
            let pressed = MergePress::merged_press_typed(&rt, &press).unwrap();
            pressed.refused.into_iter().map(|one| one.pr).collect()
        };
        let none = merged_list(&[999]);
        let both = merged_list(&[167, 999]);
        let branches =
            |prs: &[MergedPr]| MergedPress::Branches(prs.iter().cloned().map(at_tip).collect());
        assert_eq!(refused(branches(&both)), none);

        let _ = rt.woken();
        assert_eq!(refused(branches(&none)), none);
        assert!(!rt.woken(), "nothing was done");
        assert_eq!(refused(branches(&both)), none);
        assert!(rt.woken(), "one branch is deleted already, one was refused");

        assert_eq!(refused(MergedPress::Clear(both)), none);
    })
    .await
    .unwrap();
    lean.end().await;
}

async fn held_press(
    name: &str,
    state: Pr,
    host: impl FnOnce(&mut MockGitHost, Inside),
    press: fn(&AppRuntime) -> (u16, Value),
) -> (bool, (u16, Value)) {
    let (gate, inside) = Gate::pair();
    let mut github = MockGitHost::new();
    host(&mut github, inside);
    Box::pin(gated(
        name,
        Seed::of(state),
        &gate,
        Parts::with(github),
        press,
    ))
    .await
}

async fn held_live_counted(
    name: &str,
    seed: Seed,
    calls: impl FnOnce(&mut MockGitHost, &mut MockGit, Inside),
    press: fn(&AppRuntime) -> (u16, Value),
) -> (bool, usize, (u16, Value)) {
    let (gate, inside) = Gate::pair();
    let parts = Parts::pair(true, |github, git| {
        github
            .expect_login()
            .returning(|_| Ok("me".parse().unwrap()));
        calls(github, git, inside);
    });
    Box::pin(gated_counted(name, seed, &gate, parts, press)).await
}

async fn gated_counted(
    name: &str,
    seed: Seed,
    gate: &Gate,
    parts: Parts,
    press: fn(&AppRuntime) -> (u16, Value),
) -> (bool, usize, (u16, Value)) {
    let lean = Lean::start(name, parts).await;
    lean.seed_as(seed).await;
    let pressed = lean.press(press);
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    let answer = pressed.await.unwrap();
    let opens = Checker::opens_for(&lean.runtime.state_dir);
    lean.end().await;
    (free, opens, answer)
}

async fn held_live(
    name: &str,
    seed: Seed,
    calls: impl FnOnce(&mut MockGitHost, &mut MockGit, Inside),
    press: fn(&AppRuntime) -> (u16, Value),
) -> (bool, (u16, Value)) {
    let (free, _, answer) = held_live_counted(name, seed, calls, press).await;
    (free, answer)
}

async fn gated(
    name: &str,
    seed: Seed,
    gate: &Gate,
    parts: Parts,
    press: fn(&AppRuntime) -> (u16, Value),
) -> (bool, (u16, Value)) {
    let (free, _, answer) = gated_counted(name, seed, gate, parts, press).await;
    (free, answer)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_presses_do_not_block_writer_mergepress() {
    let (free, answer) = Box::pin(held_press(
        "mergepress",
        Pr::InReview,
        |github, inside| {
            github.expect_approve().returning(move |_, _, _| {
                inside.hold();
                Wrote::Done("r1".into())
            });
        },
        approve,
    ))
    .await;
    assert!(free, "the writer waited on the approval call");
    assert_eq!(answer.0, 200, "{answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_presses_do_not_block_writer_fixpress() {
    let (free, answer) = Box::pin(held_press(
        "fixpress",
        Pr::InReview,
        |github, inside| {
            github.expect_thread_talk().returning(move |_, _| {
                inside.hold();
                Ok(None)
            });
        },
        post,
    ))
    .await;
    assert!(free, "the writer waited on GitHub");
    assert_eq!(answer.0, 409, "{answer:?}");
    assert!(
        answer.1["message"]
            .as_str()
            .unwrap()
            .contains("no longer on GitHub"),
        "{answer:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_presses_do_not_block_writer_cardbuttons() {
    let (free, answer) = Box::pin(held_press(
        "cardbuttons",
        Pr::InReview,
        |github, inside| {
            github.expect_ready().returning(move |_, _| {
                inside.hold();
                Wrote::Done(String::new())
            });
        },
        mark_ready,
    ))
    .await;
    assert!(free, "the writer waited on GitHub");
    assert_eq!(answer.0, 1, "{answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_presses_do_not_block_writer_merged_branch() {
    let (free, answer) = Box::pin(held_press(
        "branch",
        Pr::Merged,
        |github, inside| {
            github.expect_open_prs_on().returning(move |_, _| {
                inside.hold();
                Ok(Vec::new())
            });
            stands_at_tip(github);
            github
                .expect_delete_branch()
                .returning(|_, _| Wrote::Done(String::new()));
        },
        delete_branch,
    ))
    .await;
    assert!(free, "the writer waited on GitHub");
    assert_eq!(answer.0, 200, "{answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_press_that_lands_while_a_newer_head_is_offered_says_approved_and_keeps_that_offer() {
    let (gate, inside) = Gate::pair();
    let mut github = MockGitHost::new();
    let mut first = true;
    github.expect_approve().times(2).returning(move |_, _, _| {
        if std::mem::take(&mut first) {
            inside.hold();
            Wrote::Done("r1".into())
        } else {
            Wrote::Already
        }
    });
    let lean = Lean::start("stale", Parts::with(github)).await;
    lean.seed(Pr::InReview).await;

    let pressed = lean.press(approve);
    gate.wait_inside();
    lean.offer("b000167").await;
    gate.let_go();
    let landed = pressed.await.unwrap();
    assert_eq!(landed.0, 200, "{landed:?}");
    assert!(
        landed.1["message"]
            .as_str()
            .unwrap()
            .starts_with("Approved"),
        "{landed:?}"
    );
    assert_eq!(lean.offered().await.as_deref(), Some("b000167"));

    lean.offer(OFFERED).await;
    let rerun = lean.press(approve).await.unwrap();
    assert_eq!(rerun.0, 200, "{rerun:?}");
    assert_eq!(lean.offered().await, None);
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_press_approve_kept_when_a_review_starts_during_the_call() {
    let (gate, inside) = Gate::pair();
    let parts = Parts::host(move |github| {
        github.expect_approve().times(1).returning(move |_, _, _| {
            inside.hold();
            Wrote::Done("r1".into())
        });
    });
    let lean = Lean::start("review-starts", parts).await;
    lean.seed(Pr::InReview).await;

    let pressed = lean.press(approve);
    gate.wait_inside();
    lean.start_review().await;
    gate.let_go();
    let kept = pressed.await.unwrap();
    assert_eq!(kept.0, 200, "{kept:?}");
    assert!(
        kept.1["message"].as_str().unwrap().starts_with("Approved"),
        "{kept:?}"
    );
    assert_eq!(lean.offered().await, None);
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_press_approve_refused_while_a_review_runs() {
    let parts = Parts::host(|github| {
        github.expect_approve().times(0);
    });
    let lean = Lean::start("review-runs", parts).await;
    lean.seed(Pr::InReview).await;
    lean.start_review().await;

    let refused = lean.press(approve).await.unwrap();
    assert_eq!(refused.0, 409, "{refused:?}");
    assert!(
        refused.1["message"]
            .as_str()
            .unwrap()
            .ends_with("a review is running on it: not approved"),
        "{refused:?}"
    );
    assert_eq!(lean.offered().await.as_deref(), Some(OFFERED));
    lean.end().await;
}

fn card(rt: &AppRuntime, button: Button<'_>) -> (u16, Value) {
    let (ok, body) = CardButtons::held_button(rt, button).unwrap().unwrap();
    (u16::from(ok), body)
}

fn rebase_ask(rt: &AppRuntime) -> (u16, Value) {
    card(
        rt,
        Button::RebaseNow {
            keys: vec![KEY],
            ask: true,
        },
    )
}

fn rebase_run(rt: &AppRuntime) -> (u16, Value) {
    card(
        rt,
        Button::RebaseNow {
            keys: vec![KEY],
            ask: false,
        },
    )
}

fn conflict_solve(rt: &AppRuntime) -> (u16, Value) {
    card(rt, Button::ConflictSolve(KEY.parse().unwrap()))
}

fn check_again(rt: &AppRuntime) -> (u16, Value) {
    PressLane::on(rt)
        .write(|ctx| {
            let pr = KEY.parse().unwrap();
            prw_merge::checks::Checks::call(ctx, &pr, "the check is flaky").unwrap();
        })
        .unwrap();
    card(rt, Button::CheckAgain(KEY.parse().unwrap()))
}

fn resume(rt: &AppRuntime) -> (u16, Value) {
    card(rt, Button::PrResume(KEY.parse().unwrap()))
}

fn tell_keep(rt: &AppRuntime) -> (u16, Value) {
    card(
        rt,
        Button::Fix(FixButton::Tell {
            pr: KEY.parse().unwrap(),
            how: Tell::Keep,
        }),
    )
}

fn push(rt: &AppRuntime) -> (u16, Value) {
    card(rt, Button::Fix(FixButton::Push(KEY.parse().unwrap())))
}

fn undo_comment(rt: &AppRuntime) -> (u16, Value) {
    let chat = Chat {
        id: "c-1".into(),
        spec: String::new(),
        args: Value::Null,
        session: String::new(),
        state: String::new(),
        hold: String::new(),
        at: 0,
        last: 0,
        seen: 0,
        model: String::new(),
        effort: String::new(),
        restart: false,
    };
    match ChatUndo::run(rt, &chat, &format!("undo-comment {KEY} 55 1")) {
        Ok(said) => (1, json!(said)),
        Err(why) => (0, json!(format!("{why:?}"))),
    }
}

fn clone_held(github: &mut MockGitHost, inside: Inside) {
    github.expect_clone_repo().returning(move |_, _| {
        inside.hold();
        Err(Failed::Said("no network in the test".into()))
    });
}

fn shaped(state: Pr, shape: fn(&mut Picture), stopped: bool) -> Seed {
    Seed {
        state,
        shape,
        stopped,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_rebase_now() {
    let seed = shaped(
        Pr::BehindMain,
        |picture| picture.main_diff.behind_main = true,
        false,
    );
    let (free, opens, answer) = held_live_counted(
        "rebase",
        seed,
        |github, _, inside| clone_held(github, inside),
        rebase_ask,
    )
    .await;
    assert!(free, "the writer waited on the fetch: {answer:?}");
    assert_eq!(opens, 0, "opened {opens} extra DB conn(s): {answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_rebase_now_run() {
    let seed = shaped(
        Pr::BehindMain,
        |picture| {
            picture.main_diff.behind_main = true;
            picture.head = "a000167".parse().ok();
            picture.base = "main".into();
        },
        false,
    );
    let (free, opens, answer) = held_live_counted(
        "rebase-run",
        seed,
        |github, git, inside| {
            git.expect_rebasing().returning(|_| false);
            clone_held(github, inside);
        },
        rebase_run,
    )
    .await;
    assert!(free, "the writer waited on the rebase fetch: {answer:?}");
    assert_eq!(opens, 0, "opened {opens} extra DB conn(s): {answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rebase_now_stale_writes_nothing() {
    let (gate, inside) = Gate::pair();
    let parts = Parts::pair(true, |github, git| {
        github
            .expect_login()
            .returning(|_| Ok("me".parse().unwrap()));
        github.expect_clone_repo().returning(|_, to| {
            fs::create_dir_all(to).unwrap();
            Ok(())
        });
        github.expect_commits().returning(move |_, _| {
            inside.hold();
            Ok(Vec::new())
        });
        git.expect_rebasing().returning(|_| false);
        git.expect_fetch().returning(|_, _| Ok(()));
        git.expect_has_commit().returning(|_, _| true);
        git.expect_prune_worktrees().returning(|_| ());
        git.expect_add_worktree().returning(|_, _, _| Ok(()));
        git.expect_files().returning(|_, _| Ok(Vec::new()));
        git.expect_default_branch().returning(|_| "main".into());
        git.expect_resolve()
            .returning(|_, _| "b000167".parse().ok());
        git.expect_rebase_onto()
            .returning(|_, _, _| Err(Failed::Said("rebase stopped".into())));
    });
    let lean = Lean::start("rebase-stale", parts).await;
    let seed = shaped(
        Pr::BehindMain,
        |picture| {
            picture.main_diff.behind_main = true;
            picture.head = "a000167".parse().ok();
            picture.base = "main".into();
        },
        false,
    );
    lean.seed_as(seed).await;

    let pressed = lean.press(rebase_run);
    gate.wait_inside();
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .write(|ctx| {
                PullRequest::load(ctx, KEY)
                    .unwrap()
                    .enter(ctx, Pr::YourCall, Who::App, "moved")
                    .unwrap();
            })
            .unwrap();
    })
    .await
    .unwrap();
    gate.let_go();
    let answer = pressed.await.unwrap();
    assert_eq!(answer.0, 0, "{answer:?}");
    let message = answer.1["message"].as_str().unwrap_or_default();
    assert!(message.contains("it changed"), "{answer:?}");
    let rt = Arc::clone(&lean.runtime);
    let (state, start_note) = tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .read(|ctx| {
                (
                    PullRequest::load(ctx, KEY).map(|pr| pr.state()),
                    keep::Keep::on(ctx.conn).note_get("rebase-start", KEY),
                )
            })
            .unwrap()
    })
    .await
    .unwrap();
    assert_eq!(state.unwrap(), Pr::YourCall);
    assert_eq!(start_note.unwrap(), None);
    assert_eq!(Checker::opens_for(&lean.runtime.state_dir), 0);
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_conflict_solve() {
    let (free, opens, answer) = held_live_counted(
        "conflict",
        Seed::of(Pr::ConflictsWithMain),
        |github, git, inside| {
            let mut first = true;
            git.expect_rebasing().returning(move |_| {
                if std::mem::take(&mut first) {
                    inside.hold();
                }
                false
            });
            github
                .expect_clone_repo()
                .returning(|_, _| Err(Failed::Said("no network in the test".into())));
        },
        conflict_solve,
    )
    .await;
    assert!(free, "the writer waited on git: {answer:?}");
    assert_eq!(opens, 0, "opened {opens} extra DB conn(s): {answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_check_again() {
    let (free, answer) = held_live(
        "check",
        Seed::of(Pr::CheckFailing),
        |github, _, inside| clone_held(github, inside),
        check_again,
    )
    .await;
    assert!(free, "the writer waited on the checkout: {answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_pr_resume() {
    let (free, answer) = held_live(
        "resume",
        shaped(Pr::Fixing, |_| {}, true),
        |github, _, inside| clone_held(github, inside),
        resume,
    )
    .await;
    assert!(free, "the writer waited on the checkout: {answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_fix_tell() {
    let (free, answer) = held_live(
        "tell",
        Seed::of(Pr::InReview),
        |github, _, inside| clone_held(github, inside),
        tell_keep,
    )
    .await;
    assert!(free, "the writer waited on the checkout: {answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_undo_comment() {
    let (free, answer) = held_live(
        "undo",
        Seed::of(Pr::InReview),
        |github, _, inside| {
            github.expect_conversation().returning(move |_, _| {
                inside.hold();
                Ok(vec![HostComment {
                    id: 55,
                    by: Some("me".into()),
                    body: Footer::Short.add("new"),
                }])
            });
            github
                .expect_edit_comment()
                .returning(|_, _, _| Wrote::Done(String::new()));
        },
        |rt| {
            let pr: prw_types::prkey::PrKey = KEY.parse().unwrap();
            let kept = Kept {
                last: 1,
                edits: vec![Before {
                    mark: 1,
                    review: false,
                    body: "old".into(),
                    wrote: Footer::Short.add("new"),
                    shown: false,
                }],
            };
            rt.job_blocking(move |conn| {
                CommentBefore { pr: &pr, id: "55" }
                    .keep(conn, &kept)
                    .unwrap();
            })
            .unwrap();
            undo_comment(rt)
        },
    )
    .await;
    assert!(free, "the writer waited on GitHub: {answer:?}");
    assert_eq!(answer.0, 1, "{answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_push_run() {
    let (gate, inside) = Gate::pair();
    let parts = Parts::pair(true, |github, git| {
        github
            .expect_login()
            .returning(|_| Ok("me".parse().unwrap()));
        github.expect_state().returning(move |_, _| {
            inside.hold();
            PrState::Open
        });
        github.expect_thread_talk().returning(|_, _| Ok(None));
        github
            .expect_reply()
            .returning(|_, _, _, _| Wrote::Done(String::new()));
        git.expect_staged().returning(|_| Ok(false));
        git.expect_push_leased().returning(|_, _, _| Ok(()));
        git.expect_head()
            .returning(|_| Ok("b000167".parse().unwrap()));
    });
    let lean = Lean::start("push-run", parts).await;
    let folder = lean.dir.join("worktree");
    let seed = shaped(
        Pr::Staged,
        |picture| {
            picture.head = "a000167".parse().ok();
            picture.base = "main".into();
        },
        false,
    );
    lean.seed_as(seed).await;
    let rt = Arc::clone(&lean.runtime);
    let folder_s = folder.display().to_string();
    tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .write(move |ctx| {
                keep::Keep::on(ctx.conn)
                    .put_staged(
                        KEY,
                        &keep::Staged {
                            folder: folder_s,
                            head: "a000167".parse().ok(),
                            read: "a000167".parse().ok(),
                        },
                        ctx.now,
                    )
                    .unwrap();
            })
            .unwrap();
    })
    .await
    .unwrap();

    let pressed = lean.press(push);
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    let answer = pressed.await.unwrap();
    assert!(free, "the writer waited on the push call: {answer:?}");
    assert_eq!(answer.0, 1, "{answer:?}");
    assert_eq!(Checker::opens_for(&lean.runtime.state_dir), 0);
    let rt = Arc::clone(&lean.runtime);
    let (state, staged, pushed_note) = tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .read(|ctx| {
                (
                    PullRequest::load(ctx, KEY).map(|pr| pr.state()),
                    keep::Keep::on(ctx.conn).staged(KEY),
                    keep::Keep::on(ctx.conn).note_get("pushed", KEY),
                )
            })
            .unwrap()
    })
    .await
    .unwrap();
    assert_eq!(state.unwrap(), Pr::InReview);
    assert!(staged.unwrap().is_none());
    assert!(pushed_note.unwrap().is_some());
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn push_stale_writes_nothing() {
    let (gate, inside) = Gate::pair();
    let parts = Parts::pair(true, |github, git| {
        github
            .expect_login()
            .returning(|_| Ok("me".parse().unwrap()));
        github.expect_state().returning(move |_, _| {
            inside.hold();
            PrState::Open
        });
        github.expect_thread_talk().returning(|_, _| Ok(None));
        github
            .expect_reply()
            .returning(|_, _, _, _| Wrote::Done(String::new()));
        git.expect_staged().returning(|_| Ok(false));
        git.expect_push_leased().returning(|_, _, _| Ok(()));
        git.expect_head()
            .returning(|_| Ok("b000167".parse().unwrap()));
    });
    let lean = Lean::start("push-stale", parts).await;
    let folder = lean.dir.join("worktree");
    let seed = shaped(
        Pr::Staged,
        |picture| {
            picture.head = "a000167".parse().ok();
            picture.base = "main".into();
        },
        false,
    );
    lean.seed_as(seed).await;
    let rt = Arc::clone(&lean.runtime);
    let folder_s = folder.display().to_string();
    tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .write(move |ctx| {
                keep::Keep::on(ctx.conn)
                    .put_staged(
                        KEY,
                        &keep::Staged {
                            folder: folder_s,
                            head: "a000167".parse().ok(),
                            read: "a000167".parse().ok(),
                        },
                        ctx.now,
                    )
                    .unwrap();
            })
            .unwrap();
    })
    .await
    .unwrap();

    let pressed = lean.press(push);
    gate.wait_inside();
    let rt = Arc::clone(&lean.runtime);
    tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .write(|ctx| {
                PullRequest::load(ctx, KEY)
                    .unwrap()
                    .enter(ctx, Pr::YourCall, Who::App, "moved")
                    .unwrap();
            })
            .unwrap();
    })
    .await
    .unwrap();
    gate.let_go();
    let answer = pressed.await.unwrap();
    assert_eq!(answer.0, 0, "{answer:?}");
    let message = answer.1["message"].as_str().unwrap_or_default();
    assert!(message.contains("it changed"), "{answer:?}");
    assert_eq!(Checker::opens_for(&lean.runtime.state_dir), 0);
    let rt = Arc::clone(&lean.runtime);
    let (state, staged, pushed_note) = tokio::task::spawn_blocking(move || {
        PressLane::on(&rt)
            .read(|ctx| {
                (
                    PullRequest::load(ctx, KEY).map(|pr| pr.state()),
                    keep::Keep::on(ctx.conn).staged(KEY),
                    keep::Keep::on(ctx.conn).note_get("pushed", KEY),
                )
            })
            .unwrap()
    })
    .await
    .unwrap();
    assert_eq!(state.unwrap(), Pr::YourCall);
    assert!(staged.unwrap().is_some());
    assert!(pushed_note.unwrap().is_none());
    lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn card_calls_do_not_block_writer_push_lock() {
    let lean = Lean::start("push", Parts::host(|_| {})).await;
    lean.seed(Pr::InReview).await;
    let state_dir = lean.runtime.state_dir.clone();
    let turn = prw_core::filelock::FileLock::wait(&state_dir.push_lock()).unwrap();
    let pressed = lean.press(push);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    drop(turn);
    let answer = pressed.await.unwrap();
    lean.end().await;
    assert!(free, "the writer waited on the push lock: {answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_review_press_refused_for_its_key_writes_one_actions_log_line() {
    let lean = Lean::start("refused-line", Parts::host(|_| {})).await;
    let state_dir = lean.runtime.state_dir.clone();
    let _first = lean.runtime.inflight.try_enter(KEY).unwrap();
    let rt = Arc::clone(&lean.runtime);
    let second = tokio::task::spawn_blocking(move || {
        card(
            &rt,
            Button::Review(prw_action::action::ReviewButton::Now {
                pr: KEY.parse().unwrap(),
                auto: false,
                ask: prw_types::AskFor::Full,
            }),
        )
    })
    .await
    .unwrap();
    assert_eq!(
        second,
        (
            0,
            json!({"ok": false, "message": "orders#167: already running"})
        )
    );
    let logged = fs::read_to_string(state_dir.log(prw_core::log::ACTIONS)).unwrap_or_default();
    let lines: Vec<&str> = logged
        .lines()
        .filter(|line| line.ends_with("orders#167: press refused, already running"))
        .collect();
    assert_eq!(lines.len(), 1, "{logged}");
    lean.end().await;
}

#[test]
fn review_now_with_auto_flies_under_the_key_of_its_pr() {
    let button = Button::Review(prw_action::action::ReviewButton::Now {
        pr: prw_types::prkey::PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(167)),
        auto: true,
        ask: prw_types::AskFor::Full,
    });
    assert_eq!(CardButtons::flight_key(&button).as_deref(), Some(KEY));
}

#[path = "reviewpresses.rs"]
mod reviewpresses;

#[derive(PartialEq, Eq)]
enum Power {
    On,
    ShutDown,
}

struct ManualNight {
    lean: Lean,
    gate: Gate,
}

impl ManualNight {
    async fn start(name: &str, power: Power, state: Pr) -> ManualNight {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let (gate, inside) = Gate::pair();
        let mut parts = Parts::host(|_| {});
        parts.check = Some(inside);
        let (dir, state_dir, lock) = Lean::home(name);
        for (key, value) in [
            (
                "working_hours",
                json!({"on": true, "from": "08:00", "to": "19:00"}),
            ),
            ("after_hours_interval", json!(0)),
        ] {
            prw_core::config::Settings::put(&state_dir, &[key], value).unwrap();
        }
        if power == Power::On {
            prw_store::power::Power::of(&state_dir).set(true).unwrap();
        }
        let runtime = AppRuntime::start(state_dir, Arc::new(parts), lock, None, None)
            .await
            .unwrap();
        let lean = Lean { runtime, dir };
        lean.seed(state).await;
        ManualNight { lean, gate }
    }

    async fn merge_again(&self) -> Result<Pressed, Refusal> {
        let rt = Arc::clone(&self.lean.runtime);
        tokio::task::spawn_blocking(move || {
            Buttons::press_button(&rt, Button::MergeAgain(KEY.parse().unwrap()), false)
        })
        .await
        .unwrap()
    }

    async fn ended(&self, checks: u64) {
        for _ in 0..1000 {
            if self.lean.runtime.watcher.status()["checks"].as_u64() >= Some(checks) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{checks} checks never ended");
    }

    async fn state(&self) -> String {
        self.lean
            .runtime
            .job(|conn| prw_store::door::MoveRow::last(conn, PR, KEY).unwrap())
            .await
            .unwrap()
            .unwrap()
            .to
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn try_the_merge_again_starts_one_check_at_night_in_manual() {
    let night = ManualNight::start("again-night", Power::On, Pr::MergeRefused).await;

    let answer = night.merge_again().await.unwrap();

    night.gate.wait_inside();
    night.gate.let_go();
    night.ended(1).await;
    night.gate.stays_empty();
    assert_eq!(answer.message, "orders #167: tries the merge again now");
    night.lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_try_the_merge_again_starts_no_check() {
    let night = ManualNight::start("again-refused", Power::On, Pr::InReview).await;

    let refusal = night.merge_again().await.unwrap_err();

    assert_eq!(refusal.words, "orders #167: no refused merge waits for you");
    night.gate.stays_empty();
    night.lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn try_the_merge_again_while_shut_down_in_manual_waits_for_check_now_after_power_on() {
    let night = ManualNight::start("again-off", Power::ShutDown, Pr::MergeRefused).await;

    let answer = night.merge_again().await.unwrap();

    assert_eq!(
        answer.message,
        "orders #167: tries the merge again at your next Check now, after Power on"
    );
    night.gate.stays_empty();
    let _ = night.lean.runtime.watcher.act(LoopButton::PowerOn).await;
    night.gate.stays_empty();
    assert_eq!(night.state().await, Pr::Merging.id());
    night.lean.runtime.watcher.ask_check();
    night.gate.wait_inside();
    night.gate.let_go();
    night.ended(1).await;
    night.lean.end().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn try_the_merge_again_while_a_check_runs_is_followed_by_one_more_check() {
    let night = ManualNight::start("again-during", Power::On, Pr::MergeRefused).await;
    night.lean.runtime.watcher.ask_check();
    night.gate.wait_inside();

    let answer = night.merge_again().await.unwrap();

    assert_eq!(answer.message, "orders #167: tries the merge again now");
    night.gate.let_go();
    night.gate.wait_inside();
    night.gate.let_go();
    night.ended(2).await;
    night.gate.stays_empty();
    night.lean.end().await;
}
