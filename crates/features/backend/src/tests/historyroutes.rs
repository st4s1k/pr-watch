use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use prw_answers::history::HistoryAnswer;
use prw_cards::prlinks::{Link, PrLinks};
use prw_core::githost::{EndedPr, MockGitHost};
use prw_core::hosterror::HostError;
use prw_core::jira::ticket::{Sprint, Ticket};
use prw_core::jira::Fail;
use prw_core::ticketboard::BatchItem;
use prw_store::applock::AppLock;
use prw_store::keep::Keep;
use prw_store::power::CHECK;
use prw_types::prkey::PrNumber;
use prw_types::statedir::StateDir;
use prw_types::{clock, fresh_dir};
use serde_json::{json, Value};

use super::HistoryRoutes;
use crate::runtime::tests::{Jobs, TestParts};
use crate::runtime::AppRuntime;

const FIRST_CHECK: &str = "2026-12-10T10:00:00Z";
const NEXT_CHECK: &str = "2026-12-10T10:01:00Z";

struct OpenHistory {
    runtime: Arc<AppRuntime>,
    calls: Arc<AtomicUsize>,
}

impl OpenHistory {
    async fn start(name: &str, parts: TestParts, calls: Arc<AtomicUsize>) -> Self {
        let state_dir = StateDir::new(fresh_dir(&format!("prw-history-{name}")));
        fs::write(
            state_dir.config(),
            r#"{"repos":[{"name":"acme/harbor","host":"github.com"}]}"#,
        )
        .unwrap();
        let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
        let runtime = AppRuntime::start_idle(state_dir, Arc::new(parts), lock)
            .await
            .unwrap();
        Self { runtime, calls }
    }

    async fn on_runtime<T: Send + 'static>(
        &self,
        job: impl FnOnce(&AppRuntime) -> T + Send + 'static,
    ) -> T {
        let rt = Arc::clone(&self.runtime);
        tokio::task::spawn_blocking(move || job(&rt)).await.unwrap()
    }

    async fn check_starts(&self, at: &str) {
        let round = json!({"startedAt": at, "endedAt": null, "prs": [], "steps": []});
        self.on_runtime(move |rt| {
            rt.job_blocking(move |db| Keep::on(db).serve_put(CHECK, &round.to_string()))
                .unwrap()
                .unwrap();
        })
        .await;
    }

    async fn link_without_sprint(&self) {
        self.on_runtime(|rt| {
            rt.job_blocking(|db| {
                PrLinks(db).put(&Link {
                    pr: "acme/harbor#9".into(),
                    ticket: "KIT-9".into(),
                    ..Link::default()
                })
            })
            .unwrap()
            .unwrap();
        })
        .await;
    }

    async fn sprint_name(&self) -> Value {
        self.on_runtime(|rt| {
            let links = PrLinks(&rt.reader().unwrap()).all().unwrap();
            serde_json::from_str::<Value>(&links[0].sprint).unwrap()["name"].clone()
        })
        .await
    }

    async fn ask(&self) -> HistoryAnswer {
        self.on_runtime(|rt| {
            HistoryRoutes::history_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt), true)
                .unwrap()
        })
        .await
    }

    async fn calls_after_asks(&self, asks: usize) -> usize {
        for _ in 0..asks {
            self.ask().await;
        }
        self.calls.load(Ordering::SeqCst)
    }

    async fn close(&self) {
        self.runtime.shutdown("test").await;
        let _ = fs::remove_dir_all(&self.runtime.state_dir);
    }
}

async fn github(
    name: &str,
    answer: impl Fn(usize) -> Result<Vec<EndedPr>, HostError> + Send + 'static,
) -> OpenHistory {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let mut host = MockGitHost::new();
    host.expect_login()
        .returning(|_| Ok("ann".parse().unwrap()));
    host.expect_my_ended()
        .returning(move |_, _| answer(counted.fetch_add(1, Ordering::SeqCst)));
    let mut parts = TestParts::new();
    parts.hosted = Some(host);
    OpenHistory::start(name, parts, calls).await
}

async fn jira(
    name: &str,
    answer: impl Fn() -> Result<Option<Ticket>, Fail> + Send + 'static,
) -> OpenHistory {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let mut parts = TestParts::signed_in();
    parts.board.expect_read_tickets().returning(move |keys, _| {
        counted.fetch_add(1, Ordering::SeqCst);
        keys.iter()
            .map(|key| BatchItem {
                key: key.clone(),
                result: answer(),
            })
            .collect()
    });
    OpenHistory::start(name, parts, calls).await
}

fn bad_gateway() -> Fail {
    Fail::Failed {
        status: Some(502),
        line: "HTTP 502".into(),
    }
}

fn ticket_in_sprint_24() -> Ticket {
    let mut ticket = Ticket::stub("KIT-9".parse().unwrap());
    ticket.sprints = Some(vec![Sprint {
        id: Some(24),
        name: "Sprint 24".into(),
        state: "active".into(),
        start_date: Some("2026-12-01T09:00:00Z".into()),
        end_date: Some("2026-12-14T17:00:00Z".into()),
        complete_date: None,
    }]);
    ticket
}

fn merged_pr() -> EndedPr {
    EndedPr {
        repo: "acme/harbor".into(),
        number: PrNumber::new(42),
        title: "Shipped fix".into(),
        head: "fix-42".into(),
        body: String::new(),
        url: "https://github.com/acme/harbor/pull/42".into(),
        merged: Some("2026-12-10T09:00:00Z".into()),
        closed: "2026-12-10T09:00:00Z".into(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_github_search_goes_again_only_at_the_next_check() {
    let history = github("github-down", |_| Err(HostError::TimedOut)).await;

    history.check_starts(FIRST_CHECK).await;
    assert_eq!(history.calls_after_asks(3).await, 1);

    history.check_starts(NEXT_CHECK).await;
    assert_eq!(history.calls_after_asks(3).await, 2);
    history.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_github_search_before_any_check_goes_once() {
    let history = github("no-check", |_| Err(HostError::TimedOut)).await;

    assert_eq!(history.calls_after_asks(3).await, 1);
    history.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_kept_list_shows_while_github_does_not_answer() {
    let history = github("kept-list", |call| {
        if call == 0 {
            Ok(vec![merged_pr()])
        } else {
            Err(HostError::TimedOut)
        }
    })
    .await;
    history.check_starts(FIRST_CHECK).await;
    assert_eq!(history.ask().await.count, 1);

    let later = clock::stamp(clock::now() + 60);
    history.check_starts(&later).await;

    assert_eq!(history.ask().await.count, 1);
    assert_eq!(history.ask().await.count, 1);
    assert_eq!(history.calls.load(Ordering::SeqCst), 2);
    history.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_jira_read_goes_again_only_at_the_next_check() {
    let history = jira("jira-down", || Err(bad_gateway())).await;
    history.link_without_sprint().await;

    history.check_starts(FIRST_CHECK).await;
    assert_eq!(history.calls_after_asks(3).await, 1);

    history.check_starts(NEXT_CHECK).await;
    assert_eq!(history.calls_after_asks(3).await, 2);
    history.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_good_jira_read_fills_the_link_and_is_not_read_again() {
    let history = jira("jira-good", || Ok(Some(ticket_in_sprint_24()))).await;
    history.link_without_sprint().await;
    history.check_starts(FIRST_CHECK).await;

    assert_eq!(history.calls_after_asks(2).await, 1);
    assert_eq!(history.sprint_name().await, "Sprint 24");
    history.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_ticket_that_turns_up_after_an_ask_with_none_missing_is_read_in_the_same_check() {
    let history = jira("jira-new-ticket", || Ok(Some(ticket_in_sprint_24()))).await;
    history.check_starts(FIRST_CHECK).await;
    assert_eq!(history.calls_after_asks(1).await, 0);

    history.link_without_sprint().await;

    assert_eq!(history.calls_after_asks(1).await, 1);
    assert_eq!(history.sprint_name().await, "Sprint 24");
    history.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_network_fetch_does_not_hold_db_writer_lock() {
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let release_rx = Mutex::new(release_rx);
    let history = Arc::new(
        github("lock", move |_| {
            let _ = entered_tx.send(());
            let _ = release_rx.lock().unwrap().recv();
            Ok(vec![merged_pr()])
        })
        .await,
    );
    let asking = Arc::clone(&history);
    let answer = tokio::spawn(async move { asking.ask().await });
    tokio::task::spawn_blocking(move || entered_rx.recv_timeout(Duration::from_secs(60)))
        .await
        .unwrap()
        .expect("my_ended entered");

    history
        .on_runtime(|rt| {
            rt.job_blocking(|db| Keep::on(db).serve_put("lock-probe", "free"))
                .expect("writer lock must stay free during network fetch")
                .unwrap();
        })
        .await;

    release_tx.send(()).unwrap();
    assert_eq!(answer.await.unwrap().count, 1);
    history.close().await;
}
