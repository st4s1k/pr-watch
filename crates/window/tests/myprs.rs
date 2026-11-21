// The My PRs pane in the new window: reading from `prw`, Refresh My PRs, the offline cover's Retry, and keeping the
// last rows when a read fails. Drawn headless by egui_kittest; nothing opens a window.
use eframe::egui::{self, ViewportId};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
use prw_window::detail::Detail;
use prw_window::list::List;
use prw_window::myprs::{Card, CardColour, CardMark, Cover, MyPrs};
use prw_window::prw::Prw;
use prw_window::state::State;
use prw_window::window::Window;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const WORLD: &str = include_str!("worlds/my-prs.json");

fn world() -> MyPrs {
    MyPrs::parse(WORLD).expect("valid my-prs world fixture")
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("myprs");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

struct FakePrw {
    checks: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
    replies: Arc<Mutex<VecDeque<Result<MyPrs, String>>>>,
    fallback: Result<MyPrs, String>,
}

impl FakePrw {
    fn with(
        replies: Vec<Result<MyPrs, String>>,
        fallback: Result<MyPrs, String>,
    ) -> (Self, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let checks = Arc::new(AtomicUsize::new(0));
        let reads = Arc::new(AtomicUsize::new(0));
        let prw = FakePrw {
            checks: checks.clone(),
            reads: reads.clone(),
            replies: Arc::new(Mutex::new(replies.into())),
            fallback,
        };
        (prw, checks, reads)
    }
}

impl Prw for FakePrw {
    fn check_now(&self) -> mpsc::Receiver<String> {
        let n = self.checks.fetch_add(1, Ordering::SeqCst) + 1;
        let (send, receive) = mpsc::channel();
        send.send(format!("Check {n} done")).unwrap();
        receive
    }

    fn my_prs(&self) -> mpsc::Receiver<Result<MyPrs, String>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let next = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| self.fallback.clone());
        let (send, receive) = mpsc::channel();
        send.send(next).unwrap();
        receive
    }
}

fn harness(name: &str, prw: FakePrw) -> Harness<'static, App> {
    let layout = fresh(name);
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

#[test]
fn refresh_my_prs_asks_prw_once() {
    let (prw, _, reads) = FakePrw::with(vec![], Ok(world()));
    let mut harness = harness("refresh.json", prw);
    let before = reads.load(Ordering::SeqCst);
    assert!(before >= 1, "initial read runs at start");

    harness.get_by_label("Refresh My PRs").click();
    harness.run_steps(3);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        before + 1,
        "pressing Refresh My PRs asks prw once"
    );
}

#[test]
fn the_covers_retry_asks_for_one_check() {
    let mut offline = world();
    offline.cover = Some(Cover {
        line: "Can't reach github.com · VPN or network?".into(),
        sub: "checked again at the next check · last read 11:15 (4 min)".into(),
        retry: true,
        spin: false,
    });
    let (prw, checks, _) = FakePrw::with(vec![], Ok(offline));
    let mut harness = harness("cover-retry.json", prw);
    assert_eq!(checks.load(Ordering::SeqCst), 0);

    harness.get_by_label("Retry").click();
    harness.run_steps(3);
    assert_eq!(
        checks.load(Ordering::SeqCst),
        1,
        "pressing Retry on the offline cover asks for one check"
    );
}

#[test]
fn a_failed_read_keeps_the_last_rows_and_says_why() {
    let (prw, _, _) = FakePrw::with(
        vec![Ok(world()), Err("prw serve is not running".into())],
        Err("prw serve is not running".into()),
    );
    let mut harness = harness("failed-read.json", prw);
    assert!(harness.query_by_label("Retry upload on timeout").is_some());

    harness.get_by_label("Refresh My PRs").click();
    harness.run_steps(3);

    assert!(
        harness.query_by_label("Retry upload on timeout").is_some(),
        "last rows stay visible when a read fails"
    );
    assert!(
        harness
            .query_by_label("PR Watch's state is unknown")
            .is_some(),
        "failed read shows the unknown-state cover"
    );
    assert!(
        harness.query_by_label("prw serve is not running").is_some(),
        "failed read says why"
    );
}

#[test]
fn each_card_of_the_answer_has_its_row() {
    let expected = world();
    let (prw, _, _) = FakePrw::with(vec![], Ok(expected.clone()));
    let harness = harness("all-rows.json", prw);
    for card in &expected.band.cards {
        assert!(
            harness.query_by_label(&card.title).is_some(),
            "missing row for {}",
            card.title
        );
    }
}

type ReadReply = Result<MyPrs, String>;
type Queue<T> = Arc<Mutex<VecDeque<T>>>;

/// A controllable `Prw` whose calls can either answer immediately or hand back a pending `Sender`.
enum Scripted<T> {
    Immediate(T),
    Pending,
}

struct PendingHandle {
    checks: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
    pending_checks: Queue<mpsc::Sender<String>>,
    pending_reads: Queue<mpsc::Sender<ReadReply>>,
}

struct PendingPrw {
    checks: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
    check_plan: Queue<Scripted<String>>,
    read_plan: Queue<Scripted<ReadReply>>,
    pending_checks: Queue<mpsc::Sender<String>>,
    pending_reads: Queue<mpsc::Sender<ReadReply>>,
}

impl PendingPrw {
    fn new(
        check_plan: Vec<Scripted<String>>,
        read_plan: Vec<Scripted<ReadReply>>,
    ) -> (Self, PendingHandle) {
        let checks = Arc::new(AtomicUsize::new(0));
        let reads = Arc::new(AtomicUsize::new(0));
        let pending_checks = Arc::new(Mutex::new(VecDeque::new()));
        let pending_reads = Arc::new(Mutex::new(VecDeque::new()));
        let prw = PendingPrw {
            checks: checks.clone(),
            reads: reads.clone(),
            check_plan: Arc::new(Mutex::new(check_plan.into())),
            read_plan: Arc::new(Mutex::new(read_plan.into())),
            pending_checks: pending_checks.clone(),
            pending_reads: pending_reads.clone(),
        };
        let handle = PendingHandle {
            checks,
            reads,
            pending_checks,
            pending_reads,
        };
        (prw, handle)
    }
}

impl Prw for PendingPrw {
    fn check_now(&self) -> mpsc::Receiver<String> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        let (send, receive) = mpsc::channel();
        match self.check_plan.lock().unwrap().pop_front() {
            Some(Scripted::Immediate(msg)) => {
                let _ = send.send(msg);
            }
            Some(Scripted::Pending) | None => {
                self.pending_checks.lock().unwrap().push_back(send);
            }
        }
        receive
    }

    fn my_prs(&self) -> mpsc::Receiver<ReadReply> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let (send, receive) = mpsc::channel();
        match self.read_plan.lock().unwrap().pop_front() {
            Some(Scripted::Immediate(res)) => {
                let _ = send.send(res);
            }
            Some(Scripted::Pending) | None => {
                self.pending_reads.lock().unwrap().push_back(send);
            }
        }
        receive
    }
}

fn calm_card(title: &str) -> Card {
    Card {
        key: "org/repo#42".into(),
        repo: "repo".into(),
        number: 42,
        title: title.into(),
        url: "https://github.com/org/repo/pull/42".into(),
        lines: Some(12),
        draft: false,
        colour: CardColour::Green,
        word: "Ready to merge".into(),
        icon: None,
        tip: None,
        mark: CardMark::Other,
        calls: 0,
        age: Some("1 h".into()),
        old: false,
        fact: None,
    }
}

fn calm_world(title: &str) -> MyPrs {
    let mut data = MyPrs::default();
    data.band.count = 1;
    data.band.cards.push(calm_card(title));
    data
}

fn offline_cover() -> Cover {
    Cover {
        line: "Can't reach github.com · VPN or network?".into(),
        sub: "checked again at the next check · last read 11:15 (4 min)".into(),
        retry: true,
        spin: false,
    }
}

fn repaint_delay(harness: &Harness<'_, App>) -> Duration {
    harness
        .output()
        .viewport_output
        .get(&ViewportId::ROOT)
        .expect("root viewport output")
        .repaint_delay
}

#[test]
fn app_schedules_repaints_for_periodic_poll_and_in_flight_requests() {
    let mut initial = calm_world("Idle PR");
    initial.cover = Some(offline_cover());
    let (prw, handle) = PendingPrw::new(
        vec![Scripted::Pending],
        vec![
            Scripted::Immediate(Ok(initial.clone())),
            Scripted::Pending,
            Scripted::Pending,
        ],
    );
    let layout = fresh("repaint-schedule.json");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));

    // First frame consumes the initial answer; with no spinner it must still schedule the 10 s poll.
    harness.step();
    let after_answer = repaint_delay(&harness);
    assert!(
        after_answer > Duration::ZERO && after_answer <= Duration::from_secs(10),
        "idle window after receiving an answer must schedule the 10 s periodic poll, got {after_answer:?}"
    );

    // Advance 10 s so poll_read starts a periodic read (pending); must schedule a 100 ms repaint.
    let next_time = harness.ctx.input(|i| i.time) + 10.5;
    harness.input_mut().time = Some(next_time);
    harness.step();
    assert_eq!(
        handle.reads.load(Ordering::SeqCst),
        2,
        "periodic read started"
    );
    let during_periodic = repaint_delay(&harness);
    assert!(
        during_periodic <= Duration::from_millis(100),
        "starting a periodic read must schedule a 100 ms repaint, got {during_periodic:?}"
    );

    // Finish the periodic read; the very frame that receives the answer must schedule the 10 s poll.
    let send = handle.pending_reads.lock().unwrap().pop_front().unwrap();
    send.send(Ok(initial.clone())).unwrap();
    harness.step();
    let right_after_periodic = repaint_delay(&harness);
    assert!(
        right_after_periodic > Duration::ZERO && right_after_periodic <= Duration::from_secs(10),
        "frame receiving a read answer must schedule the 10 s periodic poll, got {right_after_periodic:?}"
    );

    // Clicking Refresh My PRs starts a read after poll_read has already run; must schedule 100 ms.
    harness.get_by_label("Refresh My PRs").click();
    harness.step();
    assert_eq!(
        handle.reads.load(Ordering::SeqCst),
        3,
        "Refresh started a read"
    );
    let during_refresh = repaint_delay(&harness);
    assert!(
        during_refresh <= Duration::from_millis(100),
        "clicking Refresh My PRs must schedule a 100 ms repaint, got {during_refresh:?}"
    );

    let send = handle.pending_reads.lock().unwrap().pop_front().unwrap();
    send.send(Ok(initial)).unwrap();
    harness.step();

    // Clicking Retry starts Check now after poll_check has already run; must schedule 100 ms.
    harness.get_by_label("Retry").click();
    harness.step();
    assert_eq!(
        handle.checks.load(Ordering::SeqCst),
        1,
        "Retry started a check"
    );
    let during_retry = repaint_delay(&harness);
    assert!(
        during_retry <= Duration::from_millis(100),
        "clicking Retry must schedule a 100 ms repaint, got {during_retry:?}"
    );
    drop(handle.pending_checks);
}

#[test]
fn check_finishing_during_an_in_flight_read_triggers_a_fresh_read() {
    let (prw, handle) = PendingPrw::new(
        vec![Scripted::Pending],
        vec![
            Scripted::Immediate(Ok(calm_world("Before check"))),
            Scripted::Pending,
            Scripted::Immediate(Ok(calm_world("After check"))),
        ],
    );
    let layout = fresh("overlap-check-read.json");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(Window::setup)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(2);
    assert!(harness.query_by_label("Before check").is_some());
    assert_eq!(handle.reads.load(Ordering::SeqCst), 1);

    // Start Check now (pending).
    harness.get_by_label("Check now").click();
    harness.step();
    assert_eq!(handle.checks.load(Ordering::SeqCst), 1);

    // Trigger an overlapping 10 s periodic read while the check is still running.
    let next_time = harness.ctx.input(|i| i.time) + 10.5;
    harness.input_mut().time = Some(next_time);
    harness.step();
    assert_eq!(
        handle.reads.load(Ordering::SeqCst),
        2,
        "periodic read in flight"
    );

    // Check finishes while the pre-check periodic read is still in flight.
    let check_tx = handle.pending_checks.lock().unwrap().pop_front().unwrap();
    check_tx.send("Check 1 done".into()).unwrap();
    harness.step();

    // Now the stale periodic read returns the old snapshot.
    let stale_read_tx = handle.pending_reads.lock().unwrap().pop_front().unwrap();
    stale_read_tx.send(Ok(calm_world("Before check"))).unwrap();
    harness.run_steps(3);

    assert_eq!(
        handle.reads.load(Ordering::SeqCst),
        3,
        "a fresh read must run once the overlapping pre-check read finishes"
    );
    assert!(
        harness.query_by_label("After check").is_some(),
        "window must show the post-check snapshot instead of keeping the pre-check one"
    );
}

#[test]
fn offline_or_failed_empty_list_does_not_claim_no_open_prs() {
    // Offline start with empty cards must not claim "No open PRs of yours in the watched repos".
    let offline_empty = MyPrs {
        cover: Some(offline_cover()),
        ..Default::default()
    };
    let (prw, _, _) = FakePrw::with(vec![], Ok(offline_empty));
    let harness_offline = harness("offline-empty.json", prw);
    assert!(
        harness_offline
            .query_by_label("Can't reach github.com · VPN or network?")
            .is_some(),
        "offline cover is shown"
    );
    assert!(
        harness_offline
            .query_by_label("No open PRs of yours in the watched repos")
            .is_none(),
        "offline empty list must not claim there are no open PRs"
    );

    // A healthy empty read DOES say "No open PRs...", then a failed read suppresses that claim.
    let (prw, _, _) = FakePrw::with(
        vec![Ok(MyPrs::default()), Err("prw serve is not running".into())],
        Err("prw serve is not running".into()),
    );
    let mut harness_failed = harness("failed-empty.json", prw);
    assert!(
        harness_failed
            .query_by_label("No open PRs of yours in the watched repos")
            .is_some(),
        "healthy empty read shows the empty message"
    );

    harness_failed.get_by_label("Refresh My PRs").click();
    harness_failed.run_steps(3);
    assert!(
        harness_failed
            .query_by_label("PR Watch's state is unknown")
            .is_some(),
        "failed read shows unknown state cover"
    );
    assert!(
        harness_failed
            .query_by_label("No open PRs of yours in the watched repos")
            .is_none(),
        "failed read over an empty list must not claim there are no open PRs"
    );
}

#[test]
fn detail_head_keeps_link_and_calls_inside_a_narrow_pane() {
    let mut card = calm_card(
        "Refactor the entire pull request review orchestration pipeline across all repositories",
    );
    card.word = "Waiting on several required repository status checks".into();
    card.calls = 2;

    let mut state = State::new();
    let mut data = MyPrs::default();
    data.band.count = 1;
    state.selected = Some(card.key.clone());
    data.band.cards.push(card);
    state.my_prs = Some(data);

    let width = 240.0;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(width, 200.0))
        .with_context_setup(Window::setup)
        .build_ui_state(
            |ui, state: &mut State| {
                Detail { state }.ui(ui);
            },
            state,
        );
    harness.run();

    let link = harness.get_by_label("#42 ↗");
    let link_rect = link.rect();
    assert!(
        link_rect.max.x <= width,
        "#42 ↗ link was pushed past the right edge of the narrow Detail pane: {link_rect:?}"
    );

    let calls = harness.get_by_label("needs your call · 2");
    let calls_rect = calls.rect();
    assert!(
        calls_rect.max.x <= width,
        "'needs your call · 2' was pushed past the right edge of the narrow Detail pane: {calls_rect:?}"
    );
}

#[test]
fn clicking_the_pr_number_link_on_a_row_opens_its_url_without_selecting_the_row() {
    let card = calm_card("Retry upload on timeout");
    let expected_url = card.url.clone();
    let expected_key = card.key.clone();

    let mut state = State::new();
    state.my_prs = Some(calm_world(&card.title));

    let mut harness = Harness::builder()
        .with_size(egui::vec2(720.0, 200.0))
        .with_context_setup(Window::setup)
        .build_ui_state(
            |ui, state: &mut State| {
                List { state }.ui(ui);
            },
            state,
        );
    harness.run_steps(2);

    // Clicking `#42 ↗` opens the PR on GitHub without selecting or toggling the row.
    harness.get_by_label("#42 ↗").click();
    harness.step();
    let opened_urls: Vec<egui::OpenUrl> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|cmd| match cmd {
            egui::OutputCommand::OpenUrl(url) => Some(url.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        opened_urls,
        vec![egui::OpenUrl::new_tab(expected_url)],
        "clicking #42 ↗ on a My PRs row must open card.url in a new tab"
    );
    assert!(
        harness.state().selected.is_none(),
        "clicking #42 ↗ must not select the row"
    );
    assert!(
        harness.state().opened.is_empty(),
        "clicking #42 ↗ must not toggle the row open"
    );

    // Clicking the row outside the link still selects and opens it without opening a URL.
    harness.get_by_label("Retry upload on timeout").click();
    harness.step();
    let has_open_url = harness
        .output()
        .platform_output
        .commands
        .iter()
        .any(|cmd| matches!(cmd, egui::OutputCommand::OpenUrl(_)));
    assert!(
        !has_open_url,
        "clicking the row outside #42 ↗ must not open a URL"
    );
    assert_eq!(
        harness.state().selected.as_deref(),
        Some(expected_key.as_str()),
        "clicking the row must select it"
    );
    assert!(
        harness.state().opened.contains(&expected_key),
        "clicking the row must toggle it open"
    );
}
