// The My tickets pane in the new window: the answer of `/api/tickets` read into groups, rows and subtasks; the pane's
// reads (the kept list, Jira once, then Jira each minute, and Refresh); a failed read that keeps the last rows; the folds
// and a story's subtasks; and the pane closed, and left out of the View menu, while Jira is signed out. Drawn headless
// by egui_kittest with a `prw` that answers the reads it is given in turn; nothing opens a window.
use eframe::egui;
use egui_kittest::{kittest::Queryable, Harness};
use prw_ui::theme;
use prw_window::accounts::{Access, Accounts};
use prw_window::addrepo::SeenRepo;
use prw_window::app::App;
use prw_window::myprs::{MyPrs, Piece};
use prw_window::pane::Pane;
use prw_window::prw::{CardAction, Prw};
use prw_window::state::{SidebarView, State};
use prw_window::ticketlist::TicketsState;
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::welcome::Welcome;
use prw_window::window::Window;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

const WORLD: &str = include_str!("worlds/my-tickets.json");
const WAITING_WORLD: &str = include_str!("worlds/my-tickets-waiting.json");
const STARTED_WORLD: &str = include_str!("worlds/my-tickets-started.json");

type Answer = Result<Tickets, String>;

fn world() -> Tickets {
    Tickets::parse(WORLD).expect("valid my-tickets world fixture")
}

/// Tickets with work started: a ticket at Build with its plan and Stop, and a story that works its subtask API-182.
fn started_world() -> Tickets {
    Tickets::parse(STARTED_WORLD).expect("valid my-tickets-started world fixture")
}

/// The same tickets with two rows that wait for you, standing in the band above the first sprint.
fn waiting_world() -> Tickets {
    Tickets::parse(WAITING_WORLD).expect("valid my-tickets-waiting world fixture")
}

fn fresh(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mytickets");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    let _ = std::fs::remove_file(&file);
    file
}

/// A `prw` that answers each read of the tickets with the next answer it was given (the last one again when they run
/// out) and keeps the kinds of read it was asked for. My PRs answers with Jira signed in or out; the rest never answers.
struct Jira {
    signed_in: bool,
    answers: Mutex<VecDeque<Answer>>,
    last: Mutex<Answer>,
    reads: Arc<Mutex<Vec<TicketsRead>>>,
    /// The presses sent to `prw`, each answered at once.
    actions: Arc<Mutex<Vec<CardAction>>>,
}

impl Jira {
    fn new(signed_in: bool, answers: Vec<Answer>) -> (Self, Arc<Mutex<Vec<TicketsRead>>>) {
        let reads = Arc::new(Mutex::new(Vec::new()));
        let fake = Jira {
            signed_in,
            answers: Mutex::new(answers.into()),
            last: Mutex::new(Ok(world())),
            reads: reads.clone(),
            actions: Arc::default(),
        };
        (fake, reads)
    }
}

impl Prw for Jira {
    fn tickets(&self, read: TicketsRead) -> Receiver<Answer> {
        self.reads.lock().unwrap().push(read);
        let mut last = self.last.lock().unwrap();
        if let Some(next) = self.answers.lock().unwrap().pop_front() {
            *last = next;
        }
        let (send, receive) = mpsc::channel();
        let _ = send.send(last.clone());
        receive
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok(MyPrs {
            jira_signed_in: self.signed_in,
            ..MyPrs::default()
        }));
        receive
    }

    fn check_now(&self) -> Receiver<String> {
        mpsc::channel().1
    }

    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        self.actions.lock().unwrap().push(action);
        let (send, receive) = mpsc::channel();
        let _ = send.send(Ok("done".into()));
        receive
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        mpsc::channel().1
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn sign_in(&self) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        mpsc::channel().1
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        mpsc::channel().1
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        mpsc::channel().1
    }
}

type Reads = Arc<Mutex<Vec<TicketsRead>>>;
type Actions = Arc<Mutex<Vec<CardAction>>>;

fn reads_of(reads: &Reads) -> Vec<TicketsRead> {
    reads.lock().unwrap().clone()
}

fn window_at(layout: PathBuf, prw: Jira) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .with_context_setup(Window::setup)
        .with_accessibility_check(true)
        .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    harness
}

/// The window with Jira signed in and the My tickets pane shown, and what its `prw` was asked.
fn tickets_window(name: &str, answers: Vec<Answer>) -> (Harness<'static, App>, Reads) {
    let (prw, reads) = Jira::new(true, answers);
    let mut harness = window_at(fresh(name), prw);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    (harness, reads)
}

/// The window on the started world, and what its `prw` was asked to read and to press.
fn started_window(name: &str) -> (Harness<'static, App>, Reads, Actions) {
    started_window_with(name, vec![Ok(started_world())])
}

/// The same window, its `prw` answering each read with the next of `answers`.
fn started_window_with(
    name: &str,
    answers: Vec<Answer>,
) -> (Harness<'static, App>, Reads, Actions) {
    let (prw, reads) = Jira::new(true, answers);
    let actions = prw.actions.clone();
    let mut harness = window_at(fresh(name), prw);
    harness.state_mut().focus_pane(Pane::Tickets);
    harness.run_steps(10);
    (harness, reads, actions)
}

fn shows_tickets(harness: &Harness<'static, App>) -> bool {
    harness
        .state()
        .tree
        .tiles
        .find_pane(&Pane::Tickets)
        .is_some()
}

#[test]
fn the_world_parses_into_groups_rows_and_subtasks() {
    let tickets = world();
    assert!(tickets.login);
    assert_eq!(tickets.count, 6);
    assert_eq!(tickets.last_read, "as of 14:41");
    let shape: Vec<(&str, bool, bool)> = tickets
        .groups
        .iter()
        .map(|group| (group.title.as_str(), group.fold, group.open))
        .collect();
    assert_eq!(
        shape,
        [
            ("Sprint 24", false, false),
            ("In Progress", true, true),
            ("To Do", true, false),
            ("Sprint 25", true, false),
            ("Backlog", true, false),
        ]
    );
    assert_eq!(tickets.groups[0].note, "ends Wed 14 Oct · 5");

    let rows = &tickets.groups[1].rows;
    let story = &rows[0];
    let subtasks: Vec<&str> = story.subtasks.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(subtasks, ["API-32", "API-33"]);

    let you = story.now.as_ref().expect("the story has an owner line");
    assert_eq!(
        (you.tone.as_str(), you.label.as_str(), you.text.as_str()),
        ("you", "You:", "API-32: answer the plan's question")
    );
    let stage = story.stage.as_ref().expect("the story has a step line");
    assert_eq!(
        (stage.text.as_str(), stage.reminded.as_str()),
        ("Plan · yours", "reminded 17:05")
    );
    assert!(story.subtasks[1].now.is_none(), "a null owner line is none");
    assert!(rows[1].comment.is_some());
    assert!(rows[2].theirs && !rows[1].theirs);
    assert_eq!(
        tickets.groups[3].rows[0].later,
        "Sprint 25 has not begun: Plan takes it when it starts"
    );
}

#[test]
fn a_ticket_is_placed_in_its_group_and_its_story() {
    let tickets = world();
    let place = |key: &str| {
        tickets
            .place_of(key)
            .map(|place| (place.group, place.story))
    };
    assert_eq!(
        place("API-33"),
        Some(("status:24:in-progress", Some("API-31")))
    );
    assert_eq!(place("API-31"), Some(("status:24:in-progress", None)));
    assert_eq!(place("WEB-20"), Some(("backlog", None)));
    assert_eq!(place("NOPE-1"), None);
}

#[test]
fn a_signed_out_answer_gives_no_group_and_its_note() {
    let body = r#"{"login": false, "note": "Connect Jira to see your tickets.", "waiting": 3,
        "groups": [{"id": "x", "title": "T", "rows": [{"key": "API-1"}]}]}"#;
    let tickets = Tickets::parse(body).unwrap();
    assert!(!tickets.login);
    assert!(tickets.groups.is_empty(), "signed out: no group");
    assert_eq!(tickets.waiting, 0, "signed out: nothing waits");
    assert_eq!(tickets.note, "Connect Jira to see your tickets.");
}

#[test]
fn the_waiting_world_parses_its_band_and_count() {
    let tickets = waiting_world();
    assert_eq!(tickets.waiting, 2);
    let band = &tickets.groups[0];
    assert_eq!(
        (band.id.as_str(), band.title.as_str(), band.fold),
        ("waiting", "Waiting for you", false)
    );
    let keys: Vec<&str> = band.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["API-31", "API-40"]);
    assert_eq!(world().waiting, 0, "an answer with no count says none wait");
}

#[test]
fn the_band_stands_above_the_first_sprint_with_its_rows() {
    let (harness, _) = tickets_window("band.json", vec![Ok(waiting_world())]);
    let band = harness.get_by_label("Waiting for you").rect().min.y;
    let sprint = harness.get_by_label("Sprint 24").rect().min.y;
    assert!(band < sprint, "the band is above Sprint 24");
    harness.get_by_label("Cache the price list");
}

#[test]
fn the_tab_shows_how_many_rows_wait() {
    let (harness, _) = tickets_window("badge.json", vec![Ok(waiting_world())]);
    harness.get_by_label("My tickets 2");
}

#[test]
fn no_row_waiting_gives_no_badge() {
    let (harness, _) = tickets_window("no-badge.json", vec![]);
    assert!(harness.query_by_label("My tickets 2").is_none());
    assert!(
        harness.query_by_label("Waiting for you").is_none(),
        "no band either"
    );
}

#[test]
fn the_pane_reads_the_kept_list_then_jira_once() {
    let (harness, reads) = tickets_window("reads.json", vec![]);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened],
        "the kept list, then Jira once after the first answer, and no other"
    );
    harness.get_by_label("Rotate the keys of the upload client");
}

#[test]
fn nothing_is_read_while_the_pane_is_closed() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut harness = window_at(fresh("closed.json"), prw);
    harness.run_steps(10);
    assert!(!shows_tickets(&harness));
    assert!(reads_of(&reads).is_empty(), "no pane, no read");
}

#[test]
fn refresh_my_tickets_reads_jira_now_once() {
    let (mut harness, reads) = tickets_window("refresh.json", vec![]);
    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened, TicketsRead::Now],
        "one Now read for one press"
    );
}

#[test]
fn a_failed_read_keeps_the_last_rows_and_says_why() {
    let (harness, reads) = tickets_window(
        "failed.json",
        vec![Ok(world()), Err("prw serve answered HTTP 500".into())],
    );
    assert_eq!(reads_of(&reads).len(), 2, "the kept list, then Jira");
    harness.get_by_label_contains("prw serve answered HTTP 500");
    harness.get_by_label("Rotate the keys of the upload client");
}

#[test]
fn a_fold_press_opens_it_and_a_new_answer_keeps_it() {
    let (mut harness, _) = tickets_window("fold.json", vec![]);
    assert!(
        harness.query_by_label("Rename the cart events").is_none(),
        "Backlog starts closed"
    );
    harness.get_by_label("Backlog").click();
    harness.run_steps(3);
    harness.get_by_label("Rename the cart events");

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    harness.get_by_label("Rename the cart events");

    harness.get_by_label("In Progress").click();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Rotate the keys of the upload client")
            .is_none(),
        "a press closes a fold that started open"
    );
}

#[test]
fn a_story_click_shows_its_subtasks() {
    let (mut harness, _) = tickets_window("story.json", vec![]);
    assert!(harness
        .query_by_label("Keep the old keys for one release")
        .is_none());
    harness
        .get_by_label("Rotate the keys of the upload client")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Keep the old keys for one release");
    harness.get_by_label("Drop the old keys");

    harness
        .get_by_label("Rotate the keys of the upload client")
        .click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Drop the old keys").is_none(),
        "a second click closes it"
    );
}

#[test]
fn a_signed_out_answer_closes_the_pane_and_the_view_menu_leaves_it_out() {
    let layout = fresh("signed-out.json");
    let (first, _) = Jira::new(true, vec![]);
    let mut opened = window_at(layout.clone(), first);
    opened.state_mut().focus_pane(Pane::Tickets);
    opened.run_steps(4);
    assert!(shows_tickets(&opened), "the first run showed the pane");
    drop(opened);

    let (second, _) = Jira::new(false, vec![]);
    let mut harness = window_at(layout, second);
    harness.run_steps(4);
    assert!(
        !shows_tickets(&harness),
        "the kept layout held the pane, and Jira is signed out"
    );
    harness.get_by_label("View").click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Show My tickets").is_none(),
        "signed out: the View menu does not list it"
    );

    let (third, _) = Jira::new(true, vec![]);
    let mut signed_in = window_at(fresh("signed-in.json"), third);
    signed_in.run_steps(4);
    signed_in.get_by_label("View").click();
    signed_in.run_steps(3);
    signed_in.get_by_label("Show My tickets");
}

#[test]
fn the_sidebar_lists_the_tickets_of_the_last_read() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut harness = window_at(fresh("sidebar.json"), prw);
    harness.state_mut().state.sidebar = SidebarView::MyTickets;
    harness.run_steps(8);
    assert_eq!(
        reads_of(&reads).first(),
        Some(&TicketsRead::Kept),
        "the sidebar view asks for the list too"
    );
    harness.get_by_label("API-31 Rotate the keys of the upload client");
    harness.get_by_label("API-33 Drop the old keys");
}

/// Reads whatever `state` has due at `now`, then takes the answer a moment later.
fn tick(state: &mut TicketsState, prw: &Jira, now: f64) {
    state.read_when_due(prw, now);
    state.poll(prw, now + 0.1);
}

#[test]
fn the_list_is_read_again_every_minute() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut state = TicketsState::new();
    for now in [0.0, 1.0, 30.0] {
        tick(&mut state, &prw, now);
    }
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened],
        "the kept list, then Jira once; nothing for the next half minute"
    );
    tick(&mut state, &prw, 62.0);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Opened, TicketsRead::Opened],
        "a minute after the last answer, Jira again"
    );
}

#[test]
fn a_failed_first_read_is_asked_again_after_a_minute() {
    let answers = vec![Err("prw serve is not running".into()), Ok(world())];
    let (prw, reads) = Jira::new(true, answers);
    let mut state = TicketsState::new();
    tick(&mut state, &prw, 0.0);
    assert!(state.answer.is_none());
    assert_eq!(state.failed.as_deref(), Some("prw serve is not running"));
    tick(&mut state, &prw, 30.0);
    assert_eq!(reads_of(&reads).len(), 1, "not before the minute is up");
    tick(&mut state, &prw, 61.0);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Kept],
        "the list is still missing: the kept list is asked again"
    );
    assert!(state.answer.is_some() && state.failed.is_none());
}

#[test]
fn a_refresh_during_a_read_waits_for_it_and_then_reads_jira_now() {
    let (prw, reads) = Jira::new(true, vec![]);
    let mut state = TicketsState::new();
    state.read_when_due(&prw, 0.0);
    state.read(&prw, TicketsRead::Now);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept],
        "a read is in flight: the press waits"
    );
    state.poll(&prw, 0.1);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Now],
        "the press is read as soon as the first answer is in"
    );
}

fn signed_out() -> Tickets {
    let body = r#"{"login": false, "note": "Connect Jira to see your tickets.", "groups": []}"#;
    Tickets::parse(body).unwrap()
}

#[test]
fn signing_in_after_a_signed_out_answer_reads_the_list_again() {
    let (prw, reads) = Jira::new(true, vec![Ok(signed_out()), Ok(world())]);
    let mut state = State::new();
    for now in [0.0, 100.0, 200.0] {
        tick(&mut state.tickets, &prw, now);
    }
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept],
        "signed out: the answer stands and nothing is read"
    );
    assert!(!state.tickets.answer.as_ref().unwrap().login);

    assert!(state.set_jira_signed_in(true), "the sign-in is a change");
    tick(&mut state.tickets, &prw, 201.0);
    assert_eq!(
        reads_of(&reads),
        [TicketsRead::Kept, TicketsRead::Kept],
        "the answer of when Jira was signed out is read again at once"
    );
    assert!(state.tickets.answer.as_ref().unwrap().login);
}

#[test]
fn signing_in_again_looks_at_jira_at_once_after_the_kept_list() {
    let answers = vec![Ok(world()), Ok(signed_out()), Ok(world())];
    let (prw, reads) = Jira::new(true, answers);
    let mut state = State::new();
    state.set_jira_signed_in(true);
    tick(&mut state.tickets, &prw, 0.0);
    tick(&mut state.tickets, &prw, 1.0);
    assert!(
        !state.tickets.answer.as_ref().unwrap().login,
        "Jira's own answer was signed out"
    );

    state.set_jira_signed_in(false);
    assert!(state.set_jira_signed_in(true), "the sign-in is a change");
    tick(&mut state.tickets, &prw, 2.0);
    tick(&mut state.tickets, &prw, 3.0);
    assert_eq!(
        reads_of(&reads),
        [
            TicketsRead::Kept,
            TicketsRead::Opened,
            TicketsRead::Kept,
            TicketsRead::Opened
        ],
        "the kept list, then Jira at once, not a minute later"
    );
}

#[test]
fn a_sign_in_that_changes_nothing_keeps_the_answer() {
    let (prw, reads) = Jira::new(true, vec![Ok(signed_out())]);
    let mut state = State::new();
    state.set_jira_signed_in(true);
    tick(&mut state.tickets, &prw, 0.0);
    assert!(!state.set_jira_signed_in(true), "already signed in");
    tick(&mut state.tickets, &prw, 1.0);
    assert_eq!(reads_of(&reads), [TicketsRead::Kept], "no change, no read");
}

/// The world as an answer that does not list the story API-31 and its subtasks yet.
fn without_the_story() -> Tickets {
    let mut answer = world();
    answer.groups[1].rows.remove(0);
    answer
}

#[test]
fn a_pick_the_answer_lacks_is_shown_when_a_later_answer_lists_it() {
    let answers = vec![
        Ok(without_the_story()),
        Ok(without_the_story()),
        Ok(world()),
    ];
    let (mut harness, _) = tickets_window("late-pick.json", answers);
    harness.state_mut().state.tickets.show_row("API-33".into());
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Drop the old keys").is_none(),
        "the answer in hand does not list API-33"
    );

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert!(harness.state().state.tickets.opened.contains("API-31"));
    harness.get_by_label("Drop the old keys");
}

#[test]
fn a_pick_the_answer_lacks_is_dropped_when_another_row_is_clicked() {
    // Passes without the fix too: it guards the fix, which keeps a pick for a later answer, from showing it then.
    let answers = vec![
        Ok(without_the_story()),
        Ok(without_the_story()),
        Ok(world()),
    ];
    let (mut harness, _) = tickets_window("dropped-pick.json", answers);
    harness.state_mut().state.tickets.show_row("API-33".into());
    harness.run_steps(3);
    harness.get_by_label("Cache the price list").click();
    harness.run_steps(3);

    harness.get_by_label("Refresh My tickets").click();
    harness.run_steps(4);
    assert!(harness.state().state.tickets.opened.is_empty());
    assert!(harness.query_by_label("Drop the old keys").is_none());
}

const BUILD_STEPS: &str = "Ticket steps: 2 of 5 done";

#[test]
fn a_started_ticket_parses_its_work_card_and_stop() {
    let tickets = started_world();
    let rows = &tickets.groups[0].rows;
    let ticket = &rows[0];
    let work = ticket.work.as_ref().expect("a started ticket has its bar");
    let parts: Vec<(&str, &str)> = work
        .parts
        .iter()
        .map(|part| (part.name.as_str(), part.state.as_str()))
        .collect();
    assert_eq!(
        parts,
        [
            ("Read", "done"),
            ("Plan", "done"),
            ("Build", "run"),
            ("Test", ""),
            ("PR", "")
        ]
    );
    let card = ticket.card.as_ref().expect("it has its plan");
    assert_eq!(card.criteria.len(), 2);
    assert!(
        card.criteria[0]
            .pieces
            .iter()
            .any(|piece| matches!(piece, Piece::Code { text } if text == "a-b.v1")),
        "a backticked name arrives as a code piece"
    );
    let ask = ticket.stop_ask.as_ref().expect("Stop asks first");
    assert!(ticket.stop);
    assert_eq!(ask.title, "Stop the session on API-191?");
    assert_eq!(
        ask.sub,
        "Its session ends. Its branch, worktree and plan stay."
    );
    assert!(ticket.opens(), "a started ticket opens");
    assert_eq!(ticket.version_in(&tickets.versions), "1.4");

    let story = &rows[1];
    assert_eq!(
        story.work.as_ref().map(|work| work.key.as_str()),
        Some("API-182")
    );
    assert!(story.stop && story.card.is_none());
    assert_eq!(
        story.version_in(&tickets.versions),
        "0.0",
        "a story keeps no step"
    );
    assert!(
        !story.subtasks[0].opens(),
        "a subtask with no work does not open"
    );
    assert!(
        world().groups[1].rows[1].card.is_none(),
        "an old answer has no card"
    );
}

#[test]
fn a_started_ticket_opens_to_its_steps_plan_and_stop() {
    let (mut harness, _, _) = started_window("started-open.json");
    assert!(
        harness.query_by_label(BUILD_STEPS).is_none(),
        "closed: no bar"
    );
    harness.get_by_label("Cancel the order state").click();
    harness.run_steps(3);
    harness.get_by_label(BUILD_STEPS);
    harness.get_by_label("A event with ce_type a-b.v1 adds it");
    harness.get_by_label("A voided order is flagged");
    harness.get_by_role_and_label(egui::Role::Link, "Stop");

    harness.get_by_label("Cancel the order state").click();
    harness.run_steps(3);
    assert!(
        harness.query_by_label(BUILD_STEPS).is_none(),
        "a second click closes it"
    );
    assert!(harness
        .query_by_role_and_label(egui::Role::Link, "Stop")
        .is_none());
}

#[test]
fn stop_asks_first_and_sends_once() {
    let (mut harness, reads, actions) = started_window("started-stop.json");
    harness.get_by_label("Cancel the order state").click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness.get_by_label("Stop the session on API-191?");
    harness.get_by_label("Its session ends. Its branch, worktree and plan stay.");
    assert!(
        actions.lock().unwrap().is_empty(),
        "nothing is sent before the answer"
    );

    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness
        .query_by_label("Stop the session on API-191?")
        .is_none());
    assert!(actions.lock().unwrap().is_empty(), "Cancel sends nothing");

    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(4);
    assert_eq!(
        *actions.lock().unwrap(),
        [CardAction::StopTicket {
            key: "API-191".into(),
            version: "1.4".into()
        }],
        "once, with the ticket's step version"
    );
    assert_eq!(
        reads_of(&reads).last(),
        Some(&TicketsRead::Kept),
        "the kept list is read again after the answer"
    );
}

/// The started world after Stop: API-191 has no session, so no bar and no Stop, but `prw` keeps its plan (Stop keeps the
/// branch, the worktree and the plan).
fn stopped_world() -> Tickets {
    let mut tickets = started_world();
    let ticket = &mut tickets.groups[0].rows[0];
    ticket.work = None;
    ticket.stop = false;
    ticket.stop_ask = None;
    assert!(ticket.card.is_some(), "the plan stays");
    tickets
}

#[test]
fn a_stopped_ticket_keeps_no_card_open_and_nothing_to_close() {
    // The kept list, Jira once, then the kept list read again after Stop.
    let answers = vec![
        Ok(started_world()),
        Ok(started_world()),
        Ok(stopped_world()),
    ];
    let (mut harness, _, actions) = started_window_with("started-stopped.json", answers);
    harness.get_by_label("Cancel the order state").click();
    harness.run_steps(3);
    harness.get_by_label(BUILD_STEPS);
    harness
        .get_by_role_and_label(egui::Role::Link, "Stop")
        .click();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::Role::Button, "Stop")
        .click();
    harness.run_steps(6);
    assert_eq!(actions.lock().unwrap().len(), 1, "Stop was sent");

    assert!(
        harness.query_by_label(BUILD_STEPS).is_none(),
        "no session: no bar"
    );
    assert!(
        harness
            .query_by_label("A event with ce_type a-b.v1 adds it")
            .is_none(),
        "the ticket is not started: its plan is not drawn under it"
    );
    assert!(harness.query_by_label("Plan").is_none());
    assert!(
        !harness.state().state.tickets.opened.contains("API-191"),
        "a row that no longer opens holds nothing open"
    );
}

#[test]
fn a_started_story_shows_the_bar_of_its_worked_subtask_above_its_subtasks() {
    let (mut harness, _, _) = started_window("started-story.json");
    assert!(harness
        .query_by_label("Show the gift flag on the page")
        .is_none());
    harness.get_by_label("Cancel the order").click();
    harness.run_steps(3);
    let bar = harness.get_by_label(BUILD_STEPS).rect();
    harness.get_by_label("API-182");
    let first = harness
        .get_by_label("Keep the gift flag in the order")
        .rect();
    let second = harness
        .get_by_label("Show the gift flag on the page")
        .rect();
    assert!(
        bar.max.y <= first.min.y && bar.max.y <= second.min.y,
        "the bar stands above the subtasks"
    );
}

#[test]
fn the_step_line_hides_while_the_row_is_open() {
    let (mut harness, _, _) = started_window("started-step-line.json");
    let high = |harness: &Harness<'static, App>| {
        harness
            .get_by_label("Cancel the order state")
            .rect()
            .height()
    };
    let closed = high(&harness);
    assert_eq!(
        closed,
        theme::ROW * 3.0,
        "first line, owner line, step line"
    );
    harness.get_by_label("Cancel the order state").click();
    harness.run_steps(3);
    assert_eq!(
        high(&harness),
        theme::ROW * 2.0,
        "the bar under the row says the step: its line goes"
    );
    harness.get_by_label("Cancel the order state").click();
    harness.run_steps(3);
    assert_eq!(
        high(&harness),
        closed,
        "closed again, the step line is back"
    );
}
