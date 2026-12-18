use std::fs;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use prw_core::cli::provider::{MockProvider, Provider};
use prw_core::git::{Git, MockGit};
use prw_core::githost::{GitHost, MockGitHost, Wrote};
use prw_core::log::Logs;
use prw_core::notifier::{MockNotifier, Notifier};
use prw_core::programs::{MockPrograms, Programs};
use prw_core::releasefeed::ReleaseFeed;
use prw_core::sessions::{MockSessions, Sessions};
use prw_core::table::Who;
use prw_core::ticketboard::{MockTicketBoard, TicketBoard};
use prw_pr::engine::PR;
use prw_pr::event::PrEvent;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_store::applock::AppLock;
use prw_store::keep;
use prw_types::clocks::{Clock, Sleeping};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::PressLane;
use crate::cardbuttons::CardButtons;
use crate::fixpress::FixPress;
use crate::mergepress::MergePress;
use crate::parts::BackendParts;
use crate::runtime::AppRuntime;

const KEY: &str = "orders#167";
const OFFER: &str = "review-offered";
const OFFERED: &str = "a000167";

struct TestClock;

impl Clock for TestClock {
    fn now(&self) -> i64 {
        0
    }

    fn begin(&self) -> std::time::Instant {
        panic!("not used")
    }

    fn elapsed(&self, _since: std::time::Instant) -> f64 {
        0.0
    }

    fn sleep(&self, _secs: f64) -> Sleeping {
        Box::pin(std::future::ready(()))
    }
}

struct Parts {
    git: MockGit,
    sessions: MockSessions,
    programs: MockPrograms,
    claude: MockProvider,
    notifier: MockNotifier,
    board: MockTicketBoard,
    host: MockGitHost,
}

impl Parts {
    fn with(host: MockGitHost) -> Self {
        let mut sessions = MockSessions::new();
        sessions.expect_list().returning(Vec::new);
        let mut board = MockTicketBoard::new();
        board.expect_site().returning(String::new);
        board.expect_signed_in().returning(|| false);
        Self {
            git: MockGit::new(),
            sessions,
            programs: MockPrograms::new(),
            claude: MockProvider::new(),
            notifier: MockNotifier::new(),
            board,
            host,
        }
    }
}

impl BackendParts for Parts {
    fn git(&self) -> Option<&dyn Git> {
        None
    }

    fn git_or(&self) -> Result<&dyn Git, &str> {
        Ok(&self.git)
    }

    fn host(&self) -> Option<&dyn GitHost> {
        None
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
        &self.claude
    }

    fn notifier(&self) -> &dyn Notifier {
        &self.notifier
    }

    fn board(&self) -> &dyn TicketBoard {
        &self.board
    }

    fn watcher_clock(&self) -> Arc<dyn Clock> {
        Arc::new(TestClock)
    }

    fn watcher_notifier(&self) -> Arc<dyn Notifier> {
        Arc::new(MockNotifier::new())
    }

    fn watcher_host(&self) -> Option<Arc<dyn GitHost>> {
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

impl Lean {
    async fn start(name: &str, host: MockGitHost) -> Lean {
        let dir = std::env::temp_dir().join(format!("prw-presses-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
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
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        let runtime = AppRuntime::start(
            state_dir.clone(),
            Arc::new(Parts::with(host)),
            lock,
            None,
            None,
        )
        .await
        .unwrap();
        Lean { runtime, dir }
    }

    async fn seed(&self, state: Pr) {
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || {
            PressLane::on(&rt).write(move |ctx| {
                let picture = Picture {
                    key: KEY.into(),
                    mine: true,
                    branch: "feature/x-167".into(),
                    ..Picture::default()
                };
                let facts = serde_json::to_string(&picture).unwrap();
                keep::Keep::on(ctx.conn)
                    .put_picture(PR, KEY, ctx.now, &facts)
                    .unwrap();
                PullRequest::first_seen(ctx, KEY, PrEvent::SeenDraft, Pr::Draft).unwrap();
                let pr = PullRequest::load(ctx, KEY).unwrap();
                pr.enter(ctx, Pr::InReview, Who::App, "set up").unwrap();
                if state != Pr::InReview {
                    let pr = PullRequest::load(ctx, KEY).unwrap();
                    let who = if state.has_ended() {
                        Who::Check
                    } else {
                        Who::App
                    };
                    pr.enter(ctx, state, who, "set up").unwrap();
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
            .write(move |conn| keep::Keep::on(conn).note_put(OFFER, KEY, head))
            .await
            .unwrap()
            .unwrap();
    }

    async fn offered(&self) -> Option<String> {
        self.runtime
            .write(|conn| keep::Keep::on(conn).note_get(OFFER, KEY))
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
    let second = tokio::time::timeout(Duration::from_millis(100), runtime.write(|_| 7)).await;
    matches!(second, Ok(Ok(7)))
}

fn approve_request(head: &str) -> Value {
    json!({"repo": "orders", "pr": 167, "head": head})
}

fn approve(rt: &AppRuntime) -> (u16, Value) {
    MergePress::handle(rt, "/api/approve", &approve_request(OFFERED)).unwrap()
}

fn post(rt: &AppRuntime) -> (u16, Value) {
    FixPress::post(rt, &json!({"repo": "orders", "pr": 167, "id": "t-1"}))
}

fn mark_ready(rt: &AppRuntime) -> (u16, Value) {
    let request = json!({"action": "pr-ready", "repo": "orders", "pr": 167});
    let (ok, body) = CardButtons::held(rt, &request).unwrap().unwrap();
    (u16::from(ok), body)
}

fn delete_branch(rt: &AppRuntime) -> (u16, Value) {
    MergePress::handle(
        rt,
        "/api/merged/branch",
        &json!({"repo": "orders", "pr": 167}),
    )
    .unwrap()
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
    let lean = Lean::start(name, github).await;
    lean.seed(state).await;
    let pressed = lean.press(press);
    gate.wait_inside();
    let free = a_second_write_comes_back_at_once(&lean.runtime).await;
    gate.let_go();
    let answer = pressed.await.unwrap();
    lean.end().await;
    (free, answer)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_presses_do_not_block_writer_mergepress() {
    let (free, answer) = held_press(
        "mergepress",
        Pr::InReview,
        |github, inside| {
            github.expect_approve().returning(move |_, _, _| {
                inside.hold();
                Wrote::Done("r1".into())
            });
        },
        approve,
    )
    .await;
    assert!(free, "the writer waited on the approval call");
    assert_eq!(answer.0, 200, "{answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_presses_do_not_block_writer_fixpress() {
    let (free, answer) = held_press(
        "fixpress",
        Pr::InReview,
        |github, inside| {
            github.expect_thread_talk().returning(move |_, _| {
                inside.hold();
                Ok(None)
            });
        },
        post,
    )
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
    let (free, answer) = held_press(
        "cardbuttons",
        Pr::InReview,
        |github, inside| {
            github.expect_ready().returning(move |_, _| {
                inside.hold();
                Wrote::Done(String::new())
            });
        },
        mark_ready,
    )
    .await;
    assert!(free, "the writer waited on GitHub");
    assert_eq!(answer.0, 1, "{answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_presses_do_not_block_writer_merged_branch() {
    let (free, answer) = held_press(
        "branch",
        Pr::Merged,
        |github, inside| {
            github.expect_open_prs_on().returning(move |_, _| {
                inside.hold();
                Ok(Vec::new())
            });
            github
                .expect_delete_branch()
                .returning(|_, _| Wrote::Done(String::new()));
        },
        delete_branch,
    )
    .await;
    assert!(free, "the writer waited on GitHub");
    assert_eq!(answer.0, 200, "{answer:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_press_stale_and_rerun() {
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
    let lean = Lean::start("stale", github).await;
    lean.seed(Pr::InReview).await;

    let pressed = lean.press(approve);
    gate.wait_inside();
    lean.offer("b000167").await;
    gate.let_go();
    let stale = pressed.await.unwrap();
    assert_eq!(stale.0, 409, "{stale:?}");
    assert!(
        stale.1["message"].as_str().unwrap().contains("it changed"),
        "{stale:?}"
    );
    assert_eq!(lean.offered().await.as_deref(), Some("b000167"));

    lean.offer(OFFERED).await;
    let rerun = lean.press(approve).await.unwrap();
    assert_eq!(rerun.0, 200, "{rerun:?}");
    assert_eq!(lean.offered().await, None);
    lean.end().await;
}
