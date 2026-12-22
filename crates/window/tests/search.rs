use crate::common::answered;
use crate::common::painted::{painted, Painted};
use eframe::egui::{self, accesskit::Role, Event, Key, Modifiers, Rect, Vec2};
use egui_kittest::{kittest::Queryable, Harness};
use prw_window::app::App;
#[cfg(feature = "plus")]
use prw_window::folds::Folds;
use prw_window::keys::{DoubleShift, KeyTable, Keys};
use prw_window::myprs::{Band, Card, MyPrs};
use prw_window::pane::Pane;
use prw_window::prw::Prw;
use prw_window::search::{Findable, Found, FoundKind, Scope, Search, Sources};
use prw_window::settings::Section;
use prw_window::ticketlist::TicketsState;
use prw_window::tickets::{TicketGroup, TicketLine, TicketRow, Tickets, TicketsRead};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

fn card(repo: &str, number: u64, title: &str) -> Card {
    Card {
        key: format!("{repo}#{number}"),
        repo: repo.into(),
        number: prw_types::PrNumber::new(number),
        title: title.into(),
        ..Card::default()
    }
}

fn cards() -> Vec<Card> {
    vec![
        card("api", 412, "Retry upload on timeout"),
        card("web", 88, "Fix the header on small screens"),
    ]
}

fn row(key: &str, title: &str, subtasks: Vec<TicketRow>) -> TicketRow {
    TicketRow {
        key: key.into(),
        title: title.into(),
        url: format!("https://jira.example/browse/{key}"),
        subtasks,
        ..TicketRow::default()
    }
}

fn tickets_answer() -> Tickets {
    let story = row(
        "API-31",
        "Rotate the client keys",
        vec![row("API-32", "Keep the old keys for one release", vec![])],
    );
    Tickets {
        login: true,
        groups: vec![TicketGroup {
            rows: vec![story, row("WEB-7", "Redo the login page", vec![])],
            ..TicketGroup::default()
        }],
        ..Tickets::default()
    }
}

fn tickets() -> Vec<TicketLine> {
    tickets_answer().lines()
}

fn found(findable: &Findable, query: &str, scope: Scope) -> Vec<(FoundKind, Vec<String>)> {
    findable
        .find(query, scope)
        .into_iter()
        .map(|(kind, group)| {
            (
                kind,
                group.iter().map(|one| one.name().to_string()).collect(),
            )
        })
        .collect()
}

fn everything(jira_signed_in: bool) -> Findable {
    let frame = prw_window::framelayout::FrameLayout::default();
    let tabs = prw_window::keys::TabNames::of(&frame, jira_signed_in);
    Findable::of(
        &KeyTable::defaults(),
        &tabs,
        &cards(),
        &tickets(),
        jira_signed_in,
    )
}

#[test]
fn a_setting_is_found_by_a_word_of_its_label() {
    let findable = everything(false);
    assert_eq!(found(&findable, "cred", Scope::All), []);
    assert_eq!(
        found(&findable, "sign", Scope::Settings),
        vec![(
            FoundKind::Settings,
            vec!["Accounts".to_string(), "AI provider".to_string()]
        )]
    );
    for query in ["Claude", "CLAUDE", "Antigravity"] {
        assert_eq!(
            found(&findable, query, Scope::Settings),
            vec![(FoundKind::Settings, vec!["AI provider".to_string()])],
            "{query}"
        );
        let all = findable.find(query, Scope::Settings);
        assert_eq!(all[0].1, vec![&Found::Setting(Section::Claude)], "{query}");
    }
    assert_eq!(
        found(&findable, "short", Scope::Settings),
        vec![(FoundKind::Settings, vec!["Shortcuts".to_string()])]
    );
    let short = findable.find("short", Scope::Settings);
    assert_eq!(short[0].1, vec![&Found::Setting(Section::Shortcuts)]);
}

#[test]
fn a_pr_is_found_by_its_number_and_by_a_word_of_its_title() {
    let findable = everything(false);
    let upload = vec![(
        FoundKind::Prs,
        vec!["#412 Retry upload on timeout".to_string()],
    )];
    for query in ["#412", "412", "upload", "retry timeout"] {
        assert_eq!(found(&findable, query, Scope::All), upload, "{query}");
    }
    let by_repo = found(&findable, "web", Scope::All);
    assert_eq!(
        by_repo,
        vec![(
            FoundKind::Prs,
            vec!["#88 Fix the header on small screens".to_string()]
        )],
        "the repo's name is a word of the PR too"
    );
}

#[test]
fn every_typed_word_must_be_in_the_row() {
    let findable = everything(true);
    #[cfg(feature = "plus")]
    assert_eq!(
        found(&findable, "show tickets", Scope::All),
        vec![(FoundKind::Actions, vec!["Show My tickets".to_string()])]
    );
    assert_eq!(found(&findable, "tool upload", Scope::All), []);
}

#[test]
fn palette_actions_match_shortcuts_labels() {
    let frame = prw_window::framelayout::FrameLayout::default();
    let tabs = prw_window::keys::TabNames::of(&frame, true);
    let table = KeyTable::defaults();
    let findable = Findable::of(&table, &tabs, &[], &[], true);
    let actions: Vec<String> = findable
        .find("", Scope::All)
        .into_iter()
        .find(|(kind, _)| *kind == FoundKind::Actions)
        .map(|(_, rows)| rows.into_iter().map(|r| r.name().to_string()).collect())
        .unwrap_or_default();
    for act in table
        .acts()
        .filter(|act| !act.opens_search())
        .chain(std::iter::once(prw_window::keys::Act::Ask))
    {
        assert!(
            actions.contains(&act.label(&tabs)),
            "palette missing {}",
            act.label(&tabs)
        );
    }
}

#[test]
fn no_ticket_shows_while_jira_is_signed_out() {
    let signed_out = everything(false);
    assert!(
        found(&signed_out, "API-31", Scope::All).is_empty(),
        "signed out: no ticket"
    );
    assert!(
        found(&signed_out, "", Scope::All)
            .iter()
            .all(|(kind, _)| *kind != FoundKind::Tickets),
        "signed out: no Tickets group, whatever is typed"
    );
    let signed_in = everything(true);
    assert_eq!(
        found(&signed_in, "API-31", Scope::All),
        vec![(
            FoundKind::Tickets,
            vec!["API-31 Rotate the client keys".to_string()]
        )]
    );
}

#[test]
fn the_groups_come_in_the_order_actions_settings_prs_tickets() {
    let kinds: Vec<FoundKind> = everything(true)
        .find("", Scope::All)
        .into_iter()
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(
        kinds,
        [
            FoundKind::Actions,
            FoundKind::Settings,
            FoundKind::Prs,
            FoundKind::Tickets
        ]
    );
}

#[test]
fn search_prs_and_tickets_finds_no_action_or_setting() {
    let findable = everything(true);
    let kinds: Vec<FoundKind> = findable
        .find("", Scope::Work)
        .into_iter()
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(kinds, [FoundKind::Prs, FoundKind::Tickets]);
    let hits = found(&findable, "keys", Scope::Work);
    assert!(!hits.is_empty(), "a ticket about keys is found");
    assert!(
        hits.iter()
            .all(|(kind, _)| matches!(kind, FoundKind::Tickets)),
        "the Keys setting is not in this search, a ticket about keys is"
    );
}

#[test]
fn the_popup_does_not_list_the_actions_that_open_it() {
    let findable = everything(false);
    assert_eq!(found(&findable, "search", Scope::All), []);
    assert_eq!(found(&findable, "find in this pane", Scope::All), []);
    assert_eq!(
        found(&findable, "check now", Scope::All),
        vec![(FoundKind::Actions, vec!["Check now".to_string()])],
        "the other actions are listed"
    );
}

#[test]
fn the_popup_lists_ask() {
    assert_eq!(
        found(&everything(false), "ask", Scope::All),
        vec![(FoundKind::Actions, vec!["Ask".to_string()])]
    );
}

#[test]
fn find_in_pane_takes_the_focused_panes_kind() {
    assert_eq!(Scope::of_pane(Some(Pane::List)), Scope::Prs);
    assert_eq!(Scope::of_pane(Some(Pane::Detail)), Scope::Prs);
    assert_eq!(Scope::of_pane(Some(Pane::Settings)), Scope::Settings);
    assert_eq!(Scope::of_pane(Some(Pane::Welcome)), Scope::All);
    assert_eq!(Scope::of_pane(Some(Pane::Sidebar)), Scope::All);
    assert_eq!(Scope::of_pane(None), Scope::All);
}

fn tap(shift: &mut DoubleShift, down: f64, up: f64) -> bool {
    assert!(!shift.frame(down, true, false), "a press is not a double");
    shift.frame(up, false, false)
}

#[test]
fn a_double_shift_opens_it_and_a_single_shift_does_not() {
    let mut shift = DoubleShift::default();
    assert!(!tap(&mut shift, 0.0, 0.05), "one tap is not a double");
    assert!(tap(&mut shift, 0.2, 0.25), "two taps 0.2 s apart are");

    let mut slow = DoubleShift::default();
    assert!(!tap(&mut slow, 0.0, 0.05));
    assert!(!tap(&mut slow, 1.0, 1.05), "taps 1 s apart are not");

    let mut third = DoubleShift::default();
    assert!(!tap(&mut third, 0.0, 0.05));
    assert!(tap(&mut third, 0.1, 0.15));
    assert!(!tap(&mut third, 0.2, 0.25), "a double is used up");
}

#[test]
fn shift_with_another_key_is_no_double_shift() {
    let mut typed = DoubleShift::default();
    assert!(!tap(&mut typed, 0.0, 0.05));
    assert!(!typed.frame(0.1, true, false));
    assert!(!typed.frame(0.12, true, true), "a key while Shift is down");
    assert!(!typed.frame(0.15, false, false), "that tap does not count");

    let mut between = DoubleShift::default();
    assert!(!tap(&mut between, 0.0, 0.05));
    assert!(!between.frame(0.1, false, true), "a key between the taps");
    assert!(
        !tap(&mut between, 0.2, 0.25),
        "the first tap was forgotten, this is a first"
    );
}

fn frame(
    ctx: &egui::Context,
    shift: &mut DoubleShift,
    time: f64,
    down: bool,
    events: Vec<Event>,
) -> bool {
    let held = Modifiers {
        shift: down,
        ..Modifiers::NONE
    };
    let mut all = vec![Event::ModifiersChanged(held)];
    all.extend(events);
    let raw = egui::RawInput {
        time: Some(time),
        events: all,
        ..egui::RawInput::default()
    };
    let mut doubled = false;
    let mut output = ctx.run_pass(raw, |ctx| doubled = Keys::double_shift(ctx, shift));
    output.textures_delta.clear();
    doubled
}

fn press_of_the_mouse() -> Event {
    Event::PointerButton {
        pos: egui::pos2(10.0, 10.0),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::SHIFT,
    }
}

fn move_of_the_wheel() -> Event {
    Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(1.0, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::SHIFT,
    }
}

fn shift_tap(
    ctx: &egui::Context,
    shift: &mut DoubleShift,
    down: f64,
    up: f64,
    during: Vec<Event>,
) -> bool {
    assert!(
        !frame(ctx, shift, down, true, during),
        "a press is not a double"
    );
    frame(ctx, shift, up, false, vec![])
}

#[test]
fn shift_with_the_mouse_or_the_wheel_is_no_double_shift() {
    for other_input in [press_of_the_mouse, move_of_the_wheel] {
        let ctx = egui::Context::default();
        let mut clicked = DoubleShift::default();
        assert!(!shift_tap(&ctx, &mut clicked, 0.0, 0.05, vec![]));
        assert!(
            !shift_tap(&ctx, &mut clicked, 0.2, 0.25, vec![other_input()]),
            "a Shift held for a click or a wheel move is no tap"
        );

        let mut between = DoubleShift::default();
        assert!(!shift_tap(&ctx, &mut between, 0.3, 0.35, vec![]));
        assert!(!frame(&ctx, &mut between, 0.4, false, vec![other_input()]));
        assert!(
            !shift_tap(&ctx, &mut between, 0.5, 0.55, vec![]),
            "the first tap was forgotten, this is a first"
        );
    }
}

#[test]
fn two_plain_shift_taps_through_the_frames_are_a_double_shift() {
    let ctx = egui::Context::default();
    let mut shift = DoubleShift::default();
    assert!(!shift_tap(&ctx, &mut shift, 0.0, 0.05, vec![]));
    assert!(shift_tap(&ctx, &mut shift, 0.2, 0.25, vec![]));
}

#[test]
fn the_tickets_answer_reads_as_its_lines() {
    let body = r#"{"login": true, "groups": [
        {"id": "s1", "rows": [
            {"key": "API-1", "title": "A story", "url": "https://j/browse/API-1", "subtasks": [
                {"key": "API-2", "title": "A subtask", "url": "https://j/browse/API-2"},
                {"key": "API-3", "title": null, "url": null}]},
            {"key": "WEB-1", "title": "Another", "url": "https://j/browse/WEB-1"}]},
        {"id": "s2", "rows": [
            {"key": "API-2", "title": "A subtask again", "url": "https://j/browse/API-2"}]}]}"#;
    let lines = Tickets::parse(body).unwrap().lines();
    let keys: Vec<&str> = lines.iter().map(|line| line.key.as_str()).collect();
    assert_eq!(
        keys,
        ["API-1", "API-2", "API-3", "WEB-1"],
        "stories, their subtasks, each key once, in the answer's order"
    );
    assert_eq!(lines[1].title, "A subtask", "the first of a key is kept");
    assert_eq!(lines[1].url, "https://j/browse/API-2");
    assert_eq!(lines[2].title, "", "a null reads as empty");
}

#[test]
fn a_signed_out_tickets_answer_gives_no_line() {
    let body =
        r#"{"login": false, "groups": [{"rows": [{"key": "API-1", "title": "A", "url": "u"}]}]}"#;
    assert_eq!(Tickets::parse(body).unwrap().lines(), []);
    assert!(Tickets::parse("<html>").is_err());
}

#[test]
fn a_failed_tickets_answer_is_an_error_with_its_why() {
    let body = r#"{"ok": false, "message": "database is locked"}"#;
    let why = Tickets::parse(body).unwrap_err().to_string();
    assert!(why.contains("database is locked"), "the why is kept: {why}");
    let kept = r#"{"ok": true, "login": true, "groups": [{"rows": [{"key": "API-1"}]}]}"#;
    assert_eq!(
        Tickets::parse(kept).unwrap().lines().len(),
        1,
        "ok: true reads"
    );
}

type Held = Arc<Mutex<Option<mpsc::Sender<Result<Tickets, String>>>>>;

struct Searching {
    jira: bool,
    cards: Arc<Mutex<Vec<Card>>>,
    held: Option<Held>,
    tickets_fail: Option<&'static str>,
    checks: Arc<AtomicUsize>,
    ticket_reads: Arc<AtomicUsize>,
}

impl Prw for Searching {
    fn check_now(&self) -> Receiver<Result<String, String>> {
        self.checks.fetch_add(1, Ordering::SeqCst);
        answered(Ok("Checked".into()))
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        answered(Ok(MyPrs {
            band: Band {
                cards: self.cards.lock().unwrap().clone(),
                ..Band::default()
            },
            jira_signed_in: self.jira,
            ..MyPrs::default()
        }))
    }

    fn tickets(&self, _read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        self.ticket_reads.fetch_add(1, Ordering::SeqCst);
        if let Some(held) = &self.held {
            let (send, receive) = mpsc::channel();
            *held.lock().unwrap() = Some(send);
            return receive;
        }
        answered(match self.tickets_fail {
            Some(why) => Err(why.into()),
            None => Ok(tickets_answer()),
        })
    }
}

struct World {
    harness: Harness<'static, App>,
    cards: Arc<Mutex<Vec<Card>>>,
    checks: Arc<AtomicUsize>,
    #[cfg_attr(not(feature = "plus"), allow(dead_code))]
    ticket_reads: Arc<AtomicUsize>,
    #[cfg_attr(not(feature = "plus"), allow(dead_code))]
    held: Held,
}

impl World {
    fn open_popup(&mut self) {
        self.harness
            .key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::P);
        self.harness.run_steps(3);
    }

    fn type_in_the_field(&mut self, words: &str) {
        self.harness.get_by_role(Role::TextInput).type_text(words);
        self.harness.run_steps(3);
    }

    fn press(&mut self, key: Key) {
        self.harness.key_press(key);
        self.harness.run_steps(3);
    }

    fn add_cards(&mut self, cards: impl IntoIterator<Item = Card>) {
        let mut kept = self.cards.lock().unwrap();
        kept.extend(cards);
        let app = self.harness.state_mut();
        let data = app.state.my_prs.as_mut().expect("My PRs was read in");
        data.band.cards.clone_from(&kept);
        drop(kept);
        app.state.read_at = app.state.read_at.map(|at| at + 10.0);
        self.harness.run_steps(3);
    }

    fn search_again(&mut self, words: &str) {
        let search = self.harness.state_mut().state.search.as_mut();
        search.expect("the popup is open").query = words.into();
        self.harness.run_steps(3);
    }

    fn popup(&self) -> Rect {
        self.harness
            .ctx
            .memory(|memory| memory.area_rect(egui::Id::unique("prw-search")))
            .expect("the popup is drawn")
    }

    fn drawn_hits(&self, words: &str) -> Vec<Painted> {
        let popup = self.popup();
        painted(&self.harness)
            .into_iter()
            .filter(|text| text.words.starts_with('#') && text.words.contains(words))
            .filter(|text| popup.x_range().contains(text.rect.center().x))
            .collect()
    }

    fn hits_in_view(&self, words: &str) -> Vec<Painted> {
        let mut hits = self.drawn_hits(words);
        hits.retain(|hit| hit.clip.contains_rect(hit.rect));
        hits
    }

    fn popup_is_open(&self) -> bool {
        self.harness.state().state.search.is_some()
    }

    fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }

    #[cfg(feature = "plus")]
    fn ticket_reads(&self) -> usize {
        self.ticket_reads.load(Ordering::SeqCst)
    }

    #[cfg(feature = "plus")]
    fn answer_tickets(&mut self) {
        let send = self.held.lock().unwrap().take().expect("a read is waiting");
        send.send(Ok(tickets_answer())).unwrap();
        self.harness.run_steps(3);
    }
}

const WIDE: Vec2 = Vec2::new(1400.0, 900.0);
const LEAST: Vec2 = Vec2::new(800.0, 500.0);

fn window(name: &str, jira: bool) -> World {
    window_reading(name, jira, None)
}

fn window_reading(name: &str, jira: bool, tickets_fail: Option<&'static str>) -> World {
    built(name, WIDE, jira, tickets_fail, false)
}

#[cfg(feature = "plus")]
fn window_holding_the_tickets(name: &str) -> World {
    built(name, WIDE, true, None, true)
}

fn window_of(name: &str, size: Vec2) -> World {
    built(name, size, false, None, false)
}

fn batch(count: u64) -> impl Iterator<Item = Card> {
    (1..=count).map(|n| card("api", 600 + n, &format!("Batch item {n}")))
}

fn built(
    name: &str,
    size: Vec2,
    jira: bool,
    tickets_fail: Option<&'static str>,
    hold: bool,
) -> World {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("search");
    std::fs::create_dir_all(&dir).unwrap();
    let layout = dir.join(name);
    let _ = std::fs::remove_file(&layout);
    let checks = Arc::new(AtomicUsize::new(0));
    let ticket_reads = Arc::new(AtomicUsize::new(0));
    let held: Held = Arc::default();
    let cards = Arc::new(Mutex::new(cards()));
    let prw = Searching {
        jira,
        cards: Arc::clone(&cards),
        held: hold.then(|| Arc::clone(&held)),
        tickets_fail,
        checks: Arc::clone(&checks),
        ticket_reads: Arc::clone(&ticket_reads),
    };
    let mut harness =
        prw_ui::kit_harness::builder(&prw_ui::theme::SPRING_NIGHT, crate::common::setup)
            .with_size(size)
            .with_accessibility_check(true)
            .build_eframe(|_cc| App::new(layout, Box::new(prw)));
    harness.run_steps(3);
    World {
        harness,
        cards,
        checks,
        ticket_reads,
        held,
    }
}

#[test]
fn cmd_shift_p_opens_the_popup() {
    let mut world = window("open.json", false);
    assert!(!world.popup_is_open());
    world.open_popup();
    assert!(world.popup_is_open());
    assert_eq!(
        world.harness.state().state.search.as_ref().unwrap().scope,
        Scope::All
    );
    world.press(Key::Escape);
    assert!(!world.popup_is_open(), "Escape closes it");
}

#[test]
fn cmd_shift_f_and_cmd_f_open_it_on_their_scopes() {
    let mut world = window("scopes.json", true);
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    world.harness.run_steps(3);
    let scope = |world: &World| world.harness.state().state.search.as_ref().map(|s| s.scope);
    assert_eq!(scope(&world), Some(Scope::Work));
    world.press(Key::Escape);
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::F);
    world.harness.run_steps(3);
    assert_eq!(
        scope(&world),
        Some(Scope::All),
        "no pane was clicked: Find looks through everything"
    );
}

#[test]
fn enter_on_an_action_runs_it_once() {
    let mut world = window("action.json", false);
    world.open_popup();
    world.type_in_the_field("check now");
    world.press(Key::Enter);
    assert_eq!(world.checks(), 1, "Check now asked of prw once");
    assert!(!world.popup_is_open(), "the popup closes with the pick");
}

#[cfg(feature = "plus")]
#[test]
fn enter_on_a_pr_opens_it_in_detail() {
    let mut world = window("pr.json", false);
    world.harness.state_mut().close_pane(Pane::Detail);
    world.harness.run_steps(2);
    world.open_popup();
    world.type_in_the_field("#412");
    world.press(Key::Enter);
    let app = world.harness.state();
    assert_eq!(app.state.selected.as_deref(), Some("api#412"));
    assert!(app.on_screen(Pane::Detail), "the detail pane is back");
    assert!(!world.popup_is_open());
}

#[cfg(feature = "plus")]
#[test]
fn enter_on_a_pr_while_pr_reviews_is_open_shows_it_on_my_prs() {
    let mut world = window("pr-from-reviews.json", false);
    world.harness.state_mut().focus_pane(Pane::Reviews);
    world.harness.run_steps(2);
    world.open_popup();
    world.type_in_the_field("#412");
    world.press(Key::Enter);
    let app = world.harness.state();
    assert_eq!(app.state.selected.as_deref(), Some("api#412"));
    assert!(app.on_screen(Pane::List), "Detail draws my PR on My PRs");
    assert!(app.on_screen(Pane::Detail));
}

#[test]
fn enter_on_a_setting_opens_settings_on_it() {
    let mut world = window("setting.json", false);
    world.open_popup();
    world.type_in_the_field("claude");
    world.press(Key::Enter);
    let app = world.harness.state();
    assert_eq!(app.state.settings.section, Section::Claude);
    assert!(app.on_screen(Pane::Settings));
}

#[test]
fn the_arrows_move_the_pick_and_a_click_gives_it() {
    let mut world = window("arrows.json", false);
    world.open_popup();
    world.type_in_the_field("show");
    let picked = |world: &World| world.harness.state().state.search.as_ref().unwrap().picked;
    assert_eq!(picked(&world), 0);
    world.press(Key::ArrowDown);
    world.press(Key::ArrowDown);
    assert_eq!(picked(&world), 2);
    world.press(Key::ArrowUp);
    assert_eq!(picked(&world), 1);
    let fourth = prw_window::keys::TabNames::of(&world.harness.state().frame, false)
        .name(4)
        .map_or_else(
            || "Show view or tool 4".to_string(),
            |name| format!("Show {name}"),
        );
    let suffix = fourth.strip_prefix("Show ").unwrap_or(&fourth);
    world.type_in_the_field(&format!(" {suffix}"));
    assert_eq!(picked(&world), 0, "a new word starts at the first find");
    world.harness.get_by_label(&fourth).click();
    world.harness.run_steps(3);
    assert!(!world.popup_is_open(), "a click gives its find too");
}

#[cfg(feature = "plus")]
#[test]
fn a_ticket_picked_shows_its_row_in_my_tickets() {
    let mut world = window("ticket.json", true);
    world.open_popup();
    world.type_in_the_field("API-32");
    world.press(Key::Enter);
    let app = world.harness.state();
    assert!(app.on_screen(Pane::Tickets), "the My tickets pane is shown");
    assert_eq!(app.state.tickets.picked.as_deref(), Some("API-32"));
    assert!(
        app.state.folds.open(&Folds::ticket("API-31"), false),
        "a subtask is shown in its story, which opens"
    );
    let opened_a_page = world
        .harness
        .output()
        .platform_output
        .commands
        .iter()
        .any(|command| matches!(command, egui::OutputCommand::OpenUrl(_)));
    assert!(!opened_a_page, "Jira is not opened: the row is shown here");
}

#[cfg(feature = "plus")]
#[test]
fn opening_search_with_tickets_loaded_makes_no_read() {
    let mut out = window("signed-out.json", false);
    out.open_popup();
    out.type_in_the_field("api");
    assert_eq!(out.ticket_reads(), 0, "signed out: no read");
    assert!(
        out.harness.query_by_label_contains("API-31").is_none(),
        "signed out: no ticket row"
    );

    let mut world = window("signed-in.json", true);
    let before = world.ticket_reads();
    world.open_popup();
    world.type_in_the_field("api");
    world.harness.run_steps(5);
    assert_eq!(
        world.ticket_reads(),
        before,
        "uses the window's loaded tickets with no extra read"
    );
    world.harness.get_by_label("API-31 Rotate the client keys");
    world.press(Key::Escape);
    world.open_popup();
    world.harness.run_steps(5);
    assert_eq!(
        world.ticket_reads(),
        before,
        "opening again still makes no extra read"
    );
}

#[cfg(feature = "plus")]
#[test]
fn opening_search_while_a_tickets_read_flies_waits_for_it_with_no_extra_read() {
    let mut world = window_holding_the_tickets("tickets-in-flight.json");
    let before = world.ticket_reads();
    world.open_popup();
    world.type_in_the_field("API-31");
    world.harness.run_steps(5);
    assert_eq!(
        world.ticket_reads(),
        before,
        "waits for the in-flight read instead of starting another"
    );
    world.answer_tickets();
    world.harness.get_by_label("API-31 Rotate the client keys");
}

#[test]
fn opening_search_with_no_tickets_loaded_or_reading_starts_one_read() {
    let ticket_reads = Arc::new(AtomicUsize::new(0));
    let held: Held = Arc::default();
    let prw = Searching {
        jira: true,
        cards: Arc::default(),
        held: Some(Arc::clone(&held)),
        tickets_fail: None,
        checks: Arc::new(AtomicUsize::new(0)),
        ticket_reads: Arc::clone(&ticket_reads),
    };
    let table = KeyTable::default();
    let sources = Sources::new(
        &table,
        prw_window::keys::TabNames::default(),
        None,
        None,
        true,
    );
    let mut slot = Some(Search::new(Scope::All));
    let mut tickets = TicketsState::new();
    let ctx = egui::Context::default();
    prw_ui::theme::install(&ctx, &prw_ui::theme::SPRING_NIGHT);
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            Search::show(ui.ctx(), &mut slot, &sources, &mut tickets, &prw);
        });
        out.textures_delta.clear();
    }
    assert_eq!(
        ticket_reads.load(Ordering::SeqCst),
        1,
        "starts one read when nothing is loaded or reading"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_failed_tickets_read_says_why_in_the_popup() {
    let mut world = window_reading("failed.json", true, Some("database is locked"));
    world.open_popup();
    world.type_in_the_field("api");
    world.harness.run_steps(5);
    world
        .harness
        .get_by_label_contains("Tickets: database is locked");
}

fn scope_after_cmd_f(world: &mut World) -> Option<Scope> {
    world
        .harness
        .key_press_modifiers(Modifiers::COMMAND, Key::F);
    world.harness.run_steps(3);
    world.harness.state().state.search.as_ref().map(|s| s.scope)
}

#[cfg(feature = "plus")]
#[test]
fn a_click_on_a_row_makes_its_pane_the_one_find_looks_through() {
    let mut world = window("focus-row.json", false);
    world
        .harness
        .get_by_label("Retry upload on timeout")
        .click();
    world.harness.run_steps(3);
    assert_eq!(
        scope_after_cmd_f(&mut world),
        Some(Scope::Prs),
        "a click in My PRs, with no tab clicked"
    );
}

#[test]
fn a_click_in_a_pane_takes_the_focus_from_the_pane_focused_before() {
    let mut world = window("focus-pane.json", false);
    world.harness.state_mut().focus_pane(Pane::Detail);
    world.harness.state_mut().focus_pane(Pane::Logs);
    world.harness.run_steps(3);
    let app = world.harness.state();
    let inside = app.pane_rect(Pane::Detail).unwrap().center();
    world.harness.hover_at(inside);
    world.harness.run_steps(2);
    for pressed in [true, false] {
        world.harness.event(Event::PointerButton {
            pos: inside,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        world.harness.run_steps(2);
    }
    assert_eq!(
        scope_after_cmd_f(&mut world),
        Some(Scope::Prs),
        "Logs was focused; a click in the detail pane moves the focus there"
    );
}

#[cfg(feature = "plus")]
#[test]
fn a_pr_that_came_while_the_popup_is_open_is_found() {
    let mut world = window("pr-came.json", false);
    world.open_popup();
    world.type_in_the_field("late arrival");
    assert!(world.harness.query_by_label("#500 Late arrival").is_none());
    world.add_cards([card("api", 500, "Late arrival")]);
    assert!(
        world.harness.query_by_label("#500 Late arrival").is_some(),
        "the popup looks through the PR that came after it opened"
    );
}

#[cfg(feature = "plus")]
#[test]
fn tickets_that_came_after_the_popup_opened_are_found() {
    let mut world = window_holding_the_tickets("tickets-late.json");
    world.open_popup();
    world.type_in_the_field("API-31");
    assert!(
        world
            .harness
            .query_by_label("API-31 Rotate the client keys")
            .is_none(),
        "the tickets have not answered"
    );
    world.answer_tickets();
    world.harness.get_by_label("API-31 Rotate the client keys");
}

#[cfg(feature = "plus")]
#[test]
fn the_tickets_follow_the_jira_sign_in_while_the_popup_is_open() {
    let mut world = window("jira-in-out.json", true);
    world.open_popup();
    world.type_in_the_field("API-31");
    world.harness.get_by_label("API-31 Rotate the client keys");
    world.harness.state_mut().state.jira_signed_in = false;
    world.harness.run_steps(3);
    assert!(
        world
            .harness
            .query_by_label("API-31 Rotate the client keys")
            .is_none(),
        "signed out: no ticket row"
    );
    world.harness.state_mut().state.jira_signed_in = true;
    world.harness.run_steps(3);
    world.harness.get_by_label("API-31 Rotate the client keys");
}

#[test]
fn each_search_group_head_shows_its_match_count() {
    let mut world = window("group-count.json", false);
    world.add_cards(batch(30));
    world.open_popup();
    world.type_in_the_field("Batch item");
    world.harness.get_by_label("PRs · 30");
}

#[cfg(feature = "plus")]
#[test]
fn a_search_with_no_hit_names_the_places_it_looked_in() {
    let mut world = window("no-hit.json", true);
    world.open_popup();
    world.type_in_the_field("zzqq");
    world
        .harness
        .get_by_label("Nothing found in actions, settings, your PRs and your tickets.");

    let mut world = window("no-hit-signed-out.json", false);
    world.open_popup();
    world.type_in_the_field("zzqq");
    world
        .harness
        .get_by_label("Nothing found in actions, settings and your PRs.");
}

#[cfg(feature = "plus")]
#[test]
fn a_search_whose_tickets_read_failed_does_not_say_it_looked_there() {
    let mut world = window_reading("no-hit-failed.json", true, Some("Jira did not answer"));
    world.open_popup();
    world.type_in_the_field("zzqq");
    world.harness.run_steps(3);
    world
        .harness
        .get_by_label("Nothing found in actions, settings and your PRs.");
    world.harness.get_by_label("Tickets: Jira did not answer");
}

#[test]
fn a_search_before_your_prs_are_read_does_not_say_it_looked_there() {
    let words_of = |scope: Scope| {
        let prw = Searching {
            jira: false,
            cards: Arc::default(),
            held: None,
            tickets_fail: None,
            checks: Arc::default(),
            ticket_reads: Arc::default(),
        };
        let mut harness = egui_kittest::Harness::builder().build_ui(move |ui| {
            let table = KeyTable::default();
            let tabs = prw_window::keys::TabNames::default();
            let sources = Sources::new(&table, tabs, None, None, false);
            let mut search = Search::new(scope);
            search.query = "zzqq".into();
            let mut tickets = TicketsState::new();
            Search::show(ui.ctx(), &mut Some(search), &sources, &mut tickets, &prw);
        });
        harness.run_steps(3);
        harness
    };
    words_of(Scope::All).get_by_label("Nothing found in actions and settings.");
    words_of(Scope::Prs).get_by_label("Your PRs are not read yet.");
}

#[test]
fn every_hit_shows_while_the_window_has_room_for_it() {
    let mut world = window_of("room-six.json", Vec2::new(1100.0, 900.0));
    world.add_cards(batch(6));
    world.open_popup();
    world.type_in_the_field("zzqq");
    world.search_again("Batch item");
    assert_eq!(
        world.hits_in_view("Batch item").len(),
        6,
        "all six, also after a search that found nothing"
    );
}

#[test]
fn a_long_result_fills_the_window_and_stays_inside_it() {
    let size = Vec2::new(1100.0, 900.0);
    let mut world = window_of("room-sixty.json", size);
    world.add_cards(batch(60));
    world.open_popup();
    world.type_in_the_field("Batch item");
    let shown = world.hits_in_view("Batch item").len();
    assert!(shown >= 15, "{shown} of 60 show");
    let drawn = world.drawn_hits("Batch item").len();
    assert!(drawn <= shown + 3, "{drawn} are drawn for {shown} in view");
    let popup = world.popup();
    let under = size.y - popup.bottom();
    assert!(
        (under - popup.top()).abs() <= 1.0,
        "as much window under the popup as over it: {popup:?}"
    );
}

#[test]
fn a_long_result_stays_inside_the_smallest_window() {
    let mut world = window_of("room-least.json", LEAST);
    world.add_cards(batch(60));
    world.open_popup();
    world.type_in_the_field("Batch item");
    let popup = world.popup();
    assert!(popup.bottom() <= LEAST.y, "{popup:?}");
    let list = world.hits_in_view("Batch item")[0].clip.intersect(popup);
    assert!(
        list.height() >= prw_ui::theme::DIALOG_LIST,
        "the list keeps its least height: {list:?}"
    );
}

#[cfg(feature = "plus")]
#[test]
fn the_line_about_the_tickets_has_its_room_under_a_long_result() {
    let why = "the database is locked by another program that reads the same file. ".repeat(3);
    let why: &'static str = why.leak();
    for (name, fail, words) in [
        ("room-reading.json", None, "Reading your tickets…"),
        ("room-failed.json", Some(why), "Tickets: "),
    ] {
        let size = Vec2::new(800.0, 700.0);
        let mut world = built(name, size, true, fail, fail.is_none());
        world.add_cards(batch(60));
        world.open_popup();
        world.type_in_the_field("Batch item");
        let popup = world.popup();
        let line = painted(&world.harness)
            .into_iter()
            .find(|text| text.words.starts_with(words) && popup.contains_rect(text.rect))
            .unwrap_or_else(|| panic!("{words:?} is not in the popup"));
        assert!(line.clip.contains_rect(line.rect), "{words:?} is cut");
        assert!(
            size.y - popup.bottom() >= popup.top() - 1.0,
            "{words:?} pushes the popup down: {popup:?}"
        );
    }
}

#[test]
fn a_heading_stands_nearer_to_its_own_rows_than_to_the_group_above() {
    let mut world = window("group-gap.json", false);
    world.add_cards([card("api", 700, "Claude reads the diff")]);
    world.open_popup();
    world.type_in_the_field("claude");
    let popup = world.popup();
    let rect = |label: &str| {
        world
            .harness
            .query_all_by_label(label)
            .map(|node| node.rect())
            .find(|rect| popup.contains_rect(*rect))
            .unwrap_or_else(|| panic!("{label:?} is not in the popup"))
    };
    let heading = rect("PRs · 1");
    let row = rect("#700 Claude reads the diff");
    let over = heading.top() - rect("AI provider").bottom();
    let under = row.top() - heading.bottom();
    assert!(over >= 2.0 * under, "{over} over it, {under} under it");
    let foot = popup.bottom() - row.bottom() - f32::from(prw_ui::theme::DIALOG_PAD);
    assert!(foot < over, "no group gap after the last group: {foot}");
}

#[test]
fn a_long_repo_name_gives_way_to_the_title_and_the_hover_has_both() {
    let repo = "WAREHOUSE-MANAGEMENT-COMMUNICATION-PLATFORM-TEAMS";
    let title = "#700 Retry upload of large files";
    let mut world = window_of("long-repo.json", LEAST);
    world.add_cards([card(repo, 700, "Retry upload of large files")]);
    world.open_popup();
    world.type_in_the_field("upload");
    let popup = world.popup();
    let name = &world.hits_in_view("Retry upload of large files")[0];
    let row = world.harness.get_by_label(title).rect();
    assert!(
        !name.cut || name.rect.width() >= row.width() * 2.0 / 3.0,
        "{name:?}"
    );
    let note = painted(&world.harness)
        .into_iter()
        .find(|text| text.words == repo && popup.contains_rect(text.rect))
        .expect("the repo is at the right of its row");
    assert!(note.cut, "the repo ends in …: {note:?}");
    assert!(note.rect.left() > name.rect.right(), "{note:?} {name:?}");
    world.harness.hover_at(row.center());
    world.harness.run_steps(8);
    world.harness.get_by_label(&format!("{title}\n{repo}"));
}

#[test]
fn a_title_too_long_for_its_row_leaves_the_repo_a_third() {
    let repo = "warehouse-management-communication-teams";
    let title = "Retry upload of large files ".repeat(5);
    let mut world = window_of("long-both.json", LEAST);
    world.add_cards([
        card(repo, 700, title.trim()),
        card("api", 701, title.trim()),
    ]);
    world.open_popup();
    world.type_in_the_field("upload");
    let popup = world.popup();
    let hits = world.hits_in_view(title.trim());
    assert!(hits.iter().all(|hit| hit.cut), "{hits:?}");
    let note = |repo: &str| {
        painted(&world.harness)
            .into_iter()
            .find(|text| text.words == repo && popup.contains_rect(text.rect))
            .expect("the repo is at the right of its row")
    };
    let long = note(repo);
    let row = world.harness.get_by_label_contains("#700 Retry").rect();
    assert!(
        long.rect.width() >= row.width() * 0.3,
        "about a third of the row: {long:?} of {row:?}"
    );
    assert!(hits[1].rect.width() > hits[0].rect.width() + 100.0);
}

#[test]
fn a_row_with_all_its_words_has_no_hover() {
    let mut world = window("no-hover.json", false);
    world.open_popup();
    world.type_in_the_field("#412");
    let title = "#412 Retry upload on timeout";
    let row = world.harness.get_by_label(title).rect();
    world.harness.hover_at(row.center());
    world.harness.run_steps(8);
    assert_eq!(world.harness.query_all_by_label_contains(title).count(), 1);
}

#[test]
fn the_arrows_keep_the_picked_row_in_view_down_to_the_last() {
    let mut world = window_of("arrows-sixty.json", LEAST);
    world.add_cards(batch(60));
    world.open_popup();
    world.type_in_the_field("Batch item");
    let shows = |world: &World, words: &str| {
        let hits = world.hits_in_view(words);
        hits.iter().any(|hit| hit.words.ends_with(words))
    };
    for n in 2..=60 {
        world.press(Key::ArrowDown);
        assert!(shows(&world, &format!("Batch item {n}")), "down to {n}");
    }
    world.press(Key::ArrowDown);
    assert!(shows(&world, "Batch item 1"), "round to the first");
    world.press(Key::ArrowUp);
    assert!(shows(&world, "Batch item 60"), "round to the last");
}
