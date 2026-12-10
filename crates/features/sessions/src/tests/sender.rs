use super::*;
use mockall::predicate::eq;
use prw_core::session::ClientError;
use prw_core::sessions::MockSessions;
use prw_store::store;

fn world(name: &str) -> (StateDir, Connection, Record) {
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

    Sender::new(&dir, &sessions)
        .send(&session, "go on")
        .unwrap();
}

#[test]
fn a_story_line_on_file_goes_after_the_text() {
    let (dir, _conn, mut session) = world("story");
    session.key = crate::sessionkey::SessionKey::parse("PRJ-1");
    let story = StoryLine::of(&dir).file("PRJ-1");
    std::fs::create_dir_all(story.parent().unwrap()).unwrap();
    std::fs::write(&story, "orders#167 open\n").unwrap();
    let sessions = hears("go on\n\nYour story's PRs now:\norders#167 open", 1);

    Sender::new(&dir, &sessions)
        .send(&session, "go on")
        .unwrap();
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
