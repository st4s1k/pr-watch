use super::*;
use mockall::predicate::eq;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_store::store;
use prw_store::testhelp::TestDb;

fn world(name: &str) -> (StateDir, Db, Record) {
    let dir = StateDir::new(
        std::env::temp_dir().join(format!("prw-sender-{}-{name}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&*dir);
    std::fs::create_dir_all(&*dir).unwrap();
    let conn = store::open(&dir.db()).unwrap();
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    let session = Record {
        host: Some(sid.clone()),
        pr: "orders#167".into(),
        ..Record::new(sid)
    };
    (dir, conn, session)
}

fn hears(text: &'static str, times: usize) -> MockSessions {
    let mut sessions = MockSessions::new();
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    sessions
        .expect_send()
        .with(eq(sid), eq(text))
        .times(times)
        .returning(|_, _| Ok(()));
    sessions
}

#[test]
fn a_text_goes_to_the_sessions_host_once_with_its_words() {
    let (dir, _conn, session) = world("send");
    let sessions = hears("go on", 1);

    let sent = Sender::new(&dir, &sessions).send(&session, "go on");

    assert_eq!(sent.unwrap(), Sent::Typed);
}

#[test]
fn a_story_line_on_file_goes_after_the_text() {
    let (dir, _conn, mut session) = world("story");
    session.key = crate::sessionkey::SessionKey::parse("PRJ-1");
    let story = StoryLine::of(&dir).file("PRJ-1");
    std::fs::create_dir_all(story.parent().unwrap()).unwrap();
    std::fs::write(&story, "orders#167 open\n").unwrap();
    let sessions = hears("go on\n\nYour story's PRs now:\norders#167 open", 1);

    let sent = Sender::new(&dir, &sessions).send(&session, "go on");

    assert_eq!(sent.unwrap(), Sent::Typed);
}

#[test]
fn once_tells_a_heard_list_once_and_not_again_at_the_next_run() {
    let (dir, mut conn, session) = world("once");
    let sessions = hears("fix c1", 1);
    let sender = Sender::new(&dir, &sessions);

    let first = sender.once(&mut conn, 10, &session, "orders#167", "c1", "fix c1");
    let again = sender.once(&mut conn, 20, &session, "orders#167", "c1", "fix c1");

    assert!(first.unwrap());
    assert!(!again.unwrap());
}

#[test]
fn a_stopped_tell_sends_nothing() {
    let (dir, mut conn, session) = world("stopped");
    Tell::of(session.id.as_str(), "orders#167")
        .stop(&mut conn)
        .unwrap();
    let sessions = hears("fix c1", 0);

    let sent =
        Sender::new(&dir, &sessions).once(&mut conn, 10, &session, "orders#167", "c1", "fix c1");

    assert!(!sent.unwrap());
}

#[test]
fn a_send_that_fails_keeps_no_mark_so_the_next_run_tells_again() {
    let (dir, mut conn, session) = world("failed");
    let mut sessions = MockSessions::new();
    let mut answers = vec![
        Ok(()),
        Err(ClientError::NotRunning("fix-orders-167".into())),
    ];
    let sid: prw_types::SessionId = "fix-orders-167".parse().unwrap();
    sessions
        .expect_send()
        .with(eq(sid), eq("fix c1"))
        .times(2)
        .returning(move |_, _| answers.pop().unwrap());
    let sender = Sender::new(&dir, &sessions);

    let failed = sender.once(&mut conn, 10, &session, "orders#167", "c1", "fix c1");
    let again = sender.once(&mut conn, 20, &session, "orders#167", "c1", "fix c1");

    assert!(failed.is_err());
    assert!(again.unwrap());
}

#[test]
fn a_session_waiting_on_a_person_is_not_told_open_findings_again() {
    let (dir, mut conn, mut session) = world("waiting");
    session.line = crate::record::Line {
        waits: "the pod names".into(),
        on: "the user".into(),
        ..Default::default()
    };
    let sessions = hears("fix c1", 0);

    let sent =
        Sender::new(&dir, &sessions).once(&mut conn, 10, &session, "orders#167", "c1", "fix c1");

    assert!(!sent.unwrap());
}

#[test]
fn a_session_at_a_permission_prompt_is_told_only_after_the_prompt() {
    let (dir, mut conn, mut session) = world("prompt");
    let mut sessions = MockSessions::new();
    sessions.expect_send().returning(|_, _| Ok(()));
    let sender = Sender::new(&dir, &sessions);

    session.state = "waits_for_approval".into();
    session.event = "approval".into();
    let at_the_prompt = sender.once(&mut conn, 10, &session, "orders#167", "c1", "fix c1");
    session.state = "idle".into();
    session.event = "stop".into();
    let after = sender.once(&mut conn, 20, &session, "orders#167", "c1", "fix c1");

    assert!(
        !at_the_prompt.unwrap(),
        "the text and its Enter went into the open prompt"
    );
    assert!(after.unwrap(), "told once the prompt is gone");
}

#[test]
fn send_and_plain_at_a_prompt_type_nothing_and_say_not_now() {
    let (dir, _conn, mut session) = world("both");
    session.state = "waits_for_approval".into();
    let sessions = hears("go on", 0);
    let sender = Sender::new(&dir, &sessions);

    assert_eq!(
        sender.send(&session, "go on").unwrap(),
        Sent::NotNow(Wait::Approval)
    );
    assert_eq!(
        sender.plain(&session, "go on").unwrap(),
        Sent::NotNow(Wait::Approval)
    );
}

#[test]
fn send_and_plain_type_in_every_other_state() {
    for state in ["starting", "working", "idle"] {
        let (dir, _conn, mut session) = world(&format!("state-{state}"));
        session.state = state.into();
        let sessions = hears("go on", 2);
        let sender = Sender::new(&dir, &sessions);

        assert_eq!(sender.send(&session, "go on").unwrap(), Sent::Typed);
        assert_eq!(sender.plain(&session, "go on").unwrap(), Sent::Typed);
    }
}

#[test]
fn a_host_is_told_only_when_its_record_does_not_wait_for_approval() {
    let (dir, mut conn, session) = world("host");
    Record::claim(&mut conn, &session, false).unwrap();
    let sid = session.id.clone();
    let sessions = hears("go on", 1);
    let sender = Sender::new(&dir, &sessions);
    Record::set_state(&mut conn, &sid, crate::Session::WaitsForApproval).unwrap();

    let held = sender.to_host(&session.id, "go on");
    Record::set_state(&mut conn, &session.id, crate::Session::Idle).unwrap();
    let after = sender.to_host(&session.id, "go on");

    assert_eq!(held.unwrap(), Sent::NotNow(Wait::Approval));
    assert_eq!(after.unwrap(), Sent::Typed);
}

const OPENING: &str = "Your task comes in the next message. Use no tool before it. If no message follows, answer \"ready\" and stop.";

fn agy_world(name: &str, task: &str) -> (StateDir, Db, Record) {
    let (dir, mut conn, mut session) = world(name);
    session.cli = prw_core::cli::Cli::Agy;
    Record::claim(&mut conn, &session, false).unwrap();
    Record::set_first(&mut conn, &session.id, task).unwrap();
    let session = kept(&conn);
    (dir, conn, session)
}

fn kept(conn: &Db) -> Record {
    Record::get(conn, &"fix-orders-167".parse().unwrap())
        .unwrap()
        .unwrap()
}

fn prompt_hook(dir: &StateDir) -> String {
    let (sessions, programs) = (MockSessions::new(), prw_core::programs::MockPrograms::new());
    crate::event::Event::of(dir, &sessions, &programs, "fix-orders-167")
        .apply("prompt", r#"{"conversationId": "conv-1"}"#)
        .unwrap()
}

#[test]
fn nothing_is_typed_into_an_agy_session_before_its_hook_took_the_task() {
    let (dir, conn, session) = agy_world("unheard", "fix orders#167");
    let silent = hears("go on", 0);
    let sender = Sender::new(&dir, &silent);

    for sent in [
        sender.send(&session, "go on").unwrap(),
        sender.plain(&session, "go on").unwrap(),
        sender.to_host(&session.id, "go on").unwrap(),
    ] {
        assert_eq!(sent, Sent::NotNow(Wait::Start));
    }
    assert_eq!(kept(&conn).first, "fix orders#167");

    assert!(prompt_hook(&dir).contains("fix orders#167"));
    let heard = hears("go on", 3);
    let sender = Sender::new(&dir, &heard);
    assert_eq!(sender.send(&session, "go on").unwrap(), Sent::Typed);
    assert_eq!(sender.plain(&session, "go on").unwrap(), Sent::Typed);
    assert_eq!(sender.to_host(&session.id, "go on").unwrap(), Sent::Typed);
}

#[test]
fn the_first_message_to_an_agy_session_without_a_task_becomes_its_task() {
    let (dir, conn, session) = agy_world("wordless", "");
    let sessions = hears(OPENING, 1);
    let sender = Sender::new(&dir, &sessions);

    let first = sender.to_host(&session.id, "Add the gift flag").unwrap();
    let second = sender.to_host(&session.id, "And its test").unwrap();

    assert_eq!((first, second), (Sent::Typed, Sent::NotNow(Wait::Start)));
    assert_eq!(kept(&conn).first, "Add the gift flag");
    let handed: serde_json::Value = serde_json::from_str(&prompt_hook(&dir)).unwrap();
    assert_eq!(
        handed,
        serde_json::json!({"injectSteps": [{"userMessage": "Add the gift flag"}]})
    );
}

fn replies(mut answers: Vec<Result<(), ClientError>>) -> impl Sessions {
    let mut sessions = MockSessions::new();
    sessions
        .expect_send()
        .times(answers.len())
        .returning(move |_, _| answers.pop().unwrap());
    sessions
}

#[test]
fn a_first_message_whose_opening_line_was_not_typed_is_not_kept() {
    let (dir, conn, session) = agy_world("wordless-failed", "");
    let sessions = replies(vec![Err(ClientError::NotRunning(session.id.to_string()))]);

    let sent = Sender::new(&dir, &sessions).send(&session, "Add the gift flag");

    assert!(sent.is_err());
    assert_eq!(kept(&conn).first, "");
}

#[test]
fn each_wait_says_its_own_words() {
    for (wait, said) in [
        (
            Wait::Approval,
            "fix-1 waits for your approval in its window; it is sent once you answered",
        ),
        (
            Wait::Start,
            "fix-1 is still starting; it is sent once it is ready",
        ),
        (
            Wait::Ended,
            "fix-1 has ended; it is sent when it runs again",
        ),
        (
            Wait::Unread,
            "fix-1 has a record PR Watch cannot read right now; it is sent once it can be read",
        ),
    ] {
        assert_eq!(format!("fix-1 {wait}; it is sent {}", wait.until()), said);
    }
}

#[test]
fn a_session_started_again_hears_what_is_new_though_its_last_run_waited_on_a_person() {
    use crate::record::{Claim, Line};
    let (dir, mut conn, mut session) = world("again");
    session.kind = prw_core::session::Kind::Fix;
    assert!(matches!(
        Record::claim(&mut conn, &session, true).unwrap(),
        Claim::Placed(_)
    ));
    let line = Line {
        doing: "reading the logs".into(),
        waits: "the pod names".into(),
        on: "the user".into(),
        at: 10,
    };
    Record::set_line(&mut conn, &session.id, &line).unwrap();
    Record::set_state(&mut conn, &session.id, crate::Session::Ended).unwrap();

    session.began = 100;
    assert!(matches!(
        Record::claim(&mut conn, &session, true).unwrap(),
        Claim::Resumed(_)
    ));
    let again = Record::get(&conn, &session.id).unwrap().unwrap();
    let mut sessions = MockSessions::new();
    sessions.expect_send().returning(|_, _| Ok(()));
    let told =
        Sender::new(&dir, &sessions).once(&mut conn, 110, &again, "orders#167", "c2", "fix c2");

    assert!(
        told.unwrap(),
        "the new finding is kept back by the last run's line: {:?}",
        again.line
    );
}

fn run_of(conn: &mut Db, session: &Record, began: i64) -> Record {
    let run = Record {
        since: began,
        began,
        ..session.clone()
    };
    Record::claim(conn, &run, true).unwrap();
    kept(conn)
}

#[test]
fn a_message_read_for_a_sessions_old_run_is_not_typed_into_its_new_run() {
    let (dir, mut conn, session) = world("old-run");
    let old = run_of(&mut conn, &session, 100);
    Record::set_state(&mut conn, &old.id, crate::Session::Ended).unwrap();
    let new = run_of(&mut conn, &session, 200);
    assert_eq!((old.began, new.began), (100, 200));
    let sessions = hears("your pass is over", 0);
    let sender = Sender::new(&dir, &sessions);

    for sent in [
        sender.send(&old, "your pass is over").unwrap(),
        sender.plain(&old, "your pass is over").unwrap(),
    ] {
        assert_eq!(sent, Sent::NotNow(Wait::Start));
    }
}

#[test]
fn a_message_read_for_the_run_on_file_is_typed_once() {
    let (dir, mut conn, session) = world("same-run");
    let run = run_of(&mut conn, &session, 100);
    let sessions = hears("go on", 1);

    let sent = Sender::new(&dir, &sessions).plain(&run, "go on");

    assert_eq!(sent.unwrap(), Sent::Typed);
}

#[test]
fn a_message_read_while_the_session_ran_is_not_typed_after_it_ended() {
    let (dir, mut conn, session) = world("ended-run");
    let live = run_of(&mut conn, &session, 100);
    Record::set_state(&mut conn, &live.id, crate::Session::Ended).unwrap();
    let sessions = hears("go on", 0);
    let sender = Sender::new(&dir, &sessions);

    assert_eq!(
        sender.plain(&live, "go on").unwrap(),
        Sent::NotNow(Wait::Ended)
    );
}

#[test]
fn a_message_read_for_an_ended_run_says_ended_when_the_next_run_ended_too() {
    let (dir, mut conn, session) = world("ended-twice");
    run_of(&mut conn, &session, 100);
    Record::set_state(&mut conn, &session.id, crate::Session::Ended).unwrap();
    let old = kept(&conn);
    run_of(&mut conn, &session, 200);
    Record::set_state(&mut conn, &session.id, crate::Session::Ended).unwrap();
    let new = kept(&conn);
    assert_eq!((old.state.as_str(), old.began), ("ended", 100));
    assert_eq!((new.state.as_str(), new.began), ("ended", 200));
    let sessions = hears("go on", 0);

    let sent = Sender::new(&dir, &sessions).send(&old, "go on");

    assert_eq!(sent.unwrap(), Sent::NotNow(Wait::Ended));
}

#[test]
fn a_session_that_ended_before_it_took_its_task_says_ended_and_keeps_the_task() {
    let (dir, mut conn, session) = agy_world("ended-unheard", "fix orders#167");
    Record::set_state(&mut conn, &session.id, crate::Session::Ended).unwrap();
    let ended = kept(&conn);
    let sessions = hears("go on", 0);
    let sender = Sender::new(&dir, &sessions);

    assert_eq!(
        [
            sender.to_host(&ended.id, "go on").unwrap(),
            sender.plain(&ended, "go on").unwrap(),
        ],
        [Sent::NotNow(Wait::Ended); 2]
    );
    assert_eq!(kept(&conn).first, "fix orders#167");
}

fn unread(sent: impl FnOnce() -> Result<Sent, Error>, why: &str) {
    let (sent, lines) = prw_core::log::captured(sent);

    assert_eq!(sent.unwrap(), Sent::NotNow(Wait::Unread));
    assert!(
        lines
            .iter()
            .any(|line| line.contains("fix-orders-167") && line.contains(why)),
        "{lines:?}"
    );
}

#[test]
fn a_message_waits_when_the_sessions_record_cannot_be_read() {
    let (dir, mut conn, session) = world("unread");
    let live = run_of(&mut conn, &session, 100);
    TestDb::rename_table(&dir.db(), "sessions", "sessions_gone").unwrap();
    let sessions = hears("go on", 0);
    let sender = Sender::new(&dir, &sessions);

    unread(|| sender.plain(&live, "go on"), "no such table: sessions");
}

#[test]
fn a_message_waits_when_the_database_cannot_be_opened() {
    let (dir, mut conn, session) = world("unopened");
    let live = run_of(&mut conn, &session, 100);
    TestDb::set_schema(&dir.db(), store::SCHEMA + 1).unwrap();
    let sessions = hears("go on", 0);
    let sender = Sender::new(&dir, &sessions);

    unread(|| sender.plain(&live, "go on"), "pr-watch.db is at schema");
}

#[test]
fn a_first_message_that_cannot_be_kept_waits_and_is_not_still_starting() {
    let (dir, conn, session) = agy_world("wordless-unkept", "");
    TestDb::refuse_updates(&dir.db(), "sessions", "the disk is full").unwrap();
    let sessions = hears(OPENING, 0);
    let sender = Sender::new(&dir, &sessions);

    unread(
        || Ok(sender.to_host(&session.id, "Add the gift flag")?),
        "the disk is full",
    );
    assert_eq!(kept(&conn).first, "");
}

#[test]
fn a_first_message_the_record_does_not_take_waits_for_the_start() {
    let (dir, _conn, mut session) = world("wordless-untaken");
    session.cli = prw_core::cli::Cli::Agy;
    let sessions = hears(OPENING, 0);

    let sent = Sender::new(&dir, &sessions).plain(&session, "Add the gift flag");

    assert_eq!(sent.unwrap(), Sent::NotNow(Wait::Start));
}

#[test]
fn a_stop_that_cannot_be_read_sends_nothing_and_still_stops_after() {
    let (dir, mut conn, session) = world("stop-unread");
    Tell::of(session.id.as_str(), "orders#167")
        .stop(&mut conn)
        .unwrap();
    let sessions = hears("fix c1", 0);
    let sender = Sender::new(&dir, &sessions);

    TestDb::hide_note(&conn, "tellstopped", "orders#167").unwrap();
    let unread = sender.once(&mut conn, 10, &session, "orders#167", "c1", "fix c1");
    TestDb::show_note(&conn, "tellstopped", "orders#167").unwrap();
    let after = sender.once(&mut conn, 20, &session, "orders#167", "c1", "fix c1");

    assert!(unread.is_err());
    assert!(!after.unwrap());
}

#[test]
fn story_line_keeps_traversal_fallback_keys_inside_tickets_dir() {
    let dir = StateDir::new(prw_types::fresh_dir("prw-story-contain"));
    let tickets = dir.tickets();
    let story = StoryLine::of(&dir);
    for bad in ["..", ".", "../../etc/passwd", "/abs", "a/b", "a\\b", ""] {
        let file = story.file(bad);
        let parent = file.parent().unwrap();
        assert_eq!(parent.parent(), Some(tickets.as_path()), "{bad}: {file:?}");
        assert!(
            !parent
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
            "{bad}: {file:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&*dir);
}

#[test]
fn send_preserves_client_permission_denied_and_distinguishes_other_errors() {
    let (dir, _conn, session) = world("permission-denied");
    let sessions = replies(vec![
        Err(ClientError::NotRunning(session.id.to_string())),
        Err(ClientError::Session {
            id: session.id.to_string(),
            why: std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer"),
        }),
        Err(ClientError::Session {
            id: session.id.to_string(),
            why: std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Operation not permitted",
            ),
        }),
    ]);
    let sender = Sender::new(&dir, &sessions);

    assert!(sender
        .send(&session, "go on")
        .unwrap_err()
        .permission_denied());
    assert!(!sender
        .send(&session, "go on")
        .unwrap_err()
        .permission_denied());
    assert!(!sender
        .send(&session, "go on")
        .unwrap_err()
        .permission_denied());
}
