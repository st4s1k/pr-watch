use super::*;
use crate::world::{World, KEY, NOW};
use prw_core::macwait::{Macwait, Wait};
use prw_core::table::Who;
use prw_pr::debate::{Debate, ROUNDS};
use prw_pr::item::ItemEvent;
use prw_sessions::record::Change;
use prw_sessions::testhelp::TestSessions;
use prw_store::store;
use prw_types::clock;
use serde_json::{json, Value};

const HOLDER: &str = "fix-1";

fn with_findings(name: &str, ids: &[&str]) -> World {
    with_session(name, Kind::Fix, ids)
}

fn with_session(name: &str, kind: Kind, ids: &[&str]) -> World {
    let picture = prw_pr::picture::Picture {
        findings: ids.len().try_into().unwrap(),
        ..crate::world::picture()
    };
    let mut world = World::holding(name, Pr::Fixing, picture);
    for id in ids {
        world.found(id);
    }
    let session = Record {
        kind,
        pr: KEY.into(),
        ..Record::new(HOLDER.parse().unwrap())
    };
    Record::claim(&mut world.conn, &session, false).unwrap();
    world
}

fn thread_in(world: &World, ids: &[&str], state: &str) -> Result<Value, Error> {
    thread_at(world, NOW + 60, ids, state)
}

fn thread_at(world: &World, now: i64, ids: &[&str], state: &str) -> Result<Value, Error> {
    let (_, number) = KEY.split_once('#').unwrap();
    let findings: Vec<ListedFinding> = ids
        .iter()
        .map(|id| ListedFinding {
            id: (*id).into(),
            state: state.into(),
            ..ListedFinding::default()
        })
        .collect();
    let input = OwnThreadInput {
        key: KEY,
        number: PrNumber::new(number.parse::<u64>().unwrap()),
        ticket: Some("ORD-5"),
        branch: "",
        head: "",
        staged: false,
        why: "",
        state: Pr::Fixing,
        findings: &findings,
        comments: &[],
    };
    let marks = WaitMarks::live(&world.state_dir);
    let pass = ThreadPass::open(&world.conn, &world.state_dir, None, None, &marks)?;
    Ok(pass.for_pr(now, &input)?.json())
}

fn told_in(world: &World, ids: &[&str]) -> Value {
    thread_in(world, ids, "open").unwrap()["told"].clone()
}

fn told_f1(mut world: World) -> World {
    Tell::of(HOLDER, KEY)
        .heard(&mut world.conn, "f1", NOW)
        .unwrap();
    world
}

fn read_f1(world: World) -> World {
    keep::Keep::on(&world.conn)
        .note_put("read", &format!("{KEY}/f1"), &NOW.to_string())
        .unwrap();
    world
}

fn asking(mut world: World) -> World {
    let asks = Change {
        event: "approval",
        ..Change::default()
    };
    Record::change(&mut world.conn, &HOLDER.parse().unwrap(), &asks, NOW).unwrap();
    world
}

#[test]
fn a_card_says_one_of_five_states_of_its_session() {
    let state = |world: &World| thread_in(world, &["f1"], "open").unwrap()["tell"]["state"].clone();

    let mut nobody = World::holding("state-none", Pr::Fixing, crate::world::picture());
    nobody.found("f1");
    assert_eq!(state(&nobody), "off", "Auto-fix is off for a new PR");
    nobody.auto_fix();
    assert_eq!(state(&nobody), "none");

    let mut fix = with_findings("state-started", &["f1"]);
    fix.auto_fix();
    assert_eq!(state(&fix), "started");
    Tell::of(HOLDER, KEY).stop(&mut fix.conn).unwrap();
    assert_eq!(state(&fix), "stopped");

    let plan = with_session("state-telling", Kind::Plan, &["f1"]);
    plan.auto_fix();
    assert_eq!(state(&plan), "telling");
}

#[test]
fn a_card_says_that_its_session_is_stopped_with_auto_fix_off_too() {
    let mut world = with_findings("stopped-auto-off", &["f1"]);
    let tell = |world: &World| thread_in(world, &["f1"], "open").unwrap()["tell"].clone();
    assert_eq!(tell(&world)["stopped"], false);
    Tell::of(HOLDER, KEY).stop(&mut world.conn).unwrap();
    assert_eq!(tell(&world)["stopped"], true);
    assert_eq!(tell(&world)["state"], "off");
}

#[test]
fn a_message_to_a_session_is_told_or_held() {
    let message =
        |world: &World| thread_in(world, &["f1"], "open").unwrap()["tell"]["told"].clone();
    let untold = with_findings("message-none", &["f1"]);
    assert!(message(&untold).is_null());
    let told = told_f1(with_findings("message-told", &["f1"]));
    assert_eq!(message(&told)["status"], "told");
    let held = asking(told_f1(with_findings("message-held", &["f1"])));
    assert_eq!(message(&held)["status"], "held");
}

#[test]
fn an_open_item_has_one_of_seven_kinds_of_owner() {
    let kind = |world: &World, now: i64| {
        thread_at(world, now, &["f1"], "open").unwrap()["owners"]["f1"]["kind"].clone()
    };
    let soon = NOW + 60;
    let late = NOW + ANSWER + 60;

    let untold = with_findings("owner-waits", &["f1"]);
    assert_eq!(kind(&untold, soon), "waits");

    let told = told_f1(with_findings("owner-told", &["f1"]));
    assert_eq!(kind(&told, soon), "sent");
    assert_eq!(kind(&told, late), "stuck");

    let read = read_f1(told_f1(with_findings("owner-read", &["f1"])));
    assert_eq!(kind(&read, soon), "on it");
    assert_eq!(kind(&read, late), "idle");
    let wait = Wait::Build {
        of: Some("fix-2".into()),
        waiter: Some(HOLDER.into()),
    };
    let held = Macwait::new(&read.state_dir).begin("/work", wait);
    assert_eq!(kind(&read, late), "on it");
    drop(held);
    assert_eq!(kind(&read, late), "idle");

    let asks = asking(told_f1(with_findings("owner-asks", &["f1"])));
    assert_eq!(kind(&asks, soon), "approval");

    let yours = with_findings("owner-yours", &["f1"]);
    TestSessions::yours(&yours.folder, "ORD-5 void flag").unwrap();
    assert_eq!(kind(&yours, soon), "holds");
}

#[test]
fn told_names_each_open_item_the_session_heard_of_and_when() {
    let mut world = with_findings("thread-told", &["f1", "f2"]);
    assert_eq!(told_in(&world, &["f1", "f2"]), json!({}), "none told yet");
    Tell::of(HOLDER, KEY)
        .heard(&mut world.conn, "f1", NOW)
        .unwrap();
    assert_eq!(told_in(&world, &["f1", "f2"]), json!({"f1": stamp(NOW)}));
}

#[test]
fn a_session_no_longer_told_has_no_item_told() {
    let mut world = with_findings("thread-told-stopped", &["f1"]);
    let tell = Tell::of(HOLDER, KEY);
    tell.heard(&mut world.conn, "f1", NOW).unwrap();
    tell.stop(&mut world.conn).unwrap();
    assert_eq!(told_in(&world, &["f1"]), json!({}));
}

#[test]
fn a_finding_opened_again_since_the_telling_is_not_told() {
    let mut world = with_findings("thread-told-again", &["f1"]);
    Tell::of(HOLDER, KEY)
        .heard(&mut world.conn, "f1", NOW)
        .unwrap();
    for event in [ItemEvent::MarkDone, ItemEvent::Reopen] {
        PrItem::of(KEY, "f1")
            .advance(&mut world.ctx(NOW), event, Who::You, "")
            .unwrap();
    }
    assert_eq!(told_in(&world, &["f1"]), json!({}));
}

#[test]
fn a_card_with_no_session_and_no_open_work_has_an_empty_told() {
    let world = World::holding("thread-told-empty", Pr::Fixing, crate::world::picture());
    assert_eq!(told_in(&world, &[]), json!({}));
}

#[test]
fn on_it_clock_uses_later_of_read_and_session_start() {
    let db = std::env::temp_dir().join(format!("prw-thread-clock-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let conn = store::open(&db).unwrap();
    let read_early = clock::parse("2026-12-09T12:11:00Z").unwrap();
    let began = clock::parse("2026-12-09T15:24:00Z").unwrap();
    let now = clock::parse("2026-12-09T15:25:00Z").unwrap();

    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &read_early.to_string())
        .unwrap();

    let session = Record {
        began,
        since: began,
        ..Record::new("fix-shop-1".parse().unwrap())
    };
    let told = Told {
        is_waiting: false,
        session: &session,
        heard: Heard::one("f1", began),
        stopped: false,
    };
    let one = Open {
        id: "f1".into(),
        mark: "f1".into(),
        key: "f1".into(),
        comment: false,
    };

    let owner = Lines::owner(&conn, "shop#1", now, Some(&told), None, &one).json();
    assert_eq!(owner["kind"], "on it");
    assert_eq!(owner["since"], stamp(began));

    let read_late = clock::parse("2026-12-09T15:24:30Z").unwrap();
    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &read_late.to_string())
        .unwrap();
    let owner_late = Lines::owner(&conn, "shop#1", now, Some(&told), None, &one).json();
    assert_eq!(owner_late["kind"], "on it");
    assert_eq!(owner_late["since"], stamp(read_late));
    let _ = std::fs::remove_file(&db);
}

#[test]
fn owner_line_does_not_reuse_first_opening_read_for_reopened_finding() {
    let db = std::env::temp_dir().join(format!("prw-thread-reopen-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&db);
    let conn = store::open(&db).unwrap();
    let began = clock::parse("2026-12-09T15:24:00Z").unwrap();
    let now = clock::parse("2026-12-09T15:25:00Z").unwrap();

    keep::Keep::on(&conn)
        .note_put("read", "shop#1/f1", &began.to_string())
        .unwrap();

    let session = Record {
        began,
        since: began,
        ..Record::new("fix-shop-1".parse().unwrap())
    };
    let told = Told {
        is_waiting: false,
        session: &session,
        heard: Heard::one("f1", began),
        stopped: false,
    };
    let reopened = Open {
        id: "f1".into(),
        mark: "f1@2".into(),
        key: "f1".into(),
        comment: false,
    };

    let owner = Lines::owner(&conn, "shop#1", now, Some(&told), None, &reopened).json();
    assert_eq!(owner["kind"], "waits");
    let _ = std::fs::remove_file(&db);
}

#[test]
fn rebase_leftovers_at_the_own_head_are_offered_unless_staged_or_live_session() {
    use prw_core::git::{Files, MockGit};
    use prw_core::githost::MockGitHost;
    use prw_store::checkouts::{REBASE_STOPPED, UNSAVED};

    let root = std::env::temp_dir().join(format!("prw-thread-leftovers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let state_dir = StateDir::new(root.clone());
    let conn = store::open(&root.join("state.db")).unwrap();
    let pr_key: PrKey = "orders#167".parse().unwrap();
    let place = state_dir.pr_worktree(&pr_key);
    std::fs::create_dir_all(place.join(".git")).unwrap();

    let mut git = MockGit::new();
    git.expect_head()
        .returning(|_| Ok("0000111".parse().unwrap()));
    git.expect_files()
        .withf(|_, which| *which == Files::Changed)
        .returning(|_, _| Ok(vec!["src/a.rs".into()]));
    let branches = MockGitHost::new();
    let checkouts = Checkouts::new(&state_dir, &git, &branches);

    let why = format!("{REBASE_STOPPED}: {UNSAVED}");
    let card = OwnThreadInput {
        key: "orders#167",
        number: PrNumber::new(167),
        ticket: None,
        branch: "ORD-5",
        head: "0000111",
        staged: false,
        why: &why,
        state: Pr::YourCall,
        findings: &[],
        comments: &[],
    };
    let pass = Pass {
        marks: &WaitMarks::default(),
        live: Vec::new(),
        looked: Looked::default(),
    };
    let thread = Lines::thread(
        &conn,
        &state_dir,
        None,
        Some(&checkouts),
        1000,
        &pass,
        &card,
    )
    .unwrap()
    .json();
    assert_eq!(thread["tell"]["leftovers"], json!(["src/a.rs"]));

    let staged_card = OwnThreadInput {
        staged: true,
        ..card
    };
    let staged_thread = Lines::thread(
        &conn,
        &state_dir,
        None,
        Some(&checkouts),
        1000,
        &pass,
        &staged_card,
    )
    .unwrap()
    .json();
    assert!(staged_thread["tell"].is_null());

    let live_pass = Pass {
        marks: &WaitMarks::default(),
        live: vec![Record {
            folder: place.to_string_lossy().into_owned(),
            ..Record::new("fix-orders-167".parse().unwrap())
        }],
        looked: Looked::default(),
    };
    let live_thread = Lines::thread(
        &conn,
        &state_dir,
        None,
        Some(&checkouts),
        1000,
        &live_pass,
        &card,
    )
    .unwrap()
    .json();
    assert!(live_thread["tell"].is_null());

    let _ = std::fs::remove_dir_all(&root);
}

const TEN: &str = "2026-12-09T10:00:00Z";

fn answer(world: &mut World, why: &str) {
    let (state, job) = (world.item_state("f1"), world.job());
    let mut ctx = world.ctx(clock::parse(TEN).unwrap());
    let to_you = Debate::of(KEY)
        .answered(&mut ctx, "f1", &state, Who::Session(&job), &job)
        .unwrap();
    if to_you.is_none() {
        PrItem::of(KEY, "f1").set_said(ctx.conn, why).unwrap();
    }
}

#[test]
fn an_answered_finding_shows_the_answer_and_waits_until_the_review_read_it() {
    let mut world = with_findings("thread-answered", &["f1"]);
    answer(&mut world, "the head has it");

    let thread = thread_in(&world, &["f1"], "debating").unwrap();
    let words = json!([{"kind": "text", "text": "the head has it"}]);
    assert_eq!(
        thread["threads"]["f1"],
        json!([{"who": HOLDER, "at": TEN, "parts": words}])
    );
    assert_eq!(thread["waiting"], json!({"f1": {"since": TEN}}));

    Debate::of(KEY).read(&mut world.conn, "f1").unwrap();
    let thread = thread_in(&world, &["f1"], "debating").unwrap();
    assert_eq!(
        thread["threads"]["f1"],
        json!([{"who": HOLDER, "at": null, "parts": words}])
    );
    assert_eq!(thread["waiting"], json!({}));
}

#[test]
fn a_finding_gone_to_you_waits_for_nobodys_answer() {
    let mut world = with_findings("thread-gone-to-you", &["f1"]);
    for _ in 0..=ROUNDS {
        answer(&mut world, "still no");
    }
    assert_eq!(world.item_state("f1"), "your_call");
    let thread = thread_in(&world, &["f1"], "debating").unwrap();
    assert_eq!(thread["waiting"], json!({}));
    assert_eq!(thread["threads"], json!({}));
}

#[test]
fn a_failed_read_of_the_answers_is_an_error_and_not_nothing_waits() {
    let mut world = with_findings("thread-unread-answers", &["f1"]);
    answer(&mut world, "the head has it");
    world
        .conn
        .write(|tx| tx.exec("UPDATE items SET item = x'ff'", []))
        .unwrap();
    assert!(thread_in(&world, &["f1"], "debating").is_err());
}

#[test]
fn a_card_drawn_while_the_sessions_cannot_be_read_is_the_card_with_no_session_of_yours() {
    let mut world = World::holding("thread-unread", Pr::Fixing, crate::world::picture());
    world.found("f1");
    let drawn = |world: &World| {
        let findings = [ListedFinding {
            id: "f1".into(),
            state: "open".into(),
            ..ListedFinding::default()
        }];
        let card = OwnThreadInput {
            key: "orders#167",
            number: PrNumber::new(167),
            ticket: Some("ORD-5"),
            branch: "",
            head: "",
            staged: false,
            why: "",
            state: Pr::Fixing,
            findings: &findings,
            comments: &[],
        };
        let pass = Pass {
            marks: &WaitMarks::default(),
            live: Vec::new(),
            looked: Looked::default(),
        };
        Lines::thread(&world.conn, &world.state_dir, None, None, NOW, &pass, &card)
            .unwrap()
            .json()
            .to_string()
    };
    let alone = drawn(&world);
    TestSessions::yours(&world.folder, "ORD-5 by hand").unwrap();
    assert_ne!(drawn(&world), alone, "your session is on the card");

    TestSessions::damaged_running(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();

    assert_eq!(drawn(&world), alone);
}

#[test]
fn sending_f2_keeps_f1_told_and_stuck_on_its_own_clock() {
    let mut world = with_findings("thread-two-clocks", &["f1", "f2"]);
    let t1 = NOW;
    let t2 = NOW + 15 * 60;
    let tell = Tell::of(HOLDER, KEY);
    tell.heard(&mut world.conn, "f1", t1).unwrap();
    tell.also_heard(&mut world.conn, "f2", t2).unwrap();

    let at_t2 = thread_at(&world, t2, &["f1", "f2"], "open").unwrap();
    assert_eq!(at_t2["told"]["f1"], stamp(t1));
    assert_eq!(at_t2["told"]["f2"], stamp(t2));
    assert_eq!(at_t2["owners"]["f1"]["kind"], "sent");
    assert_eq!(at_t2["owners"]["f2"]["kind"], "sent");

    let at_21 = thread_at(&world, t1 + 21 * 60, &["f1", "f2"], "open").unwrap();
    assert_eq!(at_21["owners"]["f1"]["kind"], "stuck");
    assert_eq!(at_21["owners"]["f2"]["kind"], "sent");
}
