use crate::common::watching::part;
use crate::common::{fresh, push_texts};
use eframe::egui::{self, ViewportId};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use prw_ui::inline::{InlineText, Piece as UiPiece};
use prw_ui::theme::{self, SPRING_NIGHT};
use prw_window::app::App;
use prw_window::detail::Detail;
use prw_window::folds::Folds;
use prw_window::list::List;
use prw_window::mainview::MainView;
use prw_window::myprs::{
    Card, CardColour, CardFold, CardMark, CardReview, CardStep, Cover, FoldLine, FoldOwner,
    FoldPress, FoldRow, MyPrs, Piece, PlanCriterion, RowMark, RunState, SoftFold, Watched,
};
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::state::State;
use prw_window::ticketbranch::{Branch, Kid};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const WORLD: &str = include_str!("worlds/my-prs.json");
const GROUPED: &str = include_str!("worlds/my-prs-story-folded.json");

fn world() -> MyPrs {
    serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world fixture")
}

fn grouped() -> MyPrs {
    serde_json::from_str::<MyPrs>(GROUPED).expect("valid grouped world fixture")
}

type RecordedActions = Arc<Mutex<Vec<CardAction>>>;
type Answers = Arc<Mutex<VecDeque<Result<MyPrs, String>>>>;

struct FakePrw {
    checks: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
    actions: RecordedActions,
    screens: Arc<Mutex<Vec<String>>>,
    replies: Answers,
    fallback: Arc<Mutex<Result<MyPrs, String>>>,
}

impl FakePrw {
    fn with(
        replies: Vec<Result<MyPrs, String>>,
        fallback: Result<MyPrs, String>,
    ) -> (Self, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let (prw, checks, reads, _) = Self::recording(replies, fallback);
        (prw, checks, reads)
    }

    fn recording(
        replies: Vec<Result<MyPrs, String>>,
        fallback: Result<MyPrs, String>,
    ) -> (Self, Arc<AtomicUsize>, Arc<AtomicUsize>, RecordedActions) {
        let checks = Arc::new(AtomicUsize::new(0));
        let reads = Arc::new(AtomicUsize::new(0));
        let actions = Arc::new(Mutex::new(Vec::new()));
        let prw = FakePrw {
            checks: Arc::clone(&checks),
            reads: Arc::clone(&reads),
            actions: Arc::clone(&actions),
            screens: Arc::default(),
            replies: Arc::new(Mutex::new(replies.into())),
            fallback: Arc::new(Mutex::new(fallback)),
        };
        (prw, checks, reads, actions)
    }

    fn pause_review(card: &mut Card, pause: bool) {
        let Some(review) = card.review.as_mut() else {
            return;
        };
        let (from, to) = if pause {
            (RunState::Now, RunState::Held)
        } else {
            (RunState::Held, RunState::Now)
        };
        for step in review
            .run
            .steps
            .iter_mut()
            .filter(|step| step.state == from)
        {
            step.state = to;
        }
        let (word, words) = if pause {
            ("review-resume", "Resume")
        } else {
            ("review-pause", "Pause")
        };
        review.run.presses[0] = FoldPress {
            word: word.into(),
            words: words.into(),
            ..Default::default()
        };
    }

    fn prw_moves_on(card: &mut Card, word: &str) {
        match word {
            "review-pause" | "review-resume" => {
                return Self::pause_review(card, word == "review-pause")
            }
            "review-stop" => return card.review = None,
            _ => {}
        }
        let (kind, said) = match word {
            "pr-push" => ("local", Some(("Push", "pushed abc1234"))),
            _ => ("draft", None),
        };
        if let Some(fold) = card.fold.as_mut() {
            fold.rows.retain(|row| row.kind != kind);
        }
        match said {
            Some((step, fact)) => {
                if let Some(step) = card.steps.iter_mut().find(|s| s.name == step) {
                    step.state = "done".into();
                    step.fact = fact.into();
                }
            }
            None => card.draft = false,
        }
    }
}

impl Prw for FakePrw {
    fn session_screen(
        &self,
        id: String,
        _since: String,
    ) -> std::sync::mpsc::Receiver<Result<prw_window::sessions::Screen, String>> {
        self.screens.lock().unwrap().push(id);
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(prw_window::sessions::Screen::default()));
        receive
    }

    fn check_now(&self) -> mpsc::Receiver<Result<String, String>> {
        let n = self.checks.fetch_add(1, Ordering::SeqCst) + 1;
        let (send, receive) = mpsc::channel();
        send.send(Ok(format!("Check {n} done"))).unwrap();
        receive
    }

    fn my_prs(&self) -> mpsc::Receiver<Result<MyPrs, String>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let next = self
            .replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| self.fallback.lock().unwrap().clone());
        let (send, receive) = mpsc::channel();
        send.send(next).unwrap();
        receive
    }

    fn card_action(&self, action: CardAction) -> mpsc::Receiver<Result<String, String>> {
        if let Ok(world) = self.fallback.lock().unwrap().as_mut() {
            match &action {
                CardAction::AutoFix { key, on, .. } => {
                    if let Some(card) = world.band.cards.iter_mut().find(|c| c.key == *key) {
                        card.auto.auto_fix = *on;
                    }
                }
                CardAction::AutoPush { key, on, .. } => {
                    if let Some(card) = world.band.cards.iter_mut().find(|c| c.key == *key) {
                        card.auto.auto_push = *on;
                    }
                }
                CardAction::Press { key, word, .. } => {
                    if let Some(card) = world.band.cards.iter_mut().find(|c| c.key == *key) {
                        Self::prw_moves_on(card, word);
                    }
                }
                CardAction::Start { .. }
                | CardAction::Approve { .. }
                | CardAction::Busy { .. }
                | CardAction::HeldMine { .. }
                | CardAction::ReviewNow { .. }
                | CardAction::ReviewResume { .. }
                | CardAction::Session { .. }
                | CardAction::Mine { .. }
                | CardAction::RepoAutoReview { .. }
                | CardAction::AutoReview { .. }
                | CardAction::PrAutoReview { .. }
                | CardAction::Queue { .. }
                | CardAction::Ticket { .. }
                | CardAction::ChatClear
                | CardAction::DraftDiscard { .. } => {}
            }
        }
        self.actions.lock().unwrap().push(action);
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("ok".into()));
        receive
    }

    fn layout_store(&self, path: PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(crate::common::FileLayoutStore(path))
    }
}

fn harness(name: &str, prw: impl Prw + 'static) -> Harness<'static, App> {
    let layout = fresh(name);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(eframe::egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(2);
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

enum Scripted<T> {
    Immediate(T),
    Pending,
}

struct PendingHandle {
    checks: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
    pending_checks: Queue<mpsc::Sender<Result<String, String>>>,
    pending_reads: Queue<mpsc::Sender<ReadReply>>,
}

struct PendingPrw {
    checks: Arc<AtomicUsize>,
    reads: Arc<AtomicUsize>,
    check_plan: Queue<Scripted<Result<String, String>>>,
    read_plan: Queue<Scripted<ReadReply>>,
    pending_checks: Queue<mpsc::Sender<Result<String, String>>>,
    pending_reads: Queue<mpsc::Sender<ReadReply>>,
}

impl PendingPrw {
    fn new(
        check_plan: Vec<Scripted<Result<String, String>>>,
        read_plan: Vec<Scripted<ReadReply>>,
    ) -> (Self, PendingHandle) {
        let checks = Arc::new(AtomicUsize::new(0));
        let reads = Arc::new(AtomicUsize::new(0));
        let pending_checks = Arc::new(Mutex::new(VecDeque::new()));
        let pending_reads = Arc::new(Mutex::new(VecDeque::new()));
        let prw = PendingPrw {
            checks: Arc::clone(&checks),
            reads: Arc::clone(&reads),
            check_plan: Arc::new(Mutex::new(check_plan.into())),
            read_plan: Arc::new(Mutex::new(read_plan.into())),
            pending_checks: Arc::clone(&pending_checks),
            pending_reads: Arc::clone(&pending_reads),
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
    fn check_now(&self) -> mpsc::Receiver<Result<String, String>> {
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

    fn card_action(&self, _action: CardAction) -> mpsc::Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("ok".into()));
        receive
    }
}

fn calm_card(title: &str) -> Card {
    Card {
        key: "org/repo#42".into(),
        repo: "repo".into(),
        number: prw_types::PrNumber::new(42),
        title: title.into(),
        url: "https://github.com/org/repo/pull/42".into(),
        lines: Some(12),
        draft: false,
        colour: CardColour::Green,
        word: "Ready to merge".into(),
        icon: None,
        tip: None,
        mark: CardMark::Idle,
        calls: 0,
        age: Some("1 h".into()),
        old: false,
        fact: None,
        ..Default::default()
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
fn a_wait_asks_for_no_frame_before_its_answer() {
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
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));

    harness.step();
    let after_answer = repaint_delay(&harness);
    assert!(
        after_answer > Duration::ZERO && after_answer <= Duration::from_secs(10),
        "idle window after receiving an answer must schedule the 10 s periodic poll, got {after_answer:?}"
    );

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
        during_periodic > Duration::from_millis(100),
        "a periodic read waiting for its answer must ask for no frame, got {during_periodic:?}"
    );

    let send = handle.pending_reads.lock().unwrap().pop_front().unwrap();
    send.send(Ok(initial.clone())).unwrap();
    harness.step();
    let right_after_periodic = repaint_delay(&harness);
    assert!(
        right_after_periodic > Duration::ZERO && right_after_periodic <= Duration::from_secs(10),
        "frame receiving a read answer must schedule the 10 s periodic poll, got {right_after_periodic:?}"
    );

    harness.get_by_label("Refresh My PRs").click();
    harness.run();
    assert_eq!(
        handle.reads.load(Ordering::SeqCst),
        3,
        "Refresh started a read"
    );
    let during_refresh = repaint_delay(&harness);
    assert!(
        during_refresh > Duration::from_millis(100),
        "a refresh waiting for its answer must ask for no frame, got {during_refresh:?}"
    );

    let send = handle.pending_reads.lock().unwrap().pop_front().unwrap();
    send.send(Ok(initial)).unwrap();
    harness.step();

    harness.get_by_label("Retry").click();
    harness.run();
    assert_eq!(
        handle.checks.load(Ordering::SeqCst),
        1,
        "Retry started a check"
    );
    let during_retry = repaint_delay(&harness);
    assert!(
        during_retry > Duration::from_millis(100),
        "a check waiting for its answer must ask for no frame, got {during_retry:?}"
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
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(2);
    assert!(harness.query_by_label("Before check").is_some());
    assert_eq!(handle.reads.load(Ordering::SeqCst), 1);

    harness.get_by_label("Check now").click();
    harness.step();
    assert_eq!(handle.checks.load(Ordering::SeqCst), 1);

    let next_time = harness.ctx.input(|i| i.time) + 10.5;
    harness.input_mut().time = Some(next_time);
    harness.step();
    assert_eq!(
        handle.reads.load(Ordering::SeqCst),
        2,
        "periodic read in flight"
    );

    let check_tx = handle.pending_checks.lock().unwrap().pop_front().unwrap();
    check_tx.send(Ok("Check 1 done".into())).unwrap();
    harness.step();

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
fn a_failed_check_answer_still_refreshes_my_prs() {
    let (prw, handle) = PendingPrw::new(
        vec![Scripted::Immediate(Err("one repo offline".into()))],
        vec![
            Scripted::Immediate(Ok(calm_world("Initial"))),
            Scripted::Immediate(Ok(calm_world("Refreshed"))),
        ],
    );
    let layout = fresh("failed-check-refreshes.json");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(2);
    assert!(harness.query_by_label("Initial").is_some());
    assert_eq!(handle.reads.load(Ordering::SeqCst), 1);

    harness.get_by_label("Check now").click();
    harness.run_steps(3);
    assert_eq!(handle.reads.load(Ordering::SeqCst), 2);
    assert!(harness.query_by_label("Refreshed").is_some());
}

#[test]
fn a_dropped_check_sender_skips_refresh_and_says_why() {
    let (prw, handle) = PendingPrw::new(
        vec![Scripted::Pending],
        vec![Scripted::Immediate(Ok(calm_world("Initial")))],
    );
    let layout = fresh("dropped-check-no-refresh.json");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(2);
    assert_eq!(handle.reads.load(Ordering::SeqCst), 1);

    harness.get_by_label("Check now").click();
    harness.step();
    drop(handle.pending_checks.lock().unwrap().pop_front());
    harness.run_steps(3);
    assert_eq!(handle.reads.load(Ordering::SeqCst), 1);
    assert!(harness
        .query_by_label_contains("Check now ended without an answer")
        .is_some());
}

#[test]
fn offline_or_failed_empty_list_does_not_claim_no_open_prs() {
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
            .query_by_label("No open PRs of yours in the watched repos.")
            .is_none(),
        "offline empty list must not claim there are no open PRs"
    );

    let (prw, _, _) = FakePrw::with(
        vec![Ok(MyPrs::default()), Err("prw serve is not running".into())],
        Err("prw serve is not running".into()),
    );
    let mut harness_failed = harness("failed-empty.json", prw);
    assert!(
        harness_failed
            .query_by_label("No open PRs of yours in the watched repos.")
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
            .query_by_label("No open PRs of yours in the watched repos.")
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
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(width, 200.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Detail {
                        state,
                        view: MainView::MyPrs,
                    }
                    .ui(ui);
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

    let calls = harness.get_by_label("Needs your call · 2");
    let calls_rect = calls.rect();
    assert!(
        calls_rect.max.x <= width,
        "'Needs your call · 2' was pushed past the right edge of the narrow Detail pane: {calls_rect:?}"
    );
}

#[test]
fn clicking_the_pr_number_link_on_a_row_opens_its_url_without_selecting_the_row() {
    let card = calm_card("Retry upload on timeout");
    let expected_url = card.url.clone();
    let expected_key = card.key.clone();

    let mut state = State::new();
    state.my_prs = Some(calm_world(&card.title));

    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 200.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run_steps(2);

    harness.get_by_label("repo #42 ↗").click();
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
        "clicking repo #42 ↗ on a My PRs row must open card.url in a new tab"
    );
    assert!(
        harness.state().selected.is_none(),
        "clicking repo #42 ↗ must not select the row"
    );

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
        "clicking the row outside repo #42 ↗ must not open a URL"
    );
    assert_eq!(
        harness.state().selected.as_deref(),
        Some(expected_key.as_str()),
        "clicking the row must select it"
    );
}

fn pressable_row(kind: &str, title: &str, word: &str, words: &str) -> FoldRow {
    FoldRow {
        id: kind.into(),
        kind: kind.into(),
        mark: RowMark::Act,
        title: title.into(),
        part: format!("row {kind}"),
        owner: FoldOwner {
            kind: "call".into(),
            name: "you".into(),
            said: "you".into(),
            again: Some(FoldPress {
                word: word.into(),
                words: words.into(),
                tip: format!("PR Watch does it now: {words}"),
                ..Default::default()
            }),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn opened_card() -> Card {
    Card {
        key: "api#221".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(221),
        title: "Retry upload on timeout".into(),
        url: "https://github.example/acme/api/pull/221".into(),
        lines: Some(142),
        draft: true,
        colour: CardColour::Amber,
        word: "2 findings".into(),
        mark: CardMark::You,
        calls: 1,
        age: Some("1 h".into()),
        auto: prw_window::myprs::CardAuto {
            auto_fix: false,
            auto_push: false,
        },
        ticket: Some("API-12".into()),
        steps: vec![
            CardStep {
                name: "Review".into(),
                state: "done".into(),
                word: "done".into(),
                fact: "11:15 · 2 found".into(),
                ..Default::default()
            },
            CardStep {
                name: "Fix".into(),
                state: "you".into(),
                word: "yours".into(),
                fact: "0 of 2 · yours".into(),
                ..Default::default()
            },
            CardStep {
                name: "Push".into(),
                state: "you".into(),
                word: "yours".into(),
                fact: "yours to push".into(),
                ..Default::default()
            },
        ],
        fold: Some(CardFold {
            line: FoldLine {
                state: "not".into(),
                left: Some(1),
                checks: false,
                ..Default::default()
            },
            rows: vec![
                pressable_row("local", "Fixes not pushed", "pr-push", "Push"),
                pressable_row(
                    "draft",
                    "It is a draft",
                    "pr-ready",
                    "Mark it ready on GitHub",
                ),
                FoldRow {
                    id: "f1".into(),
                    kind: "finding".into(),
                    mark: RowMark::Crit,
                    title: "Retry cap is never enforced".into(),
                    body: true,
                    part: "row f1".into(),
                    owner: FoldOwner {
                        kind: "you".into(),
                        name: "You".into(),
                        said: "You".into(),
                        ..Default::default()
                    },
                    opens: part(serde_json::json!({
                        "kind": "finding",
                        "problem": "The upload loop retries forever on 504.",
                        "place": {"text": "src/upload.rs:42", "url": ""},
                    })),
                    ..Default::default()
                },
            ],
            green: "Comments, criteria: clear".into(),
            heads: vec![],
            soft: None,
        }),
        review: Some(CardReview {
            running: false,
            count: "1 of 2 met".into(),
            summary: "Retry backoff looks clean except the upper bound.".into(),
            criteria: None,
            ..Default::default()
        }),
        plan: vec![PlanCriterion {
            text: "An event with ce_type `a-b.v1` adds it".into(),
            pieces: vec![
                Piece::Text {
                    text: "An event with ce_type ".into(),
                },
                Piece::Code {
                    text: "a-b.v1".into(),
                },
                Piece::Text {
                    text: " adds it".into(),
                },
            ],
            status: "done".into(),
        }],
        ..Default::default()
    }
}

fn world_with(card: Card) -> MyPrs {
    let mut data = MyPrs::default();
    data.band.count = 1;
    data.band.cards.push(card);
    data
}

#[test]
fn auto_push_is_disabled_while_auto_fix_is_off() {
    let card = opened_card();
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(world_with(card)));
    let mut harness = harness("auto-push-disabled.json", prw);

    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Automation")
        .click();
    harness.run_steps(3);

    let auto_push = harness.get_by_label("Auto-push");
    assert!(
        auto_push.accesskit_node().is_disabled(),
        "Auto-push must be disabled while Auto-fix is off"
    );
    auto_push.click();
    harness.run_steps(3);
    assert!(
        actions.lock().unwrap().is_empty(),
        "clicking disabled Auto-push must send no action"
    );

    harness.get_by_label("Auto-fix").click();
    harness.run_steps(3);
    assert!(
        !harness
            .get_by_label("Auto-push")
            .accesskit_node()
            .is_disabled(),
        "Auto-push enables once Auto-fix is turned on"
    );
    harness.get_by_label("Auto-push").click();
    harness.run_steps(3);
    let sent = actions.lock().unwrap();
    assert!(
        sent.iter()
            .any(|a| matches!(a, CardAction::AutoFix { on: true, .. })),
        "turning Auto-fix on sends AutoFix(true): {sent:?}"
    );
    assert!(
        sent.iter()
            .any(|a| matches!(a, CardAction::AutoPush { on: true, .. })),
        "turning Auto-push on sends AutoPush(true): {sent:?}"
    );
}

#[test]
fn push_and_mark_ready_are_the_owner_cells_blue_words_and_said_once() {
    let card = opened_card();
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(world_with(card)));
    let mut harness = harness("rows-presses.json", prw);

    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    harness.get_by_role_and_label(egui::Role::Link, "Push");
    harness.get_by_role_and_label(egui::Role::Link, "Mark it ready on GitHub");
    assert!(
        harness.query_by_label("Fixes not pushed").is_some(),
        "the row's title says the fact, its owner cell the act"
    );
    assert!(
        harness
            .query_all_by_label("Mark it ready on GitHub")
            .count()
            == 1,
        "the act shows in one place only, not in the bar as well"
    );

    harness
        .get_by_role_and_label(egui::Role::Link, "Push")
        .click();
    harness.run_steps(4);
    {
        let sent = actions.lock().unwrap();
        assert_eq!(
            *sent,
            [CardAction::Press {
                key: "api#221".into(),
                repo: "api".into(),
                number: prw_types::PrNumber::new(221),
                word: "pr-push".into(),
                auto: false,
                ask: prw_types::AskFor::Full,
            }],
            "the press goes back to prw with the word prw gave it"
        );
    }
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Link, "Push")
            .is_none(),
        "prw no longer offers the press once it has pushed"
    );
    harness
        .get_by_role_and_label(egui::Role::Label, "Push")
        .hover();
    harness.run_steps(8);
    assert!(
        harness.query_by_label_contains("pushed abc1234").is_some(),
        "the Push step says it, in prw's words"
    );

    harness
        .get_by_role_and_label(egui::Role::Link, "Mark it ready on GitHub")
        .click();
    harness.run_steps(4);
    assert!(
        actions.lock().unwrap().iter().any(|a| matches!(
            a,
            CardAction::Press { word, .. } if word == "pr-ready"
        )),
        "Mark it ready on GitHub sends its own word"
    );
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Link, "Mark it ready on GitHub")
            .is_none(),
        "the draft row is gone once prw says it is ready"
    );
}

type ActionSender = mpsc::Sender<Result<String, String>>;

struct SilentPrw {
    inner: FakePrw,
    held: Arc<Mutex<Vec<ActionSender>>>,
}

impl Prw for SilentPrw {
    fn check_now(&self) -> mpsc::Receiver<Result<String, String>> {
        self.inner.check_now()
    }

    fn my_prs(&self) -> mpsc::Receiver<Result<MyPrs, String>> {
        self.inner.my_prs()
    }

    fn card_action(&self, action: CardAction) -> mpsc::Receiver<Result<String, String>> {
        self.inner.actions.lock().unwrap().push(action);
        let (send, receive) = mpsc::channel();
        self.held.lock().unwrap().push(send);
        receive
    }
}

#[test]
fn a_push_in_flight_says_pushing_and_cannot_be_pressed_again() {
    let (inner, _, _, actions) = FakePrw::recording(vec![], Ok(world_with(opened_card())));
    let prw = SilentPrw {
        inner,
        held: Arc::new(Mutex::new(Vec::new())),
    };
    let mut harness = harness("silent-press.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    harness
        .get_by_role_and_label(egui::Role::Link, "Push")
        .click();
    harness.run_steps(2);

    assert!(harness.query_by_label("Pushing\u{2026}").is_some());
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Push")
        .is_none());
    assert_eq!(actions.lock().unwrap().len(), 1);
}

fn watched_world() -> MyPrs {
    let repo = |name: &str, auto_review| Watched {
        name: name.into(),
        repo: format!("acme/{name}"),
        auto_review,
        ..Watched::default()
    };
    MyPrs {
        watched: vec![repo("orders", true), repo("ledger", false)],
        auto_review: true,
        ..MyPrs::default()
    }
}

fn is_on(harness: &Harness<'_, App>, name: &str) -> bool {
    harness
        .get_by_label(name)
        .accesskit_node()
        .toggled()
        .is_some_and(|toggled| toggled == egui::accesskit::Toggled::True)
}

fn harness_with_repos_open(name: &str, prw: impl Prw + 'static) -> Harness<'static, App> {
    let mut harness = harness(name, prw);
    harness
        .get_by_role_and_label(egui::Role::Button, "Repos")
        .click();
    harness.run_steps(4);
    harness
}

#[test]
fn a_repos_auto_review_switch_sends_its_action_and_does_not_pick_the_repo() {
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(watched_world()));
    let mut harness = harness_with_repos_open("repo-auto-review.json", prw);

    let switch = harness.get_by_label("Auto review, orders");
    assert!(
        !switch.accesskit_node().is_disabled(),
        "the repo's switch can be pressed"
    );
    assert!(is_on(&harness, "Auto review, orders"));
    switch.click();
    harness.run_steps(4);
    assert_eq!(
        *actions.lock().unwrap(),
        [CardAction::RepoAutoReview {
            repo: "acme/orders".into(),
            on: false
        }]
    );
    assert_eq!(
        harness.state().state.repo_filter,
        None,
        "a press on the switch does not pick the repo"
    );

    harness.get_by_label("Auto review, ledger").click();
    harness.run_steps(4);
    assert_eq!(
        actions.lock().unwrap().last(),
        Some(&CardAction::RepoAutoReview {
            repo: "acme/ledger".into(),
            on: true
        })
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "ledger")
        .click();
    harness.run_steps(2);
    assert_eq!(
        harness.state().state.repo_filter.as_deref(),
        Some("ledger"),
        "a press on the row still picks it"
    );
}

#[test]
fn a_picked_repo_leaves_only_its_own_prs_in_my_prs() {
    let (prw, _, _) = FakePrw::with(vec![], Ok(world()));
    let mut harness = harness_with_repos_open("repo-pick-list.json", prw);
    assert!(
        harness.query_by_label("Retry upload on timeout").is_some(),
        "api's PR shows under All repos"
    );

    harness.state_mut().state.repo_filter = Some("web".into());
    harness.run_steps(4);

    assert!(
        harness
            .query_by_label("Fix the header on small screens")
            .is_some(),
        "web's PR shows when web is picked"
    );
    assert!(
        harness.query_by_label("Retry upload on timeout").is_none(),
        "api's PR leaves My PRs when web is picked"
    );
}

#[test]
fn a_picked_repo_that_is_no_longer_watched_falls_back_to_all_repos() {
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(watched_world()));
    let mut harness = harness_with_repos_open("repo-pick-gone.json", prw);
    harness.state_mut().state.repo_filter = Some("billing".into());
    harness.state_mut().read_my_prs();
    harness.run_steps(6);

    assert_eq!(
        harness.state().state.repo_filter,
        None,
        "a repo no row shows any more is not kept as the pick"
    );
}

#[test]
fn repos_master_switch_disables_repo_switches_and_long_name_clears_controls() {
    let long_name = "extremely-long-repository-name-that-must-truncate-with-ellipsis";
    let body_on = serde_json::from_str::<prw_window::myprs::MyPrs>(
        &serde_json::json!({
            "band": {},
            "autoReview": true,
            "watched": [
                {"name": long_name, "repo": format!("acme/{long_name}"), "autoReview": true, "waiting": false, "error": ""},
                {"name": "ledger", "repo": "acme/ledger", "autoReview": true, "waiting": false, "error": ""}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let mut body_off = body_on.clone();
    body_off.auto_review = false;
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(body_on));
    let mut harness = harness_with_repos_open("repos-master-switch.json", prw);

    let row_rect = harness
        .get_by_role_and_label(egui::Role::Button, long_name)
        .rect();
    let chat_rect = harness
        .get_by_label(&format!("Chat about {long_name}"))
        .rect();
    let switch_rect = harness
        .get_by_label(&format!("Auto review, {long_name}"))
        .rect();
    assert!(
        chat_rect.right() < switch_rect.left(),
        "chat button must end before the repo switch"
    );
    let keep = 36.0 + prw_ui::theme::WIDE_GAP + prw_ui::theme::ICON_BUTTON.x;
    let room =
        (row_rect.width() - prw_ui::theme::SIDEBAR_INDENT - prw_ui::theme::PAD - keep).max(0.0);
    let name_right = row_rect.left() + prw_ui::theme::SIDEBAR_INDENT + room;
    assert!(
        name_right <= chat_rect.left(),
        "truncated repo name ({name_right}) must end before chat button ({})",
        chat_rect.left()
    );

    if let Some(folder) = std::env::var_os("PRW_PICTURES") {
        let dir = std::path::Path::new(&folder);
        std::fs::create_dir_all(dir).unwrap();
        harness
            .render()
            .unwrap()
            .save(dir.join("repos-master-on.png"))
            .unwrap();
    }

    assert!(!harness
        .get_by_label(&format!("Auto review, {long_name}"))
        .accesskit_node()
        .is_disabled());
    assert!(!harness
        .get_by_label("Auto review, ledger")
        .accesskit_node()
        .is_disabled());

    harness.get_by_label("Auto review, all repos").click();
    harness.run_steps(4);
    assert_eq!(
        *actions.lock().unwrap(),
        [CardAction::AutoReview { on: false }]
    );
    harness.state_mut().state.my_prs = Some(body_off);
    harness.run_steps(2);
    assert!(harness
        .get_by_label(&format!("Auto review, {long_name}"))
        .accesskit_node()
        .is_disabled());
    assert!(harness
        .get_by_label("Auto review, ledger")
        .accesskit_node()
        .is_disabled());

    if let Some(folder) = std::env::var_os("PRW_PICTURES") {
        let dir = std::path::Path::new(&folder);
        harness
            .render()
            .unwrap()
            .save(dir.join("repos-master-off.png"))
            .unwrap();
    }

    let cfg = prw_core::config::Settings::from(serde_json::json!({
        "auto_review": {"on": false},
        "repos": [
            {"name": long_name, "repo": format!("acme/{long_name}"), "auto_review": true},
            {"name": "ledger", "repo": "acme/ledger", "auto_review": true}
        ]
    }));
    assert!(
        cfg.auto_reviewed().is_empty(),
        "auto_reviewed must be empty when master auto_review is off"
    );
}

#[test]
fn a_repos_switch_shows_the_new_state_at_once_and_goes_back_when_refused() {
    let (inner, _, _, actions) = FakePrw::recording(vec![], Ok(watched_world()));
    let held = Arc::new(Mutex::new(Vec::new()));
    let prw = SilentPrw {
        inner,
        held: Arc::clone(&held),
    };
    let mut harness = harness_with_repos_open("repo-auto-review-refused.json", prw);

    harness.get_by_label("Auto review, orders").click();
    harness.run_steps(4);
    assert_eq!(actions.lock().unwrap().len(), 1);
    assert!(
        !is_on(&harness, "Auto review, orders"),
        "the switch shows off while `prw` has not answered"
    );

    for send in held.lock().unwrap().drain(..) {
        send.send(Err("repo is not in the config".into())).unwrap();
    }
    harness.run_steps(4);
    assert!(
        is_on(&harness, "Auto review, orders"),
        "a refused switch goes back to what it was"
    );
}

#[test]
fn clicking_a_row_opens_fold_and_plan_code_pieces() {
    let card = opened_card();
    let (prw, _, _) = FakePrw::with(vec![], Ok(world_with(card)));
    let mut harness = harness("open-fold-plan.json", prw);

    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    assert!(
        harness.query_by_label("Not ready").is_some(),
        "opened card shows Not ready fold"
    );
    assert!(
        harness
            .query_by_label("Retry cap is never enforced")
            .is_some(),
        "opened card lists Not ready rows"
    );
    assert!(
        harness
            .query_by_label("The upload loop retries forever on 504.")
            .is_none(),
        "finding body starts folded"
    );

    harness.get_by_label("Retry cap is never enforced").click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("The upload loop retries forever on 504.")
            .is_some(),
        "clicking a Not ready row opens its body"
    );
    assert!(
        harness.query_by_label("Plan").is_some(),
        "opened card shows Plan row"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Plan")
        .click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("An event with ce_type a-b.v1 adds it")
            .is_some(),
        "Plan row shows the criterion with its code piece"
    );
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Button, "Review")
            .is_some(),
        "opened card shows Review row"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Review")
        .click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("Retry backoff looks clean except the upper bound.")
            .is_some(),
        "clicking Review opens its summary"
    );
}

fn code_wash_bounds_y(width: f32, pieces: Vec<UiPiece>) -> Option<(u32, u32)> {
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(width, 160.0))
            .with_render_cursor(false)
            .build_ui(move |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    InlineText::draw(ui, &pieces, SPRING_NIGHT.text);
                });
            });
    harness.run_steps(2);
    let img = harness.render().expect("render inline pieces");
    let mut count = std::collections::BTreeMap::new();
    for (_, _, px) in img.enumerate_pixels() {
        *count.entry(px.0).or_insert(0_u32) += 1;
    }
    let (common, _) = count.into_iter().max_by_key(|(_, n)| *n).unwrap();
    let ground = egui::Color32::from_rgb(common[0], common[1], common[2]);
    let wash = prw_ui::theme::code_wash(&SPRING_NIGHT);
    let pill = prw_ui::theme::over(wash, ground).to_array();
    let (mut min_y, mut max_y) = (u32::MAX, 0u32);
    for y in 0..img.height() {
        let mut run = 0;
        for x in 0..img.width() {
            let px = img.get_pixel(x, y).0;
            if px.iter().zip(pill).take(3).all(|(a, b)| a.abs_diff(b) <= 1) {
                run += 1;
            } else {
                run = 0;
            }
            if run >= 8 {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    (min_y <= max_y).then_some((min_y, max_y))
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "macOS only: needs a GPU")]
fn code_piece_wraps_only_when_wider_than_pane() {
    let pieces = vec![
        UiPiece::Text("An event with ce_type ".into()),
        UiPiece::Code("alpha-beta-gamma.v1".into()),
        UiPiece::Text(" adds it".into()),
    ];

    let (med_min, med_max) =
        code_wash_bounds_y(210.0, pieces.clone()).expect("code piece must paint its wash");
    let med_h = med_max - med_min + 1;
    assert!(
        med_h <= 24,
        "code piece narrower than the pane must stay on one line, got pill height {med_h} px"
    );

    let (narrow_min, narrow_max) =
        code_wash_bounds_y(96.0, pieces).expect("wrapped code piece must paint its wash");
    let narrow_h = narrow_max - narrow_min + 1;
    assert!(
        narrow_h >= 28,
        "code piece wider than the pane must wrap across multiple lines, got pill height {narrow_h} px"
    );
}

struct FailingActionPrw {
    initial: Arc<Mutex<Option<MyPrs>>>,
}

impl Prw for FailingActionPrw {
    fn check_now(&self) -> mpsc::Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Err("err".into()));
        receive
    }

    fn my_prs(&self) -> mpsc::Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        let reply = self
            .initial
            .lock()
            .unwrap()
            .take()
            .ok_or_else(|| "prw serve is not running".to_string());
        let _ = send.send(reply);
        receive
    }

    fn card_action(&self, _action: CardAction) -> mpsc::Receiver<Result<String, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Err("prw serve is not running".into()));
        receive
    }
}

#[test]
fn failed_switch_action_reverts_when_server_is_unreachable() {
    let mut card = opened_card();
    card.auto.auto_fix = false;
    card.auto.auto_push = false;
    let prw = FailingActionPrw {
        initial: Arc::new(Mutex::new(Some(world_with(card)))),
    };
    let layout = fresh("revert-autofix.json");
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);

    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Automation")
        .click();
    harness.run_steps(3);

    harness.get_by_label("Auto-fix").click();
    harness.run_steps(4);

    assert!(
        harness
            .get_by_label("Auto-push")
            .accesskit_node()
            .is_disabled(),
        "failed Auto-fix toggle must revert Auto-fix back to off (keeping Auto-push disabled)"
    );
    assert_ne!(
        harness.get_by_label("Auto-fix").accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True),
        "the drawn Auto-fix switch must be off again after action and follow-up read both fail"
    );

    let mut card2 = opened_card();
    card2.auto.auto_fix = true;
    card2.auto.auto_push = false;
    let prw2 = FailingActionPrw {
        initial: Arc::new(Mutex::new(Some(world_with(card2)))),
    };
    let layout2 = fresh("revert-autopush.json");
    let mut harness2 =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(1600.0, 900.0))
            .build_eframe(|_cc| App::new(layout2, Box::new(prw2)));
    harness2.run_steps(3);
    harness2.state_mut().focus_pane(Pane::Detail);

    harness2.get_by_label("Retry upload on timeout").click();
    harness2.run_steps(3);
    harness2
        .get_by_role_and_label(egui::Role::Button, "Automation")
        .click();
    harness2.run_steps(3);

    harness2.get_by_label("Auto-push").click();
    harness2.run_steps(4);
    assert_ne!(
        harness2
            .get_by_label("Auto-push")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True),
        "the drawn Auto-push switch must be off again after action and follow-up read both fail"
    );
}

const REVIEW_SUMMARY: &str = "Retry backoff looks clean except the upper bound.";

#[test]
fn ready_fold_still_renders_heads_and_optional_checks() {
    let mut card = opened_card();
    card.fold = Some(CardFold {
        line: FoldLine {
            state: "ready".into(),
            left: Some(0),
            checks: false,
            ..Default::default()
        },
        rows: vec![],
        green: String::new(),
        heads: vec!["Base branch moved recently".into()],
        soft: Some(SoftFold {
            summary: "1 optional check failed".into(),
            rows: vec![FoldRow {
                id: "check:lint".into(),
                kind: "check".into(),
                mark: RowMark::Act,
                title: "lint failed".into(),
                body: false,
                ..Default::default()
            }],
        }),
    });

    let mut state = State::new();
    state.selected = Some(card.key.clone());
    state.folds.keep(&Folds::part(&card.key, "soft"), true);
    state.my_prs = Some(world_with(card));
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Detail {
                        state,
                        view: MainView::MyPrs,
                    }
                    .ui(ui);
                },
                state,
            );
    harness.run_steps(2);

    assert!(
        harness
            .query_by_label("Ready to merge · all clear")
            .is_some(),
        "ready line is drawn"
    );
    assert!(
        harness
            .query_by_label("Heads-up: Base branch moved recently")
            .is_some(),
        "ready fold must still render heads-up lines"
    );
    assert!(
        harness.query_by_label("1 optional check failed").is_some(),
        "ready fold must still render optional checks fold"
    );
    assert!(
        harness.query_by_label("lint failed").is_some(),
        "optional check row renders when soft fold is open"
    );
}

#[test]
fn fold_body_renders_check_conflict_behind_wait_and_change() {
    let mut card = opened_card();
    card.fold = Some(CardFold {
        line: FoldLine {
            state: "not".into(),
            left: Some(5),
            checks: true,
            ..Default::default()
        },
        rows: vec![
            FoldRow {
                call: true,
                id: "check:unit".into(),
                kind: "check".into(),
                mark: RowMark::Crit,
                title: "unit failed".into(),
                body: true,
                part: "row check:unit".into(),
                opens: part(serde_json::json!({
                    "kind": "check",
                    "name": "unit",
                    "url": "",
                    "required": true,
                    "at": "11:15",
                    "rerun": {"state": "running", "started": "11:18"},
                    "ran": {"tone": "red", "text": "PR Watch ran it again at 11:10 · failed again"},
                })),
                ..Default::default()
            },
            FoldRow {
                call: true,
                id: "conflict".into(),
                kind: "conflict".into(),
                mark: RowMark::Crit,
                title: "Conflicts with main".into(),
                body: true,
                part: "row conflict".into(),
                opens: part(serde_json::json!({
                    "kind": "conflict",
                    "quiet": false,
                    "what": "Conflicts with main",
                    "tail": " in src/upload.rs.",
                    "note": {"kind": "skipped", "text": "dirty checkout", "at": "11:12", "detail": ""},
                })),
                ..Default::default()
            },
            FoldRow {
                call: true,
                id: "behind".into(),
                kind: "behind".into(),
                mark: RowMark::Act,
                title: "Behind main".into(),
                body: true,
                part: "row behind".into(),
                opens: part(serde_json::json!({
                    "kind": "behind",
                    "quiet": false,
                    "what": "Behind main",
                    "tail": " (a2f10b0): 3 commits of main are not in this branch.",
                    "commits": "2 commits: fold them into one",
                })),
                ..Default::default()
            },
            FoldRow {
                call: true,
                id: "wait".into(),
                kind: "wait".into(),
                mark: RowMark::Act,
                title: "Waiting on Lena".into(),
                body: true,
                part: "row wait".into(),
                opens: part(serde_json::json!({
                    "kind": "wait",
                    "after": {"pr": "api#220"},
                    "mark": {"yours": false, "who": "Lena", "what": "schema rollout", "by": "API-12 · set by Lena, 11:00"},
                })),
                ..Default::default()
            },
            FoldRow {
                call: true,
                id: "h1".into(),
                kind: "change".into(),
                mark: RowMark::Act,
                title: "Handed change".into(),
                body: true,
                part: "row h1".into(),
                opens: part(serde_json::json!({
                    "kind": "change",
                    "said": "Rebase and drop the stale lock.",
                    "files": [{"name": "lock.rs", "path": "src/lock.rs"}],
                    "command": {"text": "git rebase main", "title": "git rebase main"},
                    "by": "API-12",
                    "at": "11:05",
                })),
                ..Default::default()
            },
        ],
        green: String::new(),
        heads: vec![],
        soft: None,
    });

    let mut state = State::new();
    state.selected = Some(card.key.clone());
    state.my_prs = Some(world_with(card));
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 900.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Detail {
                        state,
                        view: MainView::MyPrs,
                    }
                    .ui(ui);
                },
                state,
            );
    harness.run_steps(2);

    for expected in [
        "Conflicts with main in src/upload.rs.",
        "2 commits: fold them into one",
        "api #220 closed unmerged",
        "Rebase and drop the stale lock.",
    ] {
        assert!(
            harness.query_by_label(expected).is_some(),
            "expected fold body text {expected:?} to render"
        );
    }
}

fn card_with_rows(rows: Vec<FoldRow>) -> Card {
    let mut card = opened_card();
    card.fold = Some(CardFold {
        line: FoldLine {
            state: "not".into(),
            left: Some(1),
            checks: false,
            ..Default::default()
        },
        rows,
        green: String::new(),
        heads: vec![],
        soft: None,
    });
    card
}

fn call_row(start: bool, holds: &str) -> FoldRow {
    FoldRow {
        id: "ended".into(),
        kind: "ended".into(),
        mark: RowMark::Act,
        title: "Fix sessions ended".into(),
        part: "row ended".into(),
        call: true,
        owner: FoldOwner {
            kind: "call".into(),
            name: "you".into(),
            said: "you".into(),
            start,
            holds: holds.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn a_call_with_no_session_offers_start_a_fix_session() {
    let card = card_with_rows(vec![call_row(true, "")]);
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(world_with(card)));
    let mut harness = harness("call-start.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    harness
        .get_by_role_and_label(egui::Role::Link, "Start a fix session")
        .click();
    harness.run_steps(3);
    assert_eq!(
        *actions.lock().unwrap(),
        [CardAction::Start {
            key: "api#221".into(),
            repo: "api".into(),
            number: prw_types::PrNumber::new(221),
        }],
        "the press asks prw to start a fix session on this PR"
    );
}

#[test]
fn a_call_a_session_holds_says_who_holds_it_and_offers_no_start() {
    let card = card_with_rows(vec![call_row(true, "API-3")]);
    let (prw, _, _) = FakePrw::with(vec![], Ok(world_with(card)));
    let mut harness = harness("call-holds.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    assert!(
        harness.query_by_label("API-3 holds it").is_some(),
        "the cell says who holds the PR"
    );
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Link, "Start a fix session")
            .is_none(),
        "no second session starts while one holds it"
    );
}

#[test]
fn a_call_with_nothing_to_start_offers_nothing() {
    let card = card_with_rows(vec![call_row(false, "")]);
    let (prw, _, _) = FakePrw::with(vec![], Ok(world_with(card)));
    let mut harness = harness("call-none.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Start a fix session")
        .is_none());
}

#[test]
fn an_opened_ended_row_lists_its_ended_session_link_and_your_call_comment() {
    let mut ended = call_row(true, "");
    ended.body = true;
    ended.opens = part(serde_json::json!({
        "kind": "ended",
        "parts": [
            {
                "kind": "session",
                "id": "PRJ-191-api-191-fix",
                "name": "PRJ-191-api-191-fix",
                "endedAt": "17:50"
            },
            {
                "kind": "comment",
                "id": "PRRT_1",
                "first": reply("lena", "17:40", &serde_json::json!([text_part("Did anyone set it up?")])),
                "thread": {"label": "", "part": "", "older": 0, "newest": []},
                "place": {"text": "src/a.rs:12", "url": "https://github.com/acme/api/pull/191#discussion_r1"},
                "state": {"said": {"look": "call", "text": "your call · Did anyone change it?"}},
                "mark": {"choices": [], "label": "Mark", "value": ""},
                "draft": null
            }
        ]
    }));
    let card = card_with_rows(vec![ended]);
    let (prw, _, _) = FakePrw::with(vec![], Ok(world_with(card)));
    let screens = Arc::clone(&prw.screens);
    let mut harness = harness("call-ended-parts.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    harness.get_by_role_and_label(egui::Role::Link, "PRJ-191-api-191-fix");
    harness.get_by_label("ended 17:50");
    harness.get_by_label("Did anyone set it up?");
    harness.get_by_label("your call · Did anyone change it?");
    harness
        .get_by_role_and_label(egui::Role::Link, "src/a.rs:12")
        .click();

    harness
        .get_by_role_and_label(egui::Role::Link, "PRJ-191-api-191-fix")
        .click();
    harness.run_steps(3);
    assert_eq!(
        *screens.lock().unwrap(),
        ["PRJ-191-api-191-fix"],
        "the ended fix session opens when clicked"
    );
}

fn text_piece(text: &str) -> serde_json::Value {
    serde_json::json!({"kind": "text", "text": text})
}

fn reply(who: &str, at: &str, parts: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({"who": who, "at": at, "key": format!("api#221 {who}"), "parts": parts})
}

fn text_part(words: &str) -> serde_json::Value {
    serde_json::json!({"kind": "text", "pieces": [text_piece(words)]})
}

fn open_row(kind: &str, opens: serde_json::Value) -> FoldRow {
    FoldRow {
        id: format!("{kind}-1"),
        kind: kind.into(),
        mark: RowMark::Act,
        title: format!("A {kind} row"),
        call: true,
        body: true,
        part: format!("row {kind}-1"),
        opens: part(opens),
        ..Default::default()
    }
}

#[test]
fn an_opened_comment_draws_its_replies_and_each_part_of_a_line() {
    let newest = reply(
        "you",
        "11:05",
        &serde_json::json!([
            {"kind": "text", "pieces": [text_piece("Because of the "),
                {"kind": "code", "text": "retry"}, text_piece(" cap")]},
            {"kind": "list", "start": null, "items": [[text_piece("first point")], [text_piece("second point")]]},
            {"kind": "code", "text": "let cap = 3;"},
            {"kind": "diff", "line": "2 lines changed", "text": "-a\n+b", "key": "api#221 you 3"},
        ]),
    );
    let comment = open_row(
        "comment",
        serde_json::json!({
            "kind": "comment",
            "first": reply("lena", "11:00", &serde_json::json!([text_part("Why not reuse it?")])),
            "thread": {
                "older": [reply("bo", "10:00", &serde_json::json!([text_part("An old reply")]))],
                "earlier": "1 earlier reply",
                "newest": [newest],
                "wait": {"since": "11:10", "why": "it reads the reply"},
            },
            "place": {"text": "src/upload.rs:42", "url": ""},
        }),
    );
    let (prw, _, _) = FakePrw::with(vec![], Ok(world_with(card_with_rows(vec![comment]))));
    let mut harness = harness("comment-replies.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    for drawn in [
        "lena · 11:00",
        "Why not reuse it?",
        "you · 11:05",
        "Because of the retry cap",
        "first point",
        "second point",
        "let cap = 3;",
        "waiting for the review's answer since 11:10 · it reads the reply",
    ] {
        assert!(
            harness.query_by_label(drawn).is_some(),
            "the card draws {drawn:?}"
        );
    }
    assert!(
        harness.query_by_label("An old reply").is_none(),
        "the earlier replies stay behind their words"
    );
    harness
        .get_by_role_and_label(egui::Role::Link, "1 earlier reply")
        .click();
    harness.run_steps(2);
    assert!(harness.query_by_label("bo · 10:00").is_some());
    assert!(harness.query_by_label("An old reply").is_some());

    assert!(harness.query_by_label("-a\n+b").is_none());
    harness
        .get_by_role_and_label(egui::Role::Link, "2 lines changed · Show")
        .click();
    harness.run_steps(2);
    assert!(
        harness.query_by_label("-a\n+b").is_some(),
        "a diff part shows its lines once asked"
    );
}

#[test]
fn an_opened_finding_draws_its_replies() {
    let finding = open_row(
        "finding",
        serde_json::json!({
            "kind": "finding",
            "problem": "The upload loop retries forever on 504.",
            "place": {"text": "src/upload.rs:42", "url": ""},
            "thread": {
                "older": [], "earlier": "",
                "newest": [reply("lena", "11:20", &serde_json::json!([text_part("Fixed in the next push")]))],
                "wait": null,
            },
        }),
    );
    let (prw, _, _) = FakePrw::with(vec![], Ok(world_with(card_with_rows(vec![finding]))));
    let mut harness = harness("finding-replies.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    assert!(harness.query_by_label("lena · 11:20").is_some());
    assert!(
        harness.query_by_label("Fixed in the next push").is_some(),
        "the finding's replies are drawn under it"
    );
}

const RUNNING_WORLD: &str = include_str!("worlds/my-prs-review-running.json");
const RUNNING_ROWS: [&str; 9] = [
    "Next check",
    "Queue",
    "Get code",
    "Lock",
    "Ticket",
    "Code",
    "Find",
    "Comments",
    "Verdict",
];

fn running_world() -> MyPrs {
    serde_json::from_str::<MyPrs>(RUNNING_WORLD).expect("valid running-review world fixture")
}

fn sent(actions: &RecordedActions) -> Vec<CardAction> {
    actions.lock().unwrap().clone()
}

fn press_of(word: &str) -> CardAction {
    CardAction::Press {
        key: "api#230".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(230),
        word: word.into(),
        auto: false,
        ask: prw_types::AskFor::Full,
    }
}

#[test]
fn a_running_review_draws_nine_rows_and_pause_beside_stop() {
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(running_world()));
    let mut harness = harness("running-review.json", prw);
    harness.get_by_label("Cache the ledger totals").click();
    harness.run_steps(3);

    harness.get_by_label("Review steps: 4 of 9 done");
    for name in RUNNING_ROWS {
        assert_eq!(harness.query_all_by_label(name).count(), 1, "row {name}");
    }
    harness.get_by_label("seen 11:15");
    harness.get_by_label("waited 0 s");
    harness.get_by_label("reading 4 files · working");

    let pause = harness.get_by_role_and_label(egui::Role::Link, "Pause");
    let stop = harness.get_by_role_and_label(egui::Role::Link, "Stop");
    let (pause, stop) = (pause.rect(), stop.rect());
    assert_eq!(pause.center().y, stop.center().y, "one row");
    assert!(pause.max.x <= stop.min.x, "Pause sits before Stop");

    harness
        .get_by_role_and_label(egui::Role::Link, "Pause")
        .click();
    harness.run_steps(4);
    assert_eq!(sent(&actions), [press_of("review-pause")], "once, by word");
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Link, "Pause")
            .is_none(),
        "a paused review offers no Pause"
    );
    harness.get_by_role_and_label(egui::Role::Link, "Resume");
    harness.get_by_role_and_label(egui::Role::Link, "Stop");
    harness.get_by_label("reading 4 files · paused");
}

#[test]
fn a_running_reviews_pause_in_flight_says_pausing() {
    let (inner, _, _, actions) = FakePrw::recording(vec![], Ok(running_world()));
    let prw = SilentPrw {
        inner,
        held: Arc::new(Mutex::new(Vec::new())),
    };
    let mut harness = harness("running-pause-held.json", prw);
    harness.get_by_label("Cache the ledger totals").click();
    harness.run_steps(3);

    harness
        .get_by_role_and_label(egui::Role::Link, "Pause")
        .click();
    harness.run_steps(2);

    harness.get_by_label("Pausing\u{2026}");
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Pause")
        .is_none());
    assert_eq!(sent(&actions), [press_of("review-pause")]);
}

#[test]
fn a_running_review_opens_its_session() {
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(running_world()));
    let screens = Arc::clone(&prw.screens);
    let mut harness = harness("running-terminal.json", prw);
    harness.get_by_label("Cache the ledger totals").click();
    harness.run_steps(3);
    assert!(
        screens.lock().unwrap().is_empty(),
        "nothing is read before the press"
    );

    harness
        .get_by_role_and_label(egui::Role::Link, "Open terminal")
        .click();
    harness.run_steps(12);
    assert_eq!(
        *screens.lock().unwrap(),
        ["review-api-230"],
        "its screen is read once, by the session's id"
    );
    let shown = harness.state().state.sessions.screen.as_ref();
    assert_eq!(
        shown.map(|view| (view.id.as_str(), view.name.as_str())),
        Some(("review-api-230", "api #230: its review session"))
    );
    harness.get_by_label("Refresh Sessions");
    assert!(
        sent(&actions).is_empty(),
        "Open terminal presses nothing of prw's"
    );
}

#[test]
fn a_running_review_with_no_session_yet_has_no_open_terminal() {
    let mut world = running_world();
    world.band.cards[0].review.as_mut().unwrap().run.session = None;
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(world));
    let mut harness = harness("running-no-terminal.json", prw);
    harness.get_by_label("Cache the ledger totals").click();
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(2);
    harness.get_by_role_and_label(egui::Role::Link, "Pause");
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Open terminal")
        .is_none());
}

#[test]
fn stop_asks_first_and_cancel_sends_nothing() {
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(running_world()));
    let mut harness = harness("running-stop.json", prw);
    harness.get_by_label("Cache the ledger totals").click();
    harness.run_steps(3);
    let question = "Stop the review of api #230?";

    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(2);
    harness.get_by_label(question);
    harness.get_by_label(
        "Its session closes; nothing of it was on GitHub. Review now on My PRs starts a new private review.",
    );
    assert!(
        sent(&actions).is_empty(),
        "nothing is sent before the answer"
    );

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label(question).is_none(),
        "Cancel closes it"
    );
    assert!(sent(&actions).is_empty(), "Cancel sends nothing");

    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(4);
    assert_eq!(sent(&actions), [press_of("review-stop")], "once, by word");
    assert!(
        harness.query_by_label(question).is_none(),
        "the answer closes it"
    );
}

#[test]
fn pause_and_stop_are_pressed_while_github_is_out_of_reach() {
    let world = MyPrs {
        cover: Some(offline_cover()),
        ..running_world()
    };
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(world));
    let mut harness = harness("running-offline.json", prw);
    harness.state_mut().state.selected = Some("api#230".into());
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(2);
    harness.get_by_label("Can't reach github.com · VPN or network?");

    harness
        .get_by_role_and_label(egui::Role::Link, "Pause")
        .click();
    harness.run_steps(4);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(4);
    assert_eq!(
        sent(&actions),
        [press_of("review-pause"), press_of("review-stop")],
        "with the cover up, the card's presses still go to prw"
    );
}

const STORY_ROWS: [&str; 3] = [
    "Add the gift flag to orders",
    "Settle the refunds ledger",
    "Tell users when an order closes",
];

#[test]
fn a_group_reads_who_acts_first_and_whether_that_is_you() {
    let band = grouped().band;
    let story = &band.groups[0];
    assert_eq!(story.owner, "You:");
    assert_eq!(story.say, "2 findings");
    assert!(story.needs, "its owner word is drawn warm");
    let retried = &band.groups[1];
    assert_eq!(retried.owner, "Nothing for you now:");
    assert!(!retried.needs);
}

struct PaintedLine {
    points: [egui::Pos2; 2],
    color: egui::Color32,
}

struct PaintedPath {
    points: Vec<egui::Pos2>,
    color: egui::epaint::ColorMode,
}

fn collect_branch_shapes(
    shape: &egui::Shape,
    lines: &mut Vec<PaintedLine>,
    paths: &mut Vec<PaintedPath>,
) {
    match shape {
        egui::Shape::Vec(inner) => {
            for item in inner {
                collect_branch_shapes(item, lines, paths);
            }
        }
        egui::Shape::LineSegment { points, stroke } => {
            lines.push(PaintedLine {
                points: *points,
                color: stroke.color,
            });
        }
        egui::Shape::Path(path) => {
            paths.push(PaintedPath {
                points: path.points.clone(),
                color: path.stroke.color.clone(),
            });
        }
        _ => {}
    }
}

#[test]
fn an_open_story_draws_a_tree_line_stubs_and_corner_with_subtask_prs_one_level_in() {
    let seen_lines: Arc<Mutex<Vec<PaintedLine>>> = Arc::new(Mutex::new(Vec::new()));
    let seen_paths: Arc<Mutex<Vec<PaintedPath>>> = Arc::new(Mutex::new(Vec::new()));
    let out_lines = Arc::clone(&seen_lines);
    let out_paths = Arc::clone(&seen_paths);
    let head =
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(400.0, theme::STORY_HEAD));
    let pr_rect = egui::Rect::from_min_size(
        egui::pos2(0.0, theme::STORY_HEAD),
        egui::vec2(400.0, theme::CARD_ROW + 2.0 * theme::ROW_PAD),
    );
    let sub_rect = egui::Rect::from_min_size(
        egui::pos2(0.0, pr_rect.max.y),
        egui::vec2(400.0, theme::ROW + 2.0 * theme::ROW_PAD),
    );
    let sub_pr_rect = egui::Rect::from_min_size(
        egui::pos2(0.0, sub_rect.max.y),
        egui::vec2(400.0, theme::CARD_ROW + 2.0 * theme::ROW_PAD),
    );
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(400.0, 200.0))
            .build_ui(move |ui| {
                let story_kids = [Kid::pr(pr_rect, 1), Kid::sub(sub_rect, 1, true)];
                Branch::from_head(head.left(), head.center().y, 0, &story_kids).paint(ui);
                let sub_kids = [Kid::pr(sub_pr_rect, 2)];
                Branch::from_head(sub_rect.left(), sub_rect.center().y, 1, &sub_kids).paint(ui);
                let mut lines = Vec::new();
                let mut paths = Vec::new();
                let layer = ui.layer_id();
                ui.ctx().graphics(|graphics| {
                    for clipped in graphics.get(layer).unwrap().all_entries() {
                        collect_branch_shapes(&clipped.shape, &mut lines, &mut paths);
                    }
                });
                *out_lines.lock().unwrap() = lines;
                *out_paths.lock().unwrap() = paths;
            });
    harness.run();
    let lines = seen_lines.lock().unwrap();
    let paths = seen_paths.lock().unwrap();
    let expected_x0 = theme::PAD + theme::CARET / 2.0;
    let expected_x1 = expected_x0 + theme::TREE_STEP;
    assert_eq!(lines.len(), 1, "one horizontal stub for the earlier PR");
    assert_eq!(
        lines[0].points[0],
        egui::pos2(expected_x0, pr_rect.center().y)
    );
    assert_eq!(lines[0].color, SPRING_NIGHT.guide);
    assert_eq!(
        paths.len(),
        2,
        "story corner to subtask, and subtask corner to PR"
    );
    assert_eq!(
        paths[0].color,
        egui::epaint::ColorMode::Solid(SPRING_NIGHT.guide)
    );
    let story_pts = &paths[0].points;
    assert_eq!(story_pts[0].x, expected_x0);
    assert_eq!(story_pts[1].y, sub_rect.center().y - theme::TREE_CORNER);
    let story_end = story_pts.last().unwrap();
    assert!((story_end.y - sub_rect.center().y).abs() < f32::EPSILON);
    assert_eq!(paths[1].points[0].x, expected_x1);
    assert!((paths[1].points[0].x - story_pts[0].x - theme::TREE_STEP).abs() < f32::EPSILON);

    let mut state = State::new();
    state.my_prs = Some(grouped());
    let mut list_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 720.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    list_harness.run_steps(2);
    let x_flat = list_harness.get_by_label("api #219 ↗").rect().left();
    let x_story = list_harness.get_by_label("api #243 ↗").rect().left();
    let x_sub = list_harness.get_by_label("api #241 ↗").rect().left();
    assert!((x_story - x_flat - theme::TREE_STEP).abs() < f32::EPSILON);
    assert!((x_sub - x_story - theme::TREE_STEP).abs() < f32::EPSILON);
    assert!(
        list_harness.query_by_label("api #245 ↗").is_some(),
        "a subtask starts open"
    );
    list_harness
        .get_all_by_role_and_label(egui::Role::Button, "Add the retry window")
        .next()
        .unwrap()
        .click();
    list_harness.run_steps(2);
    assert!(
        list_harness.query_by_label("api #245 ↗").is_none(),
        "clicking an open subtask hides its PR"
    );
    list_harness
        .get_all_by_role_and_label(egui::Role::Button, "Add the retry window")
        .next()
        .unwrap()
        .click();
    list_harness.run_steps(2);
    assert!(
        list_harness.query_by_label("api #245 ↗").is_some(),
        "clicking it again shows its PR"
    );
}

#[test]
fn a_ticket_with_one_pr_is_a_plain_card_and_no_ticket_is_a_fold() {
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(grouped()));
    let mut harness = harness("group-plain.json", prw);
    assert!(harness.query_by_label("Cache the ledger totals").is_some());
    harness
        .get_by_role_and_label(egui::Role::Button, "Cache the totals")
        .click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Cache the ledger totals").is_none(),
        "clicking the one-PR story head folds it"
    );
    harness
        .get_by_role_and_label(egui::Role::Button, "Cache the totals")
        .click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Cache the ledger totals").is_some(),
        "clicking again opens the one-PR story head"
    );
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Button, "No ticket")
            .is_none()
            && harness.query_by_label("No ticket").is_none(),
        "No ticket keeps flat rows with no head"
    );
    assert!(harness.query_by_label("Bump the retry crate").is_some());

    let mut state = State::new();
    state.my_prs = Some(grouped());
    let mut list_harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 640.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    list_harness.run_steps(2);
    let texts = painted_texts(&list_harness);
    assert!(
        !texts
            .iter()
            .any(|text| text.galley.text().starts_with("API-3 · ")),
        "line 2 of #230 leaves the ticket key to its group title"
    );
}

#[test]
fn a_story_lists_its_subtasks_under_their_own_lines() {
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(grouped()));
    let harness = harness("group-subs.json", prw);
    assert!(
        harness.query_by_label("API-8 ↗").is_some(),
        "the subtask's link"
    );
    assert!(harness
        .query_by_role_and_label(egui::Role::Button, "Pay its refunds")
        .is_some());
    assert!(
        harness.query_by_label("API-5 ↗").is_some(),
        "the story's link on its title line"
    );
}

#[test]
fn an_answer_without_groups_draws_its_cards_plain() {
    let mut plain = grouped();
    plain.band.groups.clear();
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(plain));
    let harness = harness("group-none.json", prw);
    for row in [
        "Add the gift flag to orders",
        "Settle the refunds ledger",
        "Retry failed uploads",
        "Cache the ledger totals",
        "Bump the retry crate",
    ] {
        assert!(harness.query_by_label(row).is_some(), "{row}");
    }
    assert!(
        harness.query_by_label("Cancel an order").is_none(),
        "no title line while Jira is signed out"
    );
    assert!(harness.query_by_label("No ticket").is_none());
}

fn card_world(open: bool) -> MyPrs {
    let reply_line = reply(
        "lena",
        "11:20",
        &serde_json::json!([text_part("Thanks, merged it")]),
    );
    let json = serde_json::json!({"band": {"count": 1, "cards": [{
        "key": "api#221", "repo": "api", "number": 221, "title": "Retry upload on timeout",
        "fold": {
            "line": {"state": "not", "left": 2}, "open": open,
            "rows": [
                {"id": "f1", "kind": "finding", "title": "Retry cap is never enforced", "body": true,
                 "open": open, "part": "row f1",
                 "opens": {"kind": "finding", "problem": "The upload loop retries forever on 504."}},
                {"id": "g1", "kind": "settledfinding", "title": "Backoff is settled", "body": true,
                 "open": true, "call": true, "part": "row g1",
                 "opens": {"kind": "settledfinding", "problem": "Backoff was unbounded.",
                     "replies": {"summary": "1 reply", "part": "replies g1", "open": open,
                         "thread": {"older": [], "earlier": "", "newest": [reply_line], "wait": null}}}},
            ],
            "soft": {"summary": "1 optional check failed", "open": open, "rows": [
                {"id": "check:lint", "kind": "check", "title": "lint is red", "part": "row check:lint"},
            ]},
        },
        "review": {"count": "1 of 2 met", "open": open, "summary": REVIEW_SUMMARY},
        "plan": [{"text": "Retry is capped", "pieces": [text_piece("Retry is capped")], "status": "done"}],
        "plan_open": open,
    }]}});
    serde_json::from_str::<MyPrs>(&json.to_string()).expect("valid card world")
}

struct Part {
    role: egui::Role,
    button: &'static str,
    probe: &'static str,
    starts_open: bool,
}

const PARTS: [Part; 6] = [
    Part {
        role: egui::Role::Button,
        button: "Not ready",
        probe: "Retry cap is never enforced",
        starts_open: true,
    },
    Part {
        role: egui::Role::Button,
        button: "1 optional check failed",
        probe: "lint is red",
        starts_open: false,
    },
    Part {
        role: egui::Role::Button,
        button: "Retry cap is never enforced",
        probe: "The upload loop retries forever on 504.",
        starts_open: false,
    },
    Part {
        role: egui::Role::Button,
        button: "Review",
        probe: REVIEW_SUMMARY,
        starts_open: false,
    },
    Part {
        role: egui::Role::Button,
        button: "Plan",
        probe: "Retry is capped",
        starts_open: false,
    },
    Part {
        role: egui::Role::Link,
        button: "1 reply",
        probe: "Thanks, merged it",
        starts_open: false,
    },
];

fn on_the_card(name: &str) -> (Harness<'static, App>, Answers, RecordedActions) {
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(card_world(false)));
    let answers = Arc::clone(&prw.replies);
    let mut harness = harness(name, prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);
    (harness, answers, actions)
}

#[test]
fn an_older_read_never_changes_a_card_fold() {
    for part in &PARTS {
        let (mut harness, answers, actions) = on_the_card("older-card-fold.json");
        let shown = |harness: &Harness<'static, App>| harness.query_by_label(part.probe).is_some();
        assert_eq!(
            shown(&harness),
            part.starts_open,
            "{} starts by its rule",
            part.button
        );

        harness
            .get_by_role_and_label(part.role, part.button)
            .click();
        harness.run_steps(3);
        let pressed = !part.starts_open;
        assert_eq!(shown(&harness), pressed, "{} after the press", part.button);

        answers.lock().unwrap().push_back(Ok(card_world(!pressed)));
        harness.get_by_label("Refresh My PRs").click();
        harness.run_steps(4);
        assert_eq!(
            shown(&harness),
            pressed,
            "{} stays as pressed after an older read",
            part.button
        );
        assert!(
            actions.lock().unwrap().is_empty(),
            "{} sent nothing to prw",
            part.button
        );
    }
}

#[test]
fn a_press_on_one_card_part_changes_no_other_part() {
    let (mut harness, _, _) = on_the_card("one-card-part.json");
    harness
        .get_by_role_and_label(egui::Role::Button, "Review")
        .click();
    harness.run_steps(3);
    for part in PARTS.iter().filter(|part| part.probe != REVIEW_SUMMARY) {
        assert_eq!(
            harness.query_by_label(part.probe).is_some(),
            part.starts_open,
            "{} is as it started",
            part.button
        );
    }
}

#[test]
fn a_press_on_a_part_of_one_card_leaves_the_same_part_of_another_closed() {
    let mut other = card_world(false).band.cards.remove(0);
    other.key = "api#222".into();
    other.title = "Drop the old client".into();
    let mut world = card_world(false);
    world.band.cards.push(other);
    world.band.count = 2;
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(world));
    let mut harness = harness("two-cards.json", prw);
    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);
    harness.state_mut().focus_pane(Pane::Detail);
    harness.run_steps(2);
    harness
        .get_by_role_and_label(egui::Role::Button, "Review")
        .click();
    harness.run_steps(3);
    assert!(harness.query_by_label(REVIEW_SUMMARY).is_some());

    harness.get_by_label("Drop the old client").click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label(REVIEW_SUMMARY).is_none(),
        "the other card's Review fold is still closed"
    );
}

#[test]
fn a_group_press_sends_nothing_to_prw_and_an_older_read_never_reopens_it() {
    let (prw, _, _, actions) = FakePrw::recording(vec![], Ok(grouped()));
    let answers = Arc::clone(&prw.replies);
    let mut harness = harness("group-older.json", prw);
    for row in STORY_ROWS {
        assert!(
            harness.query_by_label(row).is_some(),
            "{row} is under its open story"
        );
    }

    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel an order")
        .click();
    harness.run_steps(3);
    for row in STORY_ROWS {
        assert!(
            harness.query_by_label(row).is_none(),
            "{row} is hidden by the closed fold"
        );
    }

    answers.lock().unwrap().push_back(Ok(grouped()));
    harness.get_by_label("Refresh My PRs").click();
    harness.run_steps(4);
    for row in STORY_ROWS {
        assert!(
            harness.query_by_label(row).is_none(),
            "{row} stays hidden after an older read"
        );
    }
    assert!(
        actions.lock().unwrap().is_empty(),
        "a group press is sent nowhere"
    );
}

#[test]
fn a_press_on_one_group_changes_no_other_group() {
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(grouped()));
    let mut harness = harness("group-other.json", prw);
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel an order")
        .click();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_role_and_label(egui::Role::Button, "Make uploads retry")
            .is_some()
            && harness.query_by_label("Retry failed uploads").is_some()
            && harness.query_by_label("Bump the retry crate").is_some(),
        "other groups stay open"
    );
}

#[test]
fn a_group_never_pressed_starts_open() {
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(grouped()));
    let harness = harness("group-start.json", prw);
    assert!(
        harness.query_by_label("Retry failed uploads").is_some(),
        "API-7 starts open, as the window's rule says"
    );
    assert!(harness
        .query_by_label("Retry button on the upload page")
        .is_some());
}

const PANE: egui::Vec2 = egui::vec2(720.0, 720.0);
const CARD_HIGH: f32 = theme::CARD_ROW + 2.0 * theme::ROW_PAD;
const SUBTASK_HIGH: f32 = theme::ROW + 2.0 * theme::ROW_PAD;

#[derive(Default)]
struct Stories {
    band: prw_window::myprs::Band,
    lines: Vec<(String, f32)>,
}

impl Stories {
    fn of_one_pr(count: usize) -> Stories {
        let mut stories = Stories::default();
        for at in 0..count {
            stories.story(&format!("{at}"), 1, None);
        }
        stories
    }

    fn with_subtasks(count: usize) -> Stories {
        let mut stories = Stories::default();
        for at in 0..count {
            stories.story(&format!("{at}"), 1, Some(1));
        }
        stories
    }

    fn cards(&mut self, of: &str, count: usize) -> Vec<String> {
        (0..count)
            .map(|_| {
                let at = self.band.cards.len();
                let title = format!("Change {at} of {of}");
                self.lines.push((title.clone(), CARD_HIGH));
                let key = format!("api#{at}");
                self.band.cards.push(Card {
                    key: key.clone(),
                    number: prw_types::PrNumber::new(u64::try_from(at).unwrap()),
                    ..calm_card(&title)
                });
                key
            })
            .collect()
    }

    fn story(&mut self, name: &str, prs: usize, subtask_prs: Option<usize>) {
        let title = format!("Story {name}");
        self.lines.push((title.clone(), theme::STORY_HEAD));
        let cards = self.cards(&title, prs);
        let subs = subtask_prs.map(|prs| {
            let title = format!("Subtask {name}");
            self.lines.push((title.clone(), SUBTASK_HIGH));
            prw_window::myprs::Sub {
                key: format!("SUB-{name}"),
                cards: self.cards(&title, prs),
                title,
                ..Default::default()
            }
        });
        self.band.groups.push(prw_window::myprs::Group {
            key: format!("API-{name}"),
            title,
            fold: true,
            cards,
            subs: subs.into_iter().collect(),
            ..Default::default()
        });
        self.band.count = self.band.cards.len();
    }

    fn high(&self) -> f32 {
        self.lines.iter().map(|(_, high)| high).sum()
    }

    fn top_of(&self, line: &str) -> f32 {
        let above = self.lines.iter().take_while(|(name, _)| name != line);
        above.map(|(_, high)| high).sum()
    }

    fn middle_of(&self, line: &str) -> f32 {
        let (_, high) = self.lines.iter().find(|(name, _)| name == line).unwrap();
        self.top_of(line) + high / 2.0
    }

    fn pane(&self) -> StoryPane {
        let mut state = State::new();
        state.my_prs = Some(MyPrs {
            band: self.band.clone(),
            ..Default::default()
        });
        StoryPane::showing(state)
    }
}

struct StoryPane(Harness<'static, State>);

impl StoryPane {
    fn showing(state: State) -> StoryPane {
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(PANE)
                .build_ui_state(
                    |ui, state: &mut State| {
                        List { state }.ui(ui);
                    },
                    state,
                );
        harness.run_steps(3);
        StoryPane(harness)
    }

    fn lines(&self) -> Vec<(String, egui::Rect)> {
        let mut lines: Vec<(String, egui::Rect)> = self
            .0
            .query_all_by_role(egui::Role::Button)
            .filter_map(|node| {
                let label = node.accesskit_node().label()?;
                ["Story ", "Subtask ", "Change "]
                    .iter()
                    .any(|kind| label.starts_with(kind))
                    .then(|| (label, node.rect()))
            })
            .collect();
        lines.sort_by(|(_, one), (_, other)| one.top().total_cmp(&other.top()));
        lines
    }

    fn drawn(&self, kind: &str) -> usize {
        let lines = self.lines();
        lines
            .iter()
            .filter(|(name, _)| name.starts_with(kind))
            .count()
    }

    fn view(&self) -> egui::Rangef {
        let head = self.0.get_by_label("Refresh My PRs").rect();
        egui::Rangef::new(head.bottom() + theme::ROW, PANE.y - self.list().left())
    }

    fn list(&self) -> egui::Rect {
        self.0
            .get_by(|node| {
                node.role() == egui::Role::List
                    && node
                        .label()
                        .is_some_and(|label| label.starts_with("My PRs, "))
            })
            .rect()
    }

    fn scroll(&mut self, by: f32) {
        self.0.hover_at(egui::pos2(PANE.x / 2.0, PANE.y / 2.0));
        self.0.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -by),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        });
        self.0.run_steps(3);
    }

    fn press(&mut self, line: &str) {
        self.0
            .get_by_role_and_label(egui::Role::Button, line)
            .click();
        self.0.run_steps(2);
    }

    fn stand_as(&self, stories: &Stories, at: &str) {
        let lines = self.lines();
        let list = self.list();
        for (name, rect) in &lines {
            assert_eq!(
                rect.top(),
                list.top() + stories.top_of(name),
                "{at}: {name} starts where the lines above it end"
            );
        }
        for pair in lines.windows(2) {
            assert_eq!(
                pair[0].1.bottom(),
                pair[1].1.top(),
                "{at}: no gap and no overlap from {} to {}",
                pair[0].0,
                pair[1].0
            );
        }
        let view = self.view();
        let (_, first) = lines.first().expect("a line is drawn");
        let (name, last) = lines.last().expect("a line is drawn");
        assert!(first.top() <= view.min, "{at}: the top of the view is full");
        assert!(
            last.bottom() >= view.max || *name == stories.lines.last().unwrap().0,
            "{at}: the view is full down to {name}"
        );
        assert_eq!(list.height(), stories.high(), "{at}: the list's height");
    }

    fn branches(&self) -> (Vec<PaintedLine>, Vec<PaintedPath>) {
        let mut lines = Vec::new();
        let mut paths = Vec::new();
        for clipped in &self.0.output().shapes {
            collect_branch_shapes(&clipped.shape, &mut lines, &mut paths);
        }
        lines.retain(|line| line.color == SPRING_NIGHT.guide);
        paths.retain(|path| path.color == egui::epaint::ColorMode::Solid(SPRING_NIGHT.guide));
        (lines, paths)
    }
}

#[test]
fn a_hundred_stories_draw_only_the_lines_in_view() {
    let pane = Stories::of_one_pr(100).pane();
    let (heads, cards) = (pane.drawn("Story "), pane.drawn("Change "));
    assert!(0 < cards && cards < 30, "{cards} of 100 cards are drawn");
    assert!(0 < heads && heads < 30, "{heads} of 100 heads are drawn");
}

#[test]
fn the_subtask_lines_out_of_view_are_not_drawn() {
    let pane = Stories::with_subtasks(100).pane();
    let subtasks = pane.drawn("Subtask ");
    assert!(
        0 < subtasks && subtasks < 30,
        "{subtasks} of 100 subtask lines are drawn"
    );
}

#[test]
fn the_lines_of_my_prs_stand_without_a_gap_wherever_the_list_is_scrolled() {
    let stories = Stories::with_subtasks(100);
    let last = "Change 199 of Subtask 99";
    let mut pane = stories.pane();
    pane.stand_as(&stories, "at the top");
    for step in 1..=20 {
        pane.scroll(50.0);
        pane.stand_as(&stories, &format!("after {step} turns of the wheel"));
    }
    pane.scroll(stories.high() / 2.0);
    pane.stand_as(&stories, "after a jump to the middle");
    pane.scroll(stories.high());
    pane.stand_as(&stories, "after a jump to the end");
    let shown = pane
        .0
        .get_by_role_and_label(egui::Role::Button, last)
        .rect();
    assert!(
        pane.view().contains(shown.top()) && pane.view().contains(shown.bottom()),
        "the last PR of the last story is reached: {shown:?}"
    );
}

#[test]
fn my_prs_is_one_list_that_says_how_many_prs_it_shows() {
    let mut pane = Stories::with_subtasks(100).pane();
    assert!(pane.0.query_by_label("My PRs, 200 PRs").is_some());
    pane.press("Story 0");
    assert!(
        pane.0.query_by_label("My PRs, 198 PRs").is_some(),
        "the PRs of a closed story are not in the list"
    );
}

#[test]
fn a_tree_line_reaches_from_a_head_above_the_view_to_a_pr_below_it() {
    let mut stories = Stories::default();
    stories.story("first", 40, Some(40));
    stories.story("second", 1, None);
    let mut pane = stories.pane();
    let left = pane.list().left();
    let corner = |level: f32| left + theme::PAD + level * theme::TREE_STEP + theme::CARET / 2.0;
    let stub_end = |level: f32| left + theme::PAD + level * theme::TREE_STEP + theme::KIT_STROKE;

    let own_middle = stories.top_of("Change 20 of Story first");
    pane.scroll(own_middle);
    let top = pane.list().top();
    assert!(top + stories.top_of("Change 0 of Story first") < 0.0);
    let (stubs, paths) = pane.branches();
    assert_eq!(paths.len(), 1, "only the story's own line is in view");
    let line = &paths[0].points;
    let head = top + stories.middle_of("Story first") + theme::CARET / 2.0;
    let subtask = top + stories.middle_of("Subtask first");
    assert!(subtask > PANE.y, "the line ends below the view");
    assert_eq!(line[0], egui::pos2(corner(0.0), head));
    assert_eq!(
        line[1],
        egui::pos2(corner(0.0), subtask - theme::TREE_CORNER)
    );
    let subtask_caret = left + theme::PAD + theme::TREE_STEP;
    assert_eq!(*line.last().unwrap(), egui::pos2(subtask_caret, subtask));
    for at in 20..30 {
        let cy = top + stories.middle_of(&format!("Change {at} of Story first"));
        let ends = [egui::pos2(corner(0.0), cy), egui::pos2(stub_end(1.0), cy)];
        assert!(
            stubs.iter().any(|stub| stub.points == ends),
            "a stub leads to PR {at} at {ends:?}"
        );
    }

    pane.scroll(stories.top_of("Change 60 of Subtask first") - own_middle);
    let top = pane.list().top();
    let (_, paths) = pane.branches();
    assert_eq!(paths.len(), 1, "only the subtask's own line is in view");
    let line = &paths[0].points;
    let head = top + stories.middle_of("Subtask first") + theme::CARET / 2.0;
    let last = top + stories.middle_of("Change 79 of Subtask first");
    assert!(head < 0.0 && last > PANE.y, "both ends are out of view");
    assert_eq!(line[0], egui::pos2(corner(1.0), head));
    assert_eq!(line[1], egui::pos2(corner(1.0), last - theme::TREE_CORNER));
    assert_eq!(*line.last().unwrap(), egui::pos2(stub_end(2.0), last));
}

#[test]
fn tab_goes_from_the_last_card_in_view_through_the_stories_below() {
    let stories = Stories::with_subtasks(100);
    let mut pane = stories.pane();
    let view = pane.view();
    let (from, _) = pane
        .lines()
        .into_iter()
        .rfind(|(name, rect)| name.starts_with("Change ") && rect.bottom() <= view.max)
        .expect("a card is whole in view");
    pane.0
        .get_by_role_and_label(egui::Role::Button, &from)
        .focus();
    pane.0.run_steps(2);
    let start = stories.lines.iter().position(|(name, _)| *name == from);
    for (name, _) in &stories.lines[start.unwrap() + 1..][..9] {
        let reached = (0..6).any(|_| {
            pane.0.key_press(egui::Key::Tab);
            pane.0.run_steps(3);
            pane.0
                .query_by_role_and_label(egui::Role::Button, name)
                .is_some_and(|line| line.accesskit_node().is_focused())
        });
        assert!(reached, "Tab goes on to {name}");
        let rect = pane
            .0
            .get_by_role_and_label(egui::Role::Button, name)
            .rect();
        assert!(
            view.contains(rect.top()) && rect.bottom() <= view.max,
            "{name} is scrolled into view: {rect:?}"
        );
    }
}

#[test]
fn a_press_on_a_head_or_a_subtask_line_folds_it_at_once() {
    let mut pane = Stories::with_subtasks(100).pane();
    let of_first = |pane: &StoryPane| {
        let lines = pane.lines().into_iter().map(|(name, _)| name);
        lines.take(4).collect::<Vec<_>>()
    };
    let open = [
        "Story 0",
        "Change 0 of Story 0",
        "Subtask 0",
        "Change 1 of Subtask 0",
    ];
    assert_eq!(of_first(&pane), open);
    pane.press("Subtask 0");
    assert_eq!(of_first(&pane), [open[0], open[1], open[2], "Story 1"]);
    pane.press("Story 0");
    assert_eq!(
        of_first(&pane),
        [open[0], "Story 1", "Change 2 of Story 1", "Subtask 1"]
    );
    pane.press("Story 0");
    pane.press("Subtask 0");
    assert_eq!(of_first(&pane), open);
}

#[test]
fn a_pr_that_stands_in_two_stories_is_drawn_under_both() {
    let mut stories = Stories::of_one_pr(2);
    stories.band.groups[1].cards = stories.band.groups[0].cards.clone();
    let lines = stories.pane().lines();
    let names: Vec<&str> = lines.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Story 0",
            "Change 0 of Story 0",
            "Story 1",
            "Change 0 of Story 0"
        ]
    );
}

#[test]
fn a_picked_repo_leaves_only_the_stories_that_hold_its_prs() {
    let mut stories = Stories::with_subtasks(3);
    stories.band.cards[3].repo = "web".into();
    let mut state = State::new();
    state.my_prs = Some(MyPrs {
        band: stories.band,
        ..Default::default()
    });
    state.repo_filter = Some("web".into());
    let lines = StoryPane::showing(state).lines();
    let names: Vec<&str> = lines.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Story 1", "Subtask 1", "Change 3 of Subtask 1"]);
}

#[test]
fn a_card_part_never_pressed_starts_by_its_rule() {
    let (harness, _, _) = on_the_card("card-starts.json");
    assert!(
        harness
            .query_by_label("Retry cap is never enforced")
            .is_some(),
        "Not ready starts open"
    );
    assert!(
        harness.query_by_label("lint is red").is_none(),
        "the optional checks start closed"
    );
    assert!(
        harness
            .query_by_label("The upload loop retries forever on 504.")
            .is_none(),
        "a row that waits for no call starts closed"
    );
    assert!(
        harness.query_by_label("Backoff was unbounded.").is_some(),
        "a row that waits for your call starts open"
    );
    assert!(
        harness.query_by_label(REVIEW_SUMMARY).is_none(),
        "Review starts closed"
    );
    assert!(
        harness.query_by_label("Retry is capped").is_none(),
        "Plan starts closed"
    );
}

#[test]
fn a_pressed_group_is_as_left_after_a_restart() {
    let layout = fresh("group-restart.json");
    let start = |layout: PathBuf| {
        let (prw, _, _, _) = FakePrw::recording(vec![], Ok(grouped()));
        let mut harness =
            prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
                .with_size(egui::vec2(1600.0, 900.0))
                .build_eframe(|_cc| App::new(layout, Box::new(prw)));
        harness.run_steps(3);
        harness
    };
    let mut harness = start(layout.clone());
    harness
        .get_by_role_and_label(egui::Role::Button, "Cancel an order")
        .click();
    harness.run_steps(3);
    assert!(harness
        .query_by_label("Settle the refunds ledger")
        .is_none());
    drop(harness);

    let harness = start(layout);
    assert!(
        harness
            .query_by_label("Settle the refunds ledger")
            .is_none(),
        "the story is as left"
    );
    assert!(
        harness.query_by_label("Retry failed uploads").is_some(),
        "a group never pressed starts open"
    );
}

fn caret_lines(harness: &Harness<'static, State>) -> usize {
    fn count(shape: &egui::Shape, above: f32) -> usize {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().map(|shape| count(shape, above)).sum(),
            egui::Shape::Path(path)
                if path.points.len() == 3
                    && (path.stroke.width - 1.4).abs() < f32::EPSILON
                    && path.points[0].y < above =>
            {
                1
            }
            _ => 0,
        }
    }
    let history = harness.get_by_label("History").rect().top();
    harness
        .output()
        .shapes
        .iter()
        .map(|clipped| count(&clipped.shape, history))
        .sum()
}

#[test]
fn a_card_in_the_list_draws_no_chevron() {
    let mut state = State::new();
    state.my_prs = Some(world_with(opened_card()));
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run_steps(2);
    assert_eq!(caret_lines(&harness), 0, "a closed card has no chevron");

    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);
    assert_eq!(caret_lines(&harness), 0, "a picked card has no chevron");
}

#[test]
fn a_click_on_a_card_shows_its_details_in_detail_and_no_body_under_its_row() {
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(world_with(opened_card())));
    let mut harness = harness("click-shows-detail.json", prw);
    assert!(
        harness.query_by_label("Not ready").is_none(),
        "nothing is shown before a card is picked"
    );

    harness.get_by_label("Retry upload on timeout").click();
    harness.run_steps(3);

    assert_eq!(harness.state().state.selected.as_deref(), Some("api#221"));
    assert!(
        harness.query_by_label("Opened in the list").is_none(),
        "Detail draws the body itself"
    );
    for words in ["Not ready", "Plan", "Automation"] {
        assert_eq!(
            harness.query_all_by_label(words).count(),
            1,
            "{words:?} is drawn once, in Detail"
        );
    }
    harness
        .get_by_role_and_label(egui::Role::Button, "Automation")
        .click();
    harness.run_steps(3);
    assert_eq!(
        harness.query_all_by_label("Auto-fix").count(),
        1,
        "\"Auto-fix\" is drawn once, in Detail"
    );
}

#[test]
fn the_pr_numbers_stand_first_in_one_column_across_the_cards() {
    let mut state = State::new();
    state.my_prs = Some(grouped());
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 720.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run_steps(2);

    let level1: Vec<f32> = ["api #243 ↗", "api #231 ↗", "web #88 ↗", "api #230 ↗"]
        .iter()
        .map(|number| harness.get_by_label(number).rect().left())
        .collect();
    assert!(
        level1
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < f32::EPSILON),
        "level-1 PR numbers share one left edge: {level1:?}"
    );
    let level2: Vec<f32> = ["api #241 ↗", "api #244 ↗", "api #242 ↗"]
        .iter()
        .map(|number| harness.get_by_label(number).rect().left())
        .collect();
    assert!(
        level2
            .windows(2)
            .all(|pair| (pair[0] - pair[1]).abs() < f32::EPSILON),
        "subtask PR numbers share one left edge: {level2:?}"
    );
    assert!((level2[0] - level1[0] - theme::TREE_STEP).abs() < f32::EPSILON);
    let flat = harness.get_by_label("api #219 ↗").rect().left();
    assert!((level1[0] - flat - theme::TREE_STEP).abs() < f32::EPSILON);
    assert!(
        flat < 60.0,
        "the number starts the row, before the title: {flat:?}"
    );
}

fn list_of(card: Card, width: f32) -> Harness<'static, State> {
    let mut state = State::new();
    state.my_prs = Some(world_with(card));
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(width, 200.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run_steps(2);
    harness
}

#[test]
fn hovering_a_card_whose_title_fits_shows_no_tooltip() {
    let card = opened_card();
    let title = card.title.clone();
    let mut harness = list_of(card, 900.0);
    harness.get_by_label(&title).hover();
    harness.run_steps(8);
    assert_eq!(
        harness.query_all_by_label_contains(&title).count(),
        1,
        "only the row names the title: no tooltip repeats it"
    );
}

#[test]
fn hovering_a_card_whose_title_is_cut_shows_the_full_title_only() {
    let mut card = opened_card();
    card.title =
        "Retry upload on timeout and back off with a jitter that never goes over the cap".into();
    let title = card.title.clone();
    let mut harness = list_of(card, 420.0);
    harness.get_by_label(&title).hover();
    harness.run_steps(8);
    assert_eq!(
        harness.query_all_by_label(&title).count(),
        2,
        "the row, and a tooltip of exactly the title"
    );
}

#[test]
fn a_card_says_its_repo_lines_draft_and_age() {
    let card = |repo: &str, lines: Option<u64>, draft: bool, age: Option<&str>| Card {
        repo: repo.to_string(),
        lines,
        draft,
        age: age.map(str::to_string),
        ..Card::default()
    };
    assert_eq!(
        card("api", Some(142), true, Some("1 h")).meta(),
        "api · 142 lines · draft · 1 h"
    );
    assert_eq!(card("api", None, false, Some("1 h")).meta(), "api · 1 h");
    assert_eq!(
        card("", Some(142), true, Some("1 h")).meta(),
        "142 lines · draft · 1 h"
    );
    assert_eq!(card("", None, false, None).meta(), "");
}

fn detail_of(card: Card, width: f32) -> Harness<'static, State> {
    let mut state = State::new();
    let mut data = MyPrs::default();
    data.band.count = 1;
    state.selected = Some(card.key.clone());
    data.band.cards.push(card);
    state.my_prs = Some(data);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(width, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Detail {
                        state,
                        view: MainView::MyPrs,
                    }
                    .ui(ui);
                },
                state,
            );
    harness.run();
    harness
}

fn painted_texts<'a>(harness: &'a Harness<'_, State>) -> Vec<&'a egui::epaint::TextShape> {
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        push_texts(&clipped.shape, &mut found);
    }
    found
}

#[test]
fn a_not_ready_row_with_a_long_owner_stays_inside_the_panel() {
    let owner_said =
        "accounts-186-conflict · Blocked: I have no rebase to work on, and #186 is still not ready · idle";
    for width in [480.0, 320.0] {
        let mut card = calm_card("Long owner row");
        card.fold = Some(CardFold {
            line: FoldLine {
                state: "not".into(),
                left: Some(1),
                checks: false,
                ..Default::default()
            },
            rows: vec![FoldRow {
                id: "behind".into(),
                kind: "conflict".into(),
                mark: RowMark::default(),
                title: "Conflicts with main".into(),
                part: "conflict".into(),
                owner: FoldOwner {
                    kind: "idle".into(),
                    said: owner_said.into(),
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        });
        let harness = detail_of(card, width);
        let row_rect = harness.get_by_label("Conflicts with main").rect();
        let texts = painted_texts(&harness);
        let title = texts
            .iter()
            .copied()
            .find(|t| t.galley.text().starts_with("Conflicts"))
            .expect("painted title text");
        let owner = texts
            .iter()
            .copied()
            .find(|t| t.galley.text().starts_with("accounts-186"))
            .expect("painted owner text");
        assert!(
            owner.pos.x >= row_rect.left(),
            "owner overflows left at width {width}: owner_x={}, row_left={}",
            owner.pos.x,
            row_rect.left()
        );
        assert!(
            title.galley.size().x > 0.0,
            "title got zero width at width {width}"
        );
        assert!(
            title.pos.x > row_rect.left() + prw_ui::theme::PAD,
            "title overlaps circle at width {width}: title_x={}, row_left={}",
            title.pos.x,
            row_rect.left()
        );
        assert!(
            title.pos.x + title.galley.size().x <= owner.pos.x + 0.5,
            "title runs into owner at width {width}: title_right={}, owner_x={}",
            title.pos.x + title.galley.size().x,
            owner.pos.x
        );
    }
}

#[test]
fn the_merge_step_cell_wraps_by_word_without_justified_letter_gaps() {
    let mut card = calm_card("Step wrapping");
    card.steps = vec![
        CardStep {
            name: "Review".into(),
            state: "done".into(),
            fact: "yesterday 17:45 · 1 found".into(),
            ..Default::default()
        },
        CardStep {
            name: "Fix".into(),
            state: "done".into(),
            fact: "1 settled".into(),
            ..Default::default()
        },
        CardStep {
            name: "Push".into(),
            state: "done".into(),
            fact: "pushed 995e793".into(),
            ..Default::default()
        },
        CardStep {
            name: "Merge".into(),
            state: "waits".into(),
            fact: "Conflicts with PRJ-7258".into(),
            ..Default::default()
        },
    ];
    let harness = detail_of(card, 420.0);
    let texts = painted_texts(&harness);
    let merge = texts
        .iter()
        .copied()
        .find(|t| t.galley.text() == "Conflicts with PRJ-7258")
        .expect("painted merge step fact");
    assert!(
        !merge.galley.job.justify,
        "step fact should not justify-stretch across column width"
    );
    let row_words: Vec<String> = merge
        .galley
        .rows
        .iter()
        .map(|row| row.text().trim().to_string())
        .collect();
    assert!(
        row_words
            .iter()
            .all(|line| !line.chars().any(|_| line.len() == 1)),
        "wrapped by letter instead of word: {row_words:?}"
    );
    for row in &merge.galley.rows {
        for pair in row.glyphs.windows(2) {
            if !pair[0].chr.is_whitespace() && !pair[1].chr.is_whitespace() {
                let gap = pair[1].pos.x - (pair[0].pos.x + pair[0].advance_width);
                assert!(
                    gap < 1.0,
                    "stretched letter spacing between {:?} and {:?}: {gap}",
                    pair[0].chr,
                    pair[1].chr
                );
            }
        }
    }
}

#[test]
fn a_cards_hint_shows_in_detail() {
    let mut card = opened_card();
    card.tip = Some("On PR 184, answer Lena".into());
    let harness = detail_of(card, 420.0);
    harness.get_by_label("On PR 184, answer Lena");
}

#[test]
fn a_card_with_no_hint_adds_no_line_to_detail() {
    let below = |tip: Option<&str>| {
        let mut card = opened_card();
        card.tip = tip.map(str::to_string);
        detail_of(card, 420.0)
            .get_by_label("Review (2)")
            .rect()
            .min
            .y
    };
    assert_eq!(below(Some("")), below(None));
    assert!(
        below(Some("On PR 184, answer Lena")) > below(None),
        "a hint takes a line"
    );
}

#[test]
fn a_rows_facts_leave_out_the_repo_the_age_and_a_grouped_key() {
    let card = |ticket: Option<&str>| Card {
        repo: "accounts".into(),
        lines: Some(41),
        age: Some("2 d".into()),
        ticket: ticket.map(str::to_string),
        ..Card::default()
    };
    assert_eq!(card(None).facts(false), ["41 lines"]);
    assert_eq!(
        card(Some("API-8148")).facts(false),
        ["API-8148", "41 lines"]
    );
    assert_eq!(card(None).facts(true), ["41 lines"]);
    assert_eq!(card(Some("API-8148")).facts(true), ["41 lines"]);
    assert_eq!(card(None).age_words(), Some("2 d"));
}

#[test]
fn an_empty_age_is_left_out_of_both_lines() {
    let card = Card {
        repo: "accounts".into(),
        lines: Some(41),
        draft: true,
        age: Some(String::new()),
        ticket: Some("API-8148".into()),
        ticket_claim: Some(prw_window::myprs::TicketClaim {
            closed: "claim closed".into(),
            ..Default::default()
        }),
        ..Card::default()
    };
    assert_eq!(card.meta(), "accounts · 41 lines · draft");
    assert_eq!(
        card.facts(false),
        ["API-8148", "41 lines", "draft", "claim closed"]
    );
    assert_eq!(card.facts(true), ["41 lines", "draft", "claim closed"]);
    assert_eq!(card.age_words(), None);
    let bare = Card {
        age: Some(String::new()),
        ..Card::default()
    };
    assert_eq!(bare.meta(), "");
    assert_eq!(bare.facts(false), Vec::<String>::new());
}

#[test]
fn calls_words_drops_same_findings_count_and_names_total_when_it_differs() {
    let same = Card {
        word: "2 findings".into(),
        calls: 2,
        ..Card::default()
    };
    assert_eq!(same.stand_word(), "");
    assert_eq!(same.calls_words().as_deref(), Some("Needs your call · 2"));

    let different = Card {
        word: "5 findings".into(),
        calls: 2,
        ..Card::default()
    };
    assert_eq!(different.stand_word(), "");
    assert_eq!(
        different.calls_words().as_deref(),
        Some("Needs your call · 2 of 5 findings")
    );

    let other_word = Card {
        word: "Fix running".into(),
        calls: 2,
        ..Card::default()
    };
    assert_eq!(other_word.stand_word(), "Fix running");
    assert_eq!(
        other_word.calls_words().as_deref(),
        Some("Needs your call · 2")
    );
}

#[test]
fn each_card_starts_where_the_one_above_ends() {
    let mut second = opened_card();
    second.key = "api#222".into();
    second.number = prw_types::PrNumber::new(222);
    second.title = "Split the ledger writer".into();
    let mut state = State::new();
    let mut data = world_with(opened_card());
    data.band.count = 2;
    data.band.cards.push(second);
    state.my_prs = Some(data);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(900.0, 300.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run_steps(2);
    let first = harness.get_by_label("Retry upload on timeout").rect();
    let second = harness.get_by_label("Split the ledger writer").rect();
    assert_eq!(
        first.height(),
        theme::CARD_ROW + 2.0 * theme::ROW_PAD,
        "a card has two lines and row padding"
    );
    assert_eq!(
        second.min.y, first.max.y,
        "the chat button does not pull the next card up"
    );
}

#[test]
fn only_a_review_row_already_there_draws_the_tag() {
    for (said, expected) in [("Already there", 1), ("", 0)] {
        let mut card = calm_card("Tagged findings");
        card.review = Some(CardReview {
            count: "Summary".into(),
            rows: vec![FoldRow {
                id: "f1".into(),
                kind: "finding".into(),
                mark: RowMark::Crit,
                title: "Old race · limits.rs:25".into(),
                part: "review f1".into(),
                owner: FoldOwner {
                    kind: "plain".into(),
                    said: said.into(),
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        });
        let harness = detail_of(card, 600.0);
        assert!(harness.query_by_label("Old race · limits.rs:25").is_some());
        let tags = painted_texts(&harness)
            .iter()
            .filter(|text| text.galley.text() == "Already there")
            .count();
        assert_eq!(tags, expected, "owner said {said:?}");
    }
}

#[test]
fn detail_fold_shows_asked_words() {
    let said = "waits for approval · 2 asked since Dec 3 10:11 · nobody has reviewed yet";
    let mut card = calm_card("Asked");
    card.fold = Some(CardFold {
        line: FoldLine {
            state: "review".into(),
            say: said.into(),
            asked: vec!["mira-k".into(), "dan".into()],
            ..Default::default()
        },
        ..Default::default()
    });
    let harness = detail_of(card, 900.0);
    assert!(painted_texts(&harness)
        .iter()
        .any(|text| text.galley.text().contains(said)));
}

fn reviewers_card() -> Card {
    let mut card = calm_card("Retry upload on timeout");
    card.reviewers = part(serde_json::json!({
        "people": [{"login": "rex", "approved": true}, {"login": "dee", "approved": false},
            {"login": "ivy", "approved": false}],
        "askedLine": "team-api asked 13:12",
        "off": [{"login": "mira-k", "at": "13:20"}],
        "groups": [{"name": "team-api", "count": 4, "new": ["mira-k"]},
            {"name": "team-web", "count": 2, "new": []}],
    }));
    card
}

fn reviewers_picture(file: &str, add: bool) {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = detail_of(reviewers_card(), 720.0);
    if add {
        harness.get_by_label("+ Add").click();
        harness.run();
    }
    std::fs::create_dir_all(&folder).unwrap();
    let image = harness.render().expect("draw the pane");
    image.save(PathBuf::from(folder).join(file)).unwrap();
}

#[test]
fn reviewers_row_picture() {
    reviewers_picture("reviewers-row.png", false);
}

#[test]
fn reviewers_add_picture() {
    reviewers_picture("reviewers-add.png", true);
}

#[test]
fn a_row_number_link_names_its_repo() {
    let card = Card {
        repo: "ledger".into(),
        number: prw_types::PrNumber::new(203),
        url: "https://github.com/org/ledger/pull/203".into(),
        ..calm_card("Set the pool timeouts")
    };
    let expected_url = card.url.clone();
    let mut data = calm_world(&card.title);
    data.band.cards = vec![card];
    let mut state = State::new();
    state.my_prs = Some(data);
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(720.0, 200.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
    harness.run_steps(2);

    harness.get_by_label("ledger #203 ↗").click();
    harness.step();
    let opened = harness
        .output()
        .platform_output
        .commands
        .iter()
        .any(|cmd| *cmd == egui::OutputCommand::OpenUrl(egui::OpenUrl::new_tab(&expected_url)));
    assert!(opened, "the link opens the PR's URL");
}

#[test]
fn my_prs_draws_fewer_rows_than_it_holds() {
    crate::screen::Screen::named("My PRs").draws_fewer_rows_than_it_holds();
}

fn full_review() -> CardReview {
    serde_json::from_value(serde_json::json!({
        "running": false, "count": "1 of 2 met", "summary": "The check and the record match.",
        "criteria": {"rows": [{"n": "AC1", "says": "Golden check runs", "verdict": "met"},
            {"n": "AC2", "says": "Record matches", "verdict": "not met"}]},
        "facts": {"mac": {"mode": "line", "notes": [], "words": "", "facts": [
            {"class": "", "title": "", "pieces": [{"text": "pushed since the review of abc1234", "b": false}]}]}},
        "fixed": {"summary": "Fixed since abc1234: 2", "part": "fixed def5678", "files": [
            {"head": {"kind": "file", "dir": "src/", "name": "limits.rs"},
             "items": [{"line": "25", "problem": "The cap is enforced"},
                       {"line": "40", "problem": "The retry stops"}]}]},
        "settled": {"summary": "Settled", "count": 3, "sections": [{"heading": "Findings", "rows": [
            {"id": "s1", "kind": "finding", "title": "Old race settled", "part": "settled s1"}]}]},
        "rows": [],
    }))
    .unwrap()
}

#[test]
fn the_opened_review_fold_shows_summary_facts_fixes_and_a_closed_settled() {
    let mut card = calm_card("Full review");
    card.review = Some(full_review());
    let mut harness = detail_of(card, 600.0);
    harness
        .get_by_role_and_label(egui::Role::Button, "Review")
        .click();
    harness.run();
    for shown in [
        "The check and the record match.",
        "pushed since the review of abc1234",
        "Fixed since abc1234: 2",
        "The cap is enforced",
        "The retry stops",
    ] {
        assert!(harness.query_by_label(shown).is_some(), "{shown}");
    }
    assert!(harness
        .query_by_role_and_label(egui::Role::Button, "Settled")
        .is_some());
    assert!(harness.query_by_label("Old race settled").is_none());
}

#[test]
fn review_fold_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut card = calm_card("Full review");
    card.review = Some(full_review());
    let mut harness = detail_of(card, 470.0);
    harness
        .get_by_role_and_label(egui::Role::Button, "Review")
        .click();
    harness.run();
    std::fs::create_dir_all(&folder).unwrap();
    let image = harness.render().expect("draw the pane");
    image
        .save(PathBuf::from(folder).join("review-fold.png"))
        .unwrap();
}

fn stacked_card() -> Card {
    let mut card = calm_card("Retry upload on timeout");
    card.reviewers = part(serde_json::json!({
        "people": [{"login": "oswin-larkspur-hallow", "approved": false},
            {"login": "pia-thornquist", "approved": false},
            {"login": "ines-marchand", "approved": true},
            {"login": "wren-calloway", "approved": false},
            {"login": "ottoline-brackwell", "approved": false}],
        "askedLine": "harbor-crew asked 01:12",
        "off": [{"login": "juno-reedmarsh", "at": "01:20"}],
        "groups": [],
    }));
    card
}

fn top_of(harness: &Harness<'_, State>, text: &str) -> f32 {
    painted_texts(harness)
        .iter()
        .find(|shape| shape.galley.text() == text)
        .unwrap_or_else(|| panic!("{text} not painted"))
        .pos
        .y
}

#[test]
fn each_reviewer_login_sits_on_its_own_row_under_the_title() {
    let mut harness = detail_of(stacked_card(), 470.0);
    harness
        .get_by_role_and_label(egui::Role::Button, "Reviewers")
        .click();
    harness.run_steps(2);
    let logins = [
        "oswin-larkspur-hallow",
        "pia-thornquist",
        "ines-marchand",
        "wren-calloway",
        "ottoline-brackwell",
    ];
    let title = top_of(&harness, "Reviewers");
    let rows: Vec<f32> = logins.iter().map(|login| top_of(&harness, login)).collect();
    assert!(rows[0] > title, "the title row holds no login");
    assert!(rows.windows(2).all(|pair| pair[1] > pair[0]), "{rows:?}");
    let x = |label: &str| {
        harness
            .get_by_role_and_label(egui::Role::Button, label)
            .rect()
            .left()
    };
    assert_eq!(x("Take pia-thornquist off"), x("Take wren-calloway off"));
    assert!(harness.query_by_label("ines-marchand approved").is_some());
}

#[test]
fn below_the_logins_come_add_then_undo_then_the_asked_line() {
    let mut harness = detail_of(stacked_card(), 470.0);
    harness
        .get_by_role_and_label(egui::Role::Button, "Reviewers")
        .click();
    harness.run_steps(2);
    let last_login = top_of(&harness, "ottoline-brackwell");
    let add = top_of(&harness, "+ Add");
    let undo = top_of(&harness, "Undo");
    let asked = top_of(&harness, "harbor-crew asked 01:12");
    assert!(last_login < add && add < undo && undo < asked);
}

#[test]
fn reviewers_stacked_picture() {
    let Some(folder) = std::env::var_os("PRW_PICTURES") else {
        return;
    };
    let mut harness = detail_of(stacked_card(), 470.0);
    std::fs::create_dir_all(&folder).unwrap();
    let image = harness.render().expect("draw the pane");
    image
        .save(PathBuf::from(folder).join("reviewers-stacked.png"))
        .unwrap();
}

#[test]
fn detail_of_a_waiting_pr_shows_its_what_once() {
    let mut card = stacked_card();
    let what =
        "Press Chat on this card, paste the accounts rows. The fix session then fixes the record.";
    card.word = "Your go".into();
    card.tip = Some(format!(
        "{what}\nops #310 waits for you. Merge holds them until it is cleared."
    ));
    card.fact = Some(prw_window::myprs::Fact {
        say: format!("Yours: {what}"),
        ..Default::default()
    });
    let harness = detail_of(card, 470.0);
    assert_eq!(
        harness
            .query_all_by_label_contains("Press Chat on this card")
            .count(),
        1,
        "wait mark's what should show once in Detail"
    );
}

#[test]
fn fold_body_shows_your_go_wait_text_without_you_prefix() {
    let mut card = stacked_card();
    let what = "Press Chat on this card, paste the accounts rows, and confirm the rollout.";
    card.fold = Some(CardFold {
        rows: vec![FoldRow {
            call: true,
            id: "wait".into(),
            kind: "wait".into(),
            mark: RowMark::Act,
            title: "Your go".into(),
            body: true,
            part: "row wait".into(),
            opens: part(serde_json::json!({
                "kind": "wait",
                "mark": {
                    "yours": true,
                    "who": "you",
                    "what": what,
                    "by": "ops #310 · set by session, 11:00",
                    "ticket": "API-12",
                },
            })),
            ..Default::default()
        }],
        ..Default::default()
    });
    let harness = detail_of(card, 470.0);
    harness.get_by_label(what);
    assert!(
        harness.query_by_label_contains("you:").is_none(),
        "Your go wait fold row omits redundant 'you:' prefix"
    );
}

#[test]
fn detail_header_shows_full_long_wait_text() {
    let mut card = stacked_card();
    let what = "Step 1: run the migration dry-run on staging.\nStep 2: verify the accounts rows and reply to QA.";
    card.word = "Your go".into();
    card.tip = None;
    card.fact = Some(prw_window::myprs::Fact {
        text: what.into(),
        ..Default::default()
    });
    let harness = detail_of(card, 470.0);
    harness.get_by_label(what);
}

#[test]
fn hovering_your_go_stand_word_shows_wait_tip() {
    let mut card = opened_card();
    let tip = "Check the staging rollout and confirm with QA.\nops #310 waits for you. Merge holds them until it is cleared.";
    card.word = "Your go".into();
    card.tip = Some(tip.into());
    let mut harness = list_of(card, 900.0);
    harness.get_by_label("Your go").hover();
    harness.run_steps(8);
    harness.get_by_label(tip);
}

#[test]
fn my_pr_detail_leads_with_stages_and_blockers_and_folds_secondary_sections() {
    use prw_ui::themes::Scheme;
    let mut card = opened_card();
    card.steps.push(CardStep {
        name: "Merge".into(),
        state: "wait".into(),
        ..Default::default()
    });
    card.reviewers = Some(prw_window::reviewersrow::Reviewers {
        people: vec![prw_window::reviewersrow::Person {
            login: "mira-k".into(),
            approved: true,
        }],
        ..Default::default()
    });
    for dark in [true, false] {
        let (prw, _, _, _) = FakePrw::recording(vec![], Ok(world_with(card.clone())));
        let mut harness = harness(&format!("calm-mypr-detail-{dark}.json"), prw);
        theme::install(&harness.ctx, Scheme::default_for(dark).palette);
        harness.get_by_label("Retry upload on timeout").click();
        harness.run_steps(4);

        let review_y = harness
            .get_by_role_and_label(egui::Role::Label, "Review (2)")
            .rect()
            .top();
        let fix_y = harness
            .get_by_role_and_label(egui::Role::Label, "Fix (0/2)")
            .rect()
            .top();
        let push_y = harness
            .get_by_role_and_label(egui::Role::Label, "Push")
            .rect()
            .top();
        let merge_y = harness
            .get_by_role_and_label(egui::Role::Label, "Merge")
            .rect()
            .top();
        let blockers_y = harness.get_by_label("Not ready").rect().top();
        assert!(
            review_y < blockers_y
                && fix_y < blockers_y
                && push_y < blockers_y
                && merge_y < blockers_y,
            "My PR stages sit above Not ready blockers"
        );

        for fold in ["Reviewers", "Plan", "Review", "Automation"] {
            harness.get_by_role_and_label(egui::Role::Button, fold);
        }
        assert!(
            harness
                .query_by_role_and_label(egui::Role::Switch, "Auto-fix")
                .is_none(),
            "Automation starts collapsed"
        );
        assert!(
            harness.query_by_label("mira-k").is_none(),
            "Reviewers starts collapsed"
        );
        assert!(
            harness
                .query_by_label("An event with ce_type a-b.v1 adds it")
                .is_none(),
            "Plan starts collapsed"
        );

        harness
            .get_by_role_and_label(egui::Role::Button, "Automation")
            .click();
        harness.run_steps(4);
        harness.get_by_role_and_label(egui::Role::Switch, "Auto-fix");
    }
}

#[test]
fn detail_opens_review_fold_by_default_when_review_rows_exist() {
    let mut with_finding = opened_card();
    with_finding.review = Some(CardReview {
        count: "1 finding · 3 of 3 met".into(),
        summary: "Existing critical issue".into(),
        rows: vec![FoldRow {
            id: "f1".into(),
            kind: "finding".into(),
            mark: RowMark::Crit,
            title: "Missing null check · limits.rs:25".into(),
            part: "review f1".into(),
            owner: FoldOwner {
                kind: "plain".into(),
                said: "Already there".into(),
                ..FoldOwner::default()
            },
            ..FoldRow::default()
        }],
        ..CardReview::default()
    });
    let shown = detail_of(with_finding, 520.0);
    shown.get_by_role_and_label(egui::Role::Label, "Missing null check · limits.rs:25");

    let mut without_finding = opened_card();
    without_finding.review = Some(CardReview {
        count: "3 of 3 met".into(),
        summary: "All criteria met".into(),
        ..CardReview::default()
    });
    let collapsed = detail_of(without_finding, 520.0);
    assert!(
        collapsed.query_by_label("All criteria met").is_none(),
        "Review starts collapsed when review.rows is empty"
    );
}

#[test]
fn an_opened_finding_draws_its_fallback_under_its_fix_with_what_it_leaves_open() {
    let with_fallback = |fallback: &str| {
        open_row(
            "finding",
            serde_json::json!({
                "kind": "finding",
                "problem": "The upload loop retries forever on 504.",
                "place": {"text": "src/upload.rs:42", "url": ""},
                "fix": {"words": "The fix", "text": "Stop after five tries.", "fallback": fallback,
                    "stays": "the empty cap is still accepted", "key": "k", "part": "p"},
            }),
        )
    };
    let draw = |fallback: &str| {
        let (prw, _, _) = FakePrw::with(
            vec![],
            Ok(world_with(card_with_rows(vec![with_fallback(fallback)]))),
        );
        let mut harness = harness("finding-fallback.json", prw);
        harness.get_by_label("Retry upload on timeout").click();
        harness.run_steps(3);
        harness
    };
    let drawn = draw("Log it and go on.");
    assert!(drawn.query_by_label("Stop after five tries.").is_some());
    assert!(
        drawn
            .query_by_label(
                "fallback, which leaves open the empty cap is still accepted: Log it and go on."
            )
            .is_some(),
        "the fallback stands under the fix"
    );
    assert!(draw("")
        .query_by_label_contains("fallback, which leaves open")
        .is_none());
}

#[test]
fn detail_does_not_repeat_the_ready_fold_state_in_the_head() {
    let mut not_ready = opened_card();
    not_ready.tip = None;
    not_ready.fact = Some(prw_window::myprs::Fact {
        ready: Some("not".into()),
        left: Some(4),
        ..prw_window::myprs::Fact::default()
    });
    if let Some(fold) = not_ready.fold.as_mut() {
        fold.line.state = "not".into();
        fold.line.left = Some(4);
    }
    let drawn = detail_of(not_ready, 520.0);
    assert!(
        drawn
            .query_by_label("Not ready · 4 left before merge")
            .is_none(),
        "head must not repeat the Not ready fold state"
    );
    assert!(
        drawn.query_by_label("Not ready").is_some(),
        "Not ready fold head stays"
    );

    let mut review = opened_card();
    review.tip = None;
    review.fact = Some(prw_window::myprs::Fact {
        ready: Some("review".into()),
        say: "waiting for approval".into(),
        ..prw_window::myprs::Fact::default()
    });
    if let Some(fold) = review.fold.as_mut() {
        fold.line.state = "review".into();
        fold.line.say = "waiting for approval".into();
    }
    let drawn = detail_of(review, 520.0);
    assert!(
        drawn
            .query_by_label("Ready for review · waiting for approval")
            .is_none(),
        "head must not repeat the Ready for review fold state"
    );
    assert!(
        drawn.query_by_label("Ready for review").is_some(),
        "Ready for review fold head stays"
    );
}

#[test]
fn detail_owner_column_never_uses_lowercase_you() {
    let world = serde_json::from_str::<MyPrs>(WORLD).expect("valid my-prs world");
    for card in &world.band.cards {
        if let Some(fold) = &card.fold {
            for row in &fold.rows {
                assert_ne!(row.owner.said, "you", "row {} has lowercase you", row.title);
                assert_ne!(row.owner.name, "you", "row {} has lowercase you", row.title);
            }
        }
    }
}

#[test]
fn fold_opens_parses_as_typed_enum_without_json_fallback() {
    let row: FoldRow = serde_json::from_value(serde_json::json!({
        "id": "f1",
        "kind": "finding",
        "mark": "act",
        "title": "Bug",
        "body": true,
        "opens": {
            "kind": "finding",
            "id": "f1",
            "problem": "Broken",
            "mark": {"choices": [{"value": "", "label": "Open"}], "label": "Open", "value": ""}
        }
    }))
    .unwrap();
    assert!(matches!(
        row.opens.as_ref(),
        Some(prw_window::myprs::FoldOpens::Finding(f)) if f.problem == "Broken" && f.mark.as_ref().is_some_and(|m| m.choices.len() == 1)
    ));
}

#[test]
fn spring_picked_row_with_edge_shows_only_the_edge_and_plain_row_keeps_bar() {
    fn collect_rects(shapes: &[egui::Shape], out: &mut Vec<egui::epaint::RectShape>) {
        for s in shapes {
            match s {
                egui::Shape::Rect(r) => out.push(r.clone()),
                egui::Shape::Vec(v) => collect_rects(v, out),
                _ => {}
            }
        }
    }

    fn render_list(p: &'static theme::Palette, state: State) -> Vec<egui::epaint::RectShape> {
        let mut harness = prw_ui::kit_harness::builder(p, crate::common::setup)
            .with_size(egui::vec2(720.0, 240.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    List { state }.ui(ui);
                },
                state,
            );
        harness.run_steps(2);
        let mut rects = Vec::new();
        for clipped in &harness.output().shapes {
            collect_rects(std::slice::from_ref(&clipped.shape), &mut rects);
        }
        rects
    }

    let p = prw_ui::themes::Scheme::ALL
        .iter()
        .find(|s| s.id == "spring")
        .expect("spring theme")
        .palette;
    let amber_edge = p.mark(theme::Tone::Amber.colour(p));

    let mut amber_world = calm_world("Needs your call");
    amber_world.band.cards[0].colour = CardColour::Amber;
    let amber_key = amber_world.band.cards[0].key.clone();
    let mut state = State::new();
    state.my_prs = Some(amber_world);
    state.selected = Some(amber_key);
    let rects = render_list(p, state);

    let row_bg = rects
        .iter()
        .find(|r| r.fill == p.selected && r.rect.width() > 100.0)
        .expect("selected row background");
    let has_brand_bar = rects
        .iter()
        .any(|r| r.fill == p.brand && (r.rect.width() - theme::PICKED_BAR).abs() < 0.5);
    assert!(
        !has_brand_bar,
        "Spring picked amber row must not paint brand bar"
    );
    let edge = rects
        .iter()
        .find(|r| r.fill == amber_edge && (r.rect.width() - theme::CARD_EDGE).abs() < 0.5)
        .expect("amber edge rect");
    assert_eq!(
        edge.rect.min.x, row_bg.rect.min.x,
        "amber edge starts at row left"
    );

    let calm = calm_world("All green");
    let calm_key = calm.band.cards[0].key.clone();
    let mut state = State::new();
    state.my_prs = Some(calm);
    state.selected = Some(calm_key);
    let rects = render_list(p, state);

    let has_brand_bar = rects
        .iter()
        .any(|r| r.fill == p.brand && (r.rect.width() - theme::PICKED_BAR).abs() < 0.5);
    assert!(
        has_brand_bar,
        "Spring picked row without edge keeps brand bar"
    );
}

#[test]
fn a_running_reviews_long_step_stays_inside_the_narrow_detail() {
    let (prw, _, _, _) = FakePrw::recording(vec![], Ok(running_world()));
    let card = {
        let mut harness = harness("running-review-narrow.json", prw);
        harness.run_steps(3);
        let shown = harness.state().state.my_prs.clone().expect("my PRs");
        shown.band.cards[0].clone()
    };
    let width = 380.0;
    let harness = detail_of(card, width);
    let step = harness
        .get_by_label("a private review: its findings show on My PRs")
        .rect();
    let edge = width - f32::from(prw_ui::theme::PANE_PAD);
    assert!(step.right() <= edge, "{step:?} passes {edge}");
    let name = harness.get_by_label("Next check").rect().center().y;
    let dot = harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, egui::Shape::Circle(dot)
            if (dot.center.y - name).abs() <= 1.0)
    });
    assert!(dot, "a step's dot stands in the middle of its first line");
}

#[test]
fn the_reviewers_fold_says_its_name_once() {
    let mut harness = detail_of(stacked_card(), 470.0);
    harness
        .get_by_role_and_label(egui::Role::Button, "Reviewers")
        .click();
    harness.run_steps(2);
    let said = harness.query_all_by_label("Reviewers").count();
    assert_eq!(said, 1, "the head says it, the body does not");
}

#[test]
fn switching_prs_keeps_detail_scroll_position_separate() {
    let tall_card = |key: &str, number: u64, title: &str| {
        let mut card = calm_card(title);
        card.key = key.into();
        card.number = prw_types::PrNumber::new(number);
        card.fold = Some(CardFold {
            line: FoldLine {
                state: "not".into(),
                left: Some(25),
                checks: false,
                ..Default::default()
            },
            rows: (0..25)
                .map(|i| {
                    pressable_row(
                        &format!("row-{i}"),
                        &format!("{key} check item {i}"),
                        "pr-push",
                        "Push",
                    )
                })
                .collect(),
            green: String::new(),
            heads: Vec::new(),
            soft: None,
        });
        card
    };
    let mut data = MyPrs::default();
    data.band.count = 2;
    data.band
        .cards
        .push(tall_card("org/repo#101", 101, "First PR title"));
    data.band
        .cards
        .push(tall_card("org/repo#102", 102, "Second PR title"));

    let mut state = State::new();
    state.my_prs = Some(data);
    state.selected = Some("org/repo#101".into());
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(egui::vec2(460.0, 220.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    Detail {
                        state,
                        view: MainView::MyPrs,
                    }
                    .ui(ui);
                },
                state,
            );
    harness.run_steps(3);
    let top_y = harness.get_by_label("First PR title").rect().top();

    harness.hover_at(egui::pos2(230.0, 110.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -300.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run_steps(4);
    let scrolled_y = harness.get_by_label("First PR title").rect().top();
    assert!(
        scrolled_y < top_y - 40.0,
        "PR A should scroll down: before={top_y}, after={scrolled_y}"
    );

    harness.state_mut().selected = Some("org/repo#102".into());
    harness.run_steps(4);
    let second_y = harness.get_by_label("Second PR title").rect().top();
    assert!(
        (second_y - top_y).abs() <= 1.0,
        "PR B must start at top without inheriting PR A scroll: second={second_y}, top={top_y}"
    );
}
