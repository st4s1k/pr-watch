use prw_core::log;
use prw_pr::call::REREAD_WHY;
use prw_pr::engine::STAGED_MESSAGE;
use prw_pr::picture::{Picture, Thread};
use prw_pr::pr::Pr;
use prw_sessions::record::Record;
use prw_sessions::testhelp::TestSessions;
use prw_store::testhelp::TestDb;

use crate::hand::Hand;
use crate::messageasks::ASK_SEEN;
use crate::world::{commented, picture, Mocks, World, KEY, NOW};

use super::*;

fn told(name: &str) -> World {
    let mut world = World::holding(name, Pr::Fixing, commented());
    world.found("f1");
    world
}

fn with_f2(name: &str) -> World {
    let mut world = told(name);
    world.found("f2");
    world
}

fn hand(world: &mut World, what: &str) {
    hand_for(world, what, None);
}

fn hand_for(world: &mut World, what: &str, finding: Option<&str>) {
    let state_dir = world.state_dir.clone();
    let sessions = prw_core::sessions::MockSessions::new();
    let pr: PrKey = KEY.parse().unwrap();
    Hand {
        state_dir: &state_dir,
        sessions: &sessions,
    }
    .change(&mut world.ctx(NOW), &pr, what, None, finding, "a terminal")
    .unwrap();
}

fn settled(
    world: &mut World,
    mocks: &Mocks,
    ids: &str,
    outcome: Outcome,
    why: &str,
    reply: Option<&str>,
    place: Place,
) -> Result<String, Failure> {
    settled_with(world, mocks, ids, (outcome, why), (reply, None), place)
}

fn settled_with(
    world: &mut World,
    mocks: &Mocks,
    ids: &str,
    (outcome, why): (Outcome, &str),
    (reply, message): (Option<&str>, Option<&str>),
    place: Place,
) -> Result<String, Failure> {
    closed(
        world,
        mocks,
        ids,
        (outcome, why),
        (reply, message),
        place,
        false,
    )
}

fn closed(
    world: &mut World,
    mocks: &Mocks,
    ids: &str,
    (outcome, why): (Outcome, &str),
    (reply, message): (Option<&str>, Option<&str>),
    place: Place,
    words_missing: bool,
) -> Result<String, Failure> {
    let state_dir = world.state_dir.clone();
    let pr: PrKey = KEY.parse().unwrap();
    let close = Close {
        outcome,
        why,
        reply,
        message,
        place,
        git: &mocks.git,
        words_missing,
    };
    close.settle(&mut world.ctx(NOW), &state_dir, &pr, ids)
}

fn plainly(world: &mut World, ids: &str, outcome: Outcome, why: &str) -> Result<String, Failure> {
    let (mocks, place) = (Mocks::default(), Place::Folder(None));
    settled(world, &mocks, ids, outcome, why, None, place)
}

#[test]
fn settled_fixed_on_a_finding_with_staged_code_is_fixed_locally() {
    let mut world = told("fixed");
    let diff = world.folder.join("f1.diff");
    std::fs::write(&diff, "the fix\n").unwrap();
    let diff = diff.to_str().unwrap();
    let mocks = Mocks::default();
    let place = Place::Diff(diff);
    settled(
        &mut world,
        &mocks,
        "f1",
        Outcome::Fixed,
        "renamed",
        None,
        place,
    )
    .unwrap();
    assert_eq!(world.item_state("f1"), "fixed_locally");
}

#[test]
fn a_folder_with_nothing_staged_is_refused_with_its_words() {
    let mut world = told("nothing-staged");
    let folder = world.folder.join("fix");
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    let there = folder.to_str().unwrap();
    let mut mocks = Mocks::default();
    mocks.git.expect_staged().returning(|_| Ok(false));
    let place = Place::Folder(Some(there));
    let refused = settled(
        &mut world,
        &mocks,
        "f1",
        Outcome::Fixed,
        "renamed",
        None,
        place,
    )
    .unwrap_err();
    let words = format!("nothing is staged in {there}: `git add` the fix first (");
    assert!(refused.line.starts_with(&words), "{}", refused.line);
    assert_eq!(world.item_state("f1"), "open");
}

#[test]
fn a_git_error_when_checking_staged_refuses_settled_fixed() {
    let mut world = told("staged-err");
    let folder = world.folder.join("fix");
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    let there = folder.to_str().unwrap();
    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_staged()
        .returning(|_| Err(prw_core::git::Failed::Said("not a git repo".into())));
    let place = Place::Folder(Some(there));
    let refused = settled(
        &mut world,
        &mocks,
        "f1",
        Outcome::Fixed,
        "renamed",
        None,
        place,
    )
    .unwrap_err();
    assert!(refused.line.contains("not a git repo"), "{}", refused.line);
    assert_eq!(world.item_state("f1"), "open");
}

#[test]
fn settled_no_code_on_a_change_is_done_by_edited_and_never_fixed() {
    let mut world = told("no-code");
    hand(&mut world, "redraft the reply");
    plainly(&mut world, "h1", Outcome::NoCode, "redrafted").unwrap();
    assert_eq!(world.item_state("h1"), "done");
    let events = world.item_events("h1");
    let at = |event: &str| events.iter().position(|e| e == event);
    assert!(at("agree") < at("edited"), "{events:?}");
    assert!(at("agree").is_some(), "{events:?}");
    assert!(!events.iter().any(|e| e == "fixed"), "{events:?}");
}

fn edited_past_the_limit(name: &str) -> World {
    let mut world = told(name);
    let keep = |kind: &str, key: &str, text: &str| {
        prw_store::keep::Keep::on(&world.conn)
            .note_put(kind, key, text)
            .unwrap();
    };
    keep(
        prw_pr::items::DETAIL,
        &format!("{KEY}/f1"),
        r#"{"title": "the description names no test"}"#,
    );
    keep("description_edited", KEY, "edited");
    session_in(&mut world, "running");
    let why = format!("{REREAD_WHY}the world agrees");
    world.enter(Pr::YourCall, &why);
    world
}

#[test]
fn settled_no_code_past_the_limit_closes_the_last_finding_of_a_living_session() {
    let mut world = edited_past_the_limit("no-code-limit");

    plainly(&mut world, "f1", Outcome::NoCode, "").unwrap();

    assert_eq!(world.item_state("f1"), "done");
    assert_eq!(world.state(), Pr::Fixing);
}

#[test]
fn settled_past_the_limit_is_refused_once_you_claimed_the_pr() {
    let mut world = edited_past_the_limit("claimed-limit");
    let before = world.item_state("f1");
    prw_store::keep::Keep::on(&world.conn)
        .note_put(prw_pr::autofix::CLAIMED, KEY, "a terminal")
        .unwrap();

    let why = plainly(&mut world, "f1", Outcome::NoCode, "").unwrap_err();

    assert_eq!(why.line, "held by a terminal, nothing to settle");
    assert_eq!(world.item_state("f1"), before);
    assert_eq!(world.state(), Pr::YourCall);
}

#[test]
fn settled_no_change_leaves_a_change_as_is_and_sends_a_finding_to_the_debate() {
    let mut world = told("no-change");
    hand(&mut world, "rename it");
    plainly(&mut world, "h1", Outcome::NoChange, "the name stays").unwrap();
    assert_eq!(world.item_state("h1"), "left_as_is");
    assert!(world.item_events("h1").iter().any(|e| e == "leave"));
    plainly(&mut world, "f1", Outcome::NoChange, "not needed").unwrap();
    assert_eq!(world.item_state("f1"), "debating");
}

#[test]
fn settled_no_change_on_a_comment_keeps_the_note_and_writes_the_actions_log_line() {
    let mut world = told("comment");
    let (done, lines) =
        log::captured(|| plainly(&mut world, "t-1", Outcome::NoChange, "out of scope"));
    done.unwrap();
    assert_eq!(
        world.said("t-1").as_deref(),
        Some("not changed: out of scope")
    );
    let line = format!("{KEY}: t-1 settled no-change by session:");
    assert!(lines.iter().any(|one| one.starts_with(&line)), "{lines:?}");
}

#[test]
fn settled_not_mine_sets_not_relevant() {
    let mut world = with_f2("not-mine");
    plainly(&mut world, "f2", Outcome::NotMine, "another ticket's").unwrap();
    assert_eq!(world.item_state("f2"), "not_relevant");
    assert_eq!(world.item_state("f1"), "open", "only the one named");
}

#[test]
fn settled_refuses_no_change_and_not_mine_without_a_why() {
    let mut world = told("no-why");
    for outcome in [Outcome::NoChange, Outcome::NotMine] {
        let refused = plainly(&mut world, "f1", outcome, "").unwrap_err();
        assert!(refused.line.contains("say why"), "{}", refused.line);
    }
    assert_eq!(world.item_state("f1"), "open");
}

#[test]
fn settled_all_takes_every_open_item_and_a_list_with_an_unknown_id_closes_nothing() {
    let mut world = with_f2("all");
    assert!(plainly(&mut world, "f1,f9", Outcome::NotMine, "no").is_err());
    assert_eq!(world.item_state("f1"), "open", "f1 waits: f9 is unknown");
    plainly(&mut world, "all", Outcome::NotMine, "another ticket's").unwrap();
    for id in ["f1", "f2"] {
        assert_eq!(world.item_state(id), "not_relevant");
    }
}

#[test]
fn settled_reply_is_for_a_comment_only() {
    let mut world = told("reply");
    let mocks = Mocks::default();
    let place = Place::Folder(None);
    let reply = Some("x");
    assert!(settled(
        &mut world,
        &mocks,
        "f1",
        Outcome::NoChange,
        "why",
        reply,
        place
    )
    .is_err());
    assert_eq!(world.item_state("f1"), "open");
}

const MESSAGE: &str = "Grants return a boolean";

fn worktree(world: &World) -> String {
    let folder = world.folder.join("fix");
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    folder.to_str().unwrap().to_string()
}

fn with_message(world: &mut World, ids: &str, outcome: Outcome) -> Result<String, Failure> {
    let there = worktree(world);
    let mocks = Mocks::default();
    let place = Place::Folder(Some(&there));
    let sent = (outcome, "reworded");
    settled_with(world, &mocks, ids, sent, (None, Some(MESSAGE)), place)
}

#[test]
fn fixed_with_a_message_keeps_it_and_needs_nothing_staged() {
    let mut world = told("message");
    hand(&mut world, "fix the commit message");
    with_message(&mut world, "h1", Outcome::Fixed).unwrap();
    assert_eq!(world.item_state("h1"), "fixed_locally");
    assert_eq!(world.note(STAGED_MESSAGE, KEY).as_deref(), Some(MESSAGE));
}

#[test]
fn a_message_on_a_pr_of_two_commits_is_refused() {
    let picture = Picture {
        commits: 2,
        ..commented()
    };
    let mut world = World::holding("message-two", Pr::Fixing, picture);
    world.found("f1");
    hand(&mut world, "fix the commit message");
    let refused = with_message(&mut world, "h1", Outcome::Fixed).unwrap_err();
    assert!(
        refused.line.contains("fold the commits into one first"),
        "{}",
        refused.line
    );
    assert_eq!(world.note(STAGED_MESSAGE, KEY), None);
    assert_eq!(world.item_state("h1"), "open");
}

#[test]
fn a_message_with_no_change_is_refused() {
    let mut world = told("message-no-change");
    let refused = with_message(&mut world, "f1", Outcome::NoChange).unwrap_err();
    assert!(
        refused.line.contains("--message-file goes with fixed"),
        "{}",
        refused.line
    );
    assert_eq!(world.note(STAGED_MESSAGE, KEY), None);
    assert_eq!(world.item_state("f1"), "open");
}

const PROMISE: &str = "Fixed in the next push. The commit message gets reworded before merge";

fn asking_for_the_commit_message(name: &str) -> World {
    let ask = Thread {
        id: "t-1".into(),
        by: "ann".into(),
        body: "Please fix the commit message".into(),
        ..Thread::default()
    };
    let picture = Picture {
        threads: vec![ask],
        ..picture()
    };
    World::holding(name, Pr::Fixing, picture)
}

fn fixed_in(world: &mut World, staged: bool, reply: &str) -> Result<String, Failure> {
    let there = worktree(world);
    let mut mocks = Mocks::default();
    mocks.git.expect_staged().returning(move |_| Ok(staged));
    let place = Place::Folder(Some(&there));
    let sent = (Outcome::Fixed, "done");
    settled_with(world, &mocks, "t-1", sent, (Some(reply), None), place)
}

fn drafted(world: &World) -> bool {
    keep::Replies::on(&world.conn)
        .draft(KEY, "t-1")
        .unwrap()
        .is_some()
}

#[test]
fn a_reply_that_promises_the_reword_with_nothing_staged_is_refused() {
    let mut world = World::holding("promise", Pr::Fixing, commented());
    let refused = fixed_in(&mut world, false, PROMISE).unwrap_err();
    assert!(refused.line.contains("--message-file"), "{}", refused.line);
    assert!(!drafted(&world));
    assert_eq!(world.said("t-1"), None);
}

#[test]
fn the_same_reply_with_the_message_staged_is_kept() {
    let mut world = asking_for_the_commit_message("promise-staged");
    let there = worktree(&world);
    let mocks = Mocks::default();
    let place = Place::Folder(Some(&there));
    let sent = (Outcome::Fixed, "reworded");
    let message = Some(MESSAGE);
    settled_with(
        &mut world,
        &mocks,
        "t-1",
        sent,
        (Some(PROMISE), message),
        place,
    )
    .unwrap();
    assert!(drafted(&world));
}

#[test]
fn a_reply_that_says_what_is_done_is_kept() {
    let mut world = World::holding("done-reply", Pr::Fixing, commented());
    fixed_in(&mut world, true, "Moved the enum to its own file.").unwrap();
    assert!(drafted(&world));
}

#[test]
fn fixed_on_a_thread_asking_for_the_commit_message_with_no_message_is_refused() {
    let mut world = asking_for_the_commit_message("ask-unmet");
    let refused = fixed_in(&mut world, true, "Moved the enum.").unwrap_err();
    assert!(refused.line.contains("--message-file"), "{}", refused.line);
    assert!(refused.line.contains("t-1"), "{}", refused.line);
    assert!(!drafted(&world));
    assert_eq!(world.said("t-1"), None);
}

#[test]
fn fixed_on_a_message_ask_is_taken_when_the_head_message_moved() {
    let mut world = asking_for_the_commit_message("message-moved");
    keep::Keep::on(&world.conn)
        .note_put(ASK_SEEN, &format!("{KEY}/t-1"), "Old subject")
        .unwrap();
    let there = worktree(&world);
    let mut mocks = Mocks::default();
    mocks
        .git
        .expect_message()
        .withf(|_, rev| rev == "HEAD")
        .returning(|_, _| Ok("New subject".into()));
    let place = Place::Folder(Some(&there));
    let sent = (Outcome::Fixed, "reworded in the head");
    settled_with(&mut world, &mocks, "t-1", sent, (None, None), place).unwrap();
    assert_eq!(
        world.said("t-1").as_deref(),
        Some("fixed: reworded in the head")
    );
}

#[test]
fn settled_with_a_file_path_as_the_reply_is_refused() {
    let mut world = World::holding("settled-path", Pr::Fixing, commented());
    let refused = fixed_in(&mut world, true, "/private/tmp/x/scratchpad/reply-r1.md").unwrap_err();
    assert!(
        refused.line.contains("--reply \"$(cat <file>)\""),
        "{}",
        refused.line
    );
    assert!(!drafted(&world));
    assert_eq!(world.said("t-1"), None);
}

fn session_in(world: &mut World, state: &str) {
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let record = Record {
        kind: prw_core::session::Kind::Fix,
        pr: KEY.into(),
        host: Some(sid.clone()),
        ..Record::new(sid)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    in_state(world, state);
}

fn in_state(world: &World, state: &str) {
    world
        .conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = ?1, event_at = ?2",
                prw_store::store::params![state, prw_types::clock::now()],
            )
        })
        .unwrap();
}

#[test]
fn a_change_handed_to_a_session_at_a_prompt_is_told_once_at_the_check_after_the_prompt() {
    let mut world = told("hand-prompt");
    world.auto_fix();
    session_in(&mut world, "waits_for_approval");
    hand(&mut world, "rename the field");
    let state_dir = world.state_dir.clone();
    let mut mocks = Mocks::default();
    mocks
        .sessions
        .expect_info()
        .returning(|_| Ok(serde_json::json!({})));
    mocks
        .sessions
        .expect_send()
        .times(1)
        .returning(|_, _| Ok(()));
    for _ in 0..2 {
        crate::act::Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir));
        in_state(&world, "idle");
    }
}

#[test]
fn handing_a_change_to_a_waiting_pr_moves_it_to_fixing() {
    let mut reviewed = picture();
    reviewed.reviews.push(prw_pr::picture::Review {
        mine: true,
        head: reviewed.head.clone(),
        ..prw_pr::picture::Review::default()
    });
    let mut world = World::holding("hand-waits", Pr::WaitsForApproval, reviewed);
    hand(&mut world, "fix the typo");
    assert_eq!(world.state(), Pr::Fixing);
}

#[test]
fn ack_matches_numeric_and_c_prefixed_comment_ids() {
    let mut card = commented();
    card.threads[0].comments.push(prw_pr::picture::Say {
        id: 42,
        ..prw_pr::picture::Say::default()
    });
    let mut world = World::holding("ack-comment-id", Pr::Fixing, card);
    crate::items::Items::ack(&mut world.ctx(NOW), KEY, &["42"]).unwrap();
    crate::items::Items::ack(&mut world.ctx(NOW), KEY, &["c42"]).unwrap();
}

#[test]
fn no_change_on_a_change_does_not_skip_its_open_rider_in_all() {
    let mut world = told("no-change-rider");
    hand_for(&mut world, "h1 work", Some("f1"));
    plainly(&mut world, "h1,f1", Outcome::NoChange, "still holds").unwrap();
    assert_eq!(world.item_state("f1"), "debating");
}

#[test]
fn a_change_whose_commands_cannot_be_lent_leaves_the_other_items_settled_too() {
    let mut world = told("settled-unlent");
    hand(&mut world, "h1 work");
    std::fs::write(world.state_dir.join("lent.json"), [0xff, 0xfe]).unwrap();

    let line = plainly(&mut world, "h1,f1", Outcome::NoChange, "still holds").unwrap();

    assert_eq!(world.item_state("f1"), "debating");
    assert!(
        line.contains("the lending of the commands could not be saved"),
        "{line}"
    );
}

#[test]
fn no_change_on_a_check_item_works_with_empty_pr_owner_job() {
    let mut world = World::holding("check-empty-job", Pr::Fixing, commented());
    let job = world.job();
    prw_pr::items::PrItem::of(KEY, "k1")
        .of_kind(Some("check"))
        .advance(
            &mut world.ctx(NOW),
            prw_pr::item::ItemEvent::Found,
            prw_core::table::Who::App,
            &job,
        )
        .unwrap();
    world.enter(Pr::WaitsForApproval, "clear");
    assert_eq!(world.job(), "");
    plainly(&mut world, "k1", Outcome::NoChange, "flaky runner").unwrap();
    assert_eq!(world.said("k1").as_deref(), Some("flaky runner"));
}

#[test]
fn fixed_and_no_code_refuse_closed_items_without_a_door_move() {
    let mut world = told("fixed-closed");
    plainly(&mut world, "f1", Outcome::NotMine, "out of scope").unwrap();
    let before = world.item_events("f1").len();
    let diff = world.folder.join("f1.diff");
    std::fs::write(&diff, "the fix\n").unwrap();
    let diff = diff.to_str().unwrap();
    let err = settled(
        &mut world,
        &Mocks::default(),
        "f1",
        Outcome::Fixed,
        "late",
        None,
        Place::Diff(diff),
    )
    .unwrap_err();
    assert!(err.line.contains("nothing to fix"), "{}", err.line);
    assert_eq!(world.item_events("f1").len(), before);
}

fn fixed_without_words(name: &str, change: impl FnOnce(&mut Picture)) -> Result<String, Failure> {
    let mut seen = Picture {
        mine: true,
        ticket: "ABC-12".parse().ok(),
        ..commented()
    };
    change(&mut seen);
    let mut world = World::holding(name, Pr::Fixing, seen);
    world.found("f1");
    let diff = world.folder.join("f1.diff");
    std::fs::write(&diff, "the fix\n").unwrap();
    closed(
        &mut world,
        &Mocks::default(),
        "f1",
        (Outcome::Fixed, "renamed"),
        (None, None),
        Place::Diff(diff.to_str().unwrap()),
        true,
    )
}

#[test]
fn settled_fixed_on_a_ready_pr_without_words_is_refused() {
    let refused = fixed_without_words("words-owed", |_| {}).unwrap_err();
    assert!(
        refused.line.contains("--words <file>") && refused.line.contains("--words none"),
        "{}",
        refused.line
    );
}

#[test]
fn settled_fixed_on_a_draft_or_a_pr_with_no_ticket_is_not_asked() {
    fixed_without_words("words-draft", |seen| seen.flags.draft = true).unwrap();
    fixed_without_words("words-no-ticket", |seen| seen.ticket = None).unwrap();
}

#[test]
fn a_settle_refused_while_the_sessions_cannot_be_read_says_so() {
    let mut world = World::holding("settle-unread", Pr::ConflictsWithMain, commented());
    world.found("f1");
    TestSessions::damaged_running(&mut world.conn, &"fix-shop-9".parse().unwrap()).unwrap();

    let why = plainly(&mut world, "f1", Outcome::NoChange, "it is right")
        .unwrap_err()
        .line;

    assert!(
        why.starts_with(&format!(
            "no fix job runs on {KEY}: it is Conflicts with main; \
             PR Watch cannot read its sessions right now: "
        )),
        "{why}"
    );
}

fn debating(name: &str) -> World {
    let mut world = with_f2(name);
    plainly(&mut world, "f1,f2", Outcome::NoChange, "not needed").unwrap();
    world
}

fn rounds(world: &World, id: &str) -> Option<String> {
    world.note("rounds", &format!("{KEY}/{id}"))
}

fn hide_rounds(world: &World, id: &str) {
    TestDb::hide_note(&world.conn, "rounds", &format!("{KEY}/{id}")).unwrap();
}

fn show_rounds(world: &World, id: &str) {
    TestDb::show_note(&world.conn, "rounds", &format!("{KEY}/{id}")).unwrap();
}

#[test]
fn a_word_that_stops_half_way_names_the_done_and_the_left_so_no_round_counts_twice() {
    for (name, ids) in [("half-named", "f1,f2"), ("half-all", "all")] {
        let mut world = debating(name);
        hide_rounds(&world, "f2");

        let alone = plainly(&mut world, "f2", Outcome::NoChange, "still not needed").unwrap_err();
        let half = plainly(&mut world, ids, Outcome::NoChange, "still not needed").unwrap_err();

        assert_eq!(
            half.line,
            format!(
                "{}\nDone before it: {KEY}: f1 answered, the review reads it\n\
                 Not done: f2. Say the word again for these only.",
                alone.line
            )
        );
        assert_eq!((half.code, half.store), (alone.code, true));
        assert_eq!(rounds(&world, "f1").as_deref(), Some("1"));

        show_rounds(&world, "f2");
        plainly(&mut world, "f2", Outcome::NoChange, "still not needed").unwrap();
        for id in ["f1", "f2"] {
            assert_eq!(rounds(&world, id).as_deref(), Some("1"), "{id}");
        }
    }
}

#[test]
fn a_word_that_stops_at_its_first_id_says_only_the_reason() {
    let mut world = debating("half-first");
    hide_rounds(&world, "f1");

    let alone = plainly(&mut world, "f1", Outcome::NoChange, "still not needed").unwrap_err();
    let first = plainly(&mut world, "f1,f2", Outcome::NoChange, "still not needed").unwrap_err();

    assert_eq!(first, alone);
    assert!(!alone.line.contains("Done before it"), "{}", alone.line);
    assert_eq!(rounds(&world, "f2").as_deref(), Some("0"));
}

#[test]
fn an_answer_whose_words_cannot_be_kept_counts_no_round() {
    let mut world = debating("half-said");
    TestDb::refuse_updates_of(
        &world.state_dir.db(),
        "serve",
        &format!("note:said:{KEY}/f2"),
        "disk full",
    )
    .unwrap();

    let half = plainly(&mut world, "f1,f2", Outcome::NoChange, "still not needed").unwrap_err();

    assert!(half.line.contains("disk full"), "{}", half.line);
    assert!(half.line.contains("Not done: f2."), "{}", half.line);
    assert_eq!(rounds(&world, "f1").as_deref(), Some("1"));
    assert_eq!(rounds(&world, "f2").as_deref(), Some("0"));
}

#[test]
fn a_word_that_stops_half_way_has_used_the_edit_of_the_id_it_closed() {
    let mut world = with_f2("half-edit");
    for (id, file) in [("f1", ""), ("f2", "src/lib.rs")] {
        prw_pr::items::PrItem::of(KEY, id)
            .set_detail(&world.conn, &serde_json::json!({"file": file}).to_string())
            .unwrap();
    }
    keep::Keep::on(&world.conn)
        .note_put("description_edited", KEY, "1")
        .unwrap();

    let half = plainly(&mut world, "f1,f2", Outcome::NoCode, "edited").unwrap_err();

    assert!(half.line.contains("f2 is about the code"), "{}", half.line);
    assert!(
        half.line.contains(&format!("{KEY}: f1 done\n")),
        "{}",
        half.line
    );
    assert!(!Edited(KEY).is_kept(&world.conn));
}

#[test]
fn a_finding_closed_with_its_change_counts_as_done_when_a_later_id_stops_the_word() {
    let mut world = with_f2("half-rider");
    hand_for(&mut world, "h1 work", Some("f1"));

    let half = plainly(&mut world, "h1,f1,f2", Outcome::NoCode, "redrafted").unwrap_err();

    assert!(
        half.line.contains(&format!(
            "Done before it: {KEY}: h1 done\n{KEY}: f1 closed with h1\nNot done: f2. "
        )),
        "{}",
        half.line
    );
}
