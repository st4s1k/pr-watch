use super::*;
use crate::sessionworld::PR_UNREAD;

const HEAD: &str = "abc1230";
const PICTURE_UNREAD: &str = PR_UNREAD[1];

fn picture(w: &World, mine: bool) -> Picture {
    let picture = Picture {
        key: KEY.into(),
        head: HEAD.parse().ok(),
        mine,
        ..Picture::default()
    };
    w.picture(&picture);
    picture
}

fn says_it_cannot_read(said: &Said) {
    assert!(!said.ok, "{}", said.message);
    assert!(
        said.message.contains("cannot read what it stored"),
        "{}",
        said.message
    );
}

fn stopped_note(w: &World) -> Option<StoppedNote> {
    keep::Keep::on(&w.conn)
        .note_get(REVIEW_STOPPED, KEY)
        .unwrap()
        .map(|raw| serde_json::from_str(&raw).unwrap())
}

#[test]
fn a_stopped_review_waits_for_its_pr_to_be_read_and_then_resumes_its_conversation() {
    let mut w = World::new("unread-resume-stopped");
    setup_stopped(&mut w);
    w.pr_unread("UPDATE states SET state = 'ready_to_merge' WHERE tbl = 'pr' AND key = ?1");
    w.pr_unread(PICTURE_UNREAD);
    let said = pressed(&mut w, "resume");
    says_it_cannot_read(&said);
    assert_eq!(state(&mut w).as_deref(), Some("ended"));
    assert_eq!(stopped_note(&w).unwrap().head, HEAD);

    picture(&w, false);
    w.sessions
        .expect_start()
        .withf(|_, _, _, command| {
            command
                .windows(2)
                .any(|pair| pair == ["--resume", "claude-abc"])
        })
        .times(1)
        .returning(|_, _, _, _| Ok(()));
    let said = pressed(&mut w, "resume");
    assert!(said.ok, "{}", said.message);
    assert!(
        said.message.ends_with(": resumed in the same conversation"),
        "{}",
        said.message
    );
}

#[test]
fn your_stop_of_a_queued_review_holds_the_head_its_queue_entry_knows() {
    for mine in [false, true] {
        let mut w = World::new("unread-stop-queued");
        w.watched();
        w.queued();
        Entry::seen(&picture(&w, mine), NOW)
            .put(&mut w.conn, KEY)
            .unwrap();
        w.pr_unread(PICTURE_UNREAD);
        let said = pressed(&mut w, "stop");
        assert!(said.ok, "{}", said.message);
        assert_eq!(state(&mut w).as_deref(), Some("ended"));
        assert!(Stops::waits(&w.conn, KEY, HEAD).unwrap(), "mine: {mine}");
        assert_eq!(stopped_note(&w).is_none(), mine, "mine: {mine}");
    }
}

#[test]
fn your_stop_of_a_review_you_asked_for_holds_its_head() {
    let mut w = World::new("unread-stop-asked");
    w.watched();
    w.opened();
    w.other_runs();
    let said = pressed(&mut w, "now");
    assert!(said.ok, "{}", said.message);
    assert_eq!(state(&mut w).as_deref(), Some("queued"));
    w.pr_unread(PICTURE_UNREAD);
    let said = pressed(&mut w, "stop");
    assert!(said.ok, "{}", said.message);
    assert!(Stops::waits(&w.conn, KEY, HEAD).unwrap());
}

#[test]
fn review_now_queues_nothing_for_a_pr_it_cannot_read() {
    for sql in PR_UNREAD {
        let mut w = World::new("unread-now");
        w.watched();
        w.opened();
        w.pr_unread(sql);
        let said = pressed(&mut w, "now");
        assert!(!said.ok, "{sql}: {}", said.message);
        assert!(
            !said.message.contains("is not an open PR"),
            "{sql}: {}",
            said.message
        );
        if sql == PICTURE_UNREAD {
            says_it_cannot_read(&said);
        }
        assert_eq!(state(&mut w), None, "{sql}");
        assert!(Entry::get(&w.conn, KEY).unwrap().is_none(), "{sql}");
    }
}

#[test]
fn a_review_pauses_and_goes_on_while_its_pr_cannot_be_read() {
    for sql in PR_UNREAD {
        let mut w = World::new("unread-pause");
        w.watched();
        w.running(ID);
        w.live(ID, Kind::Review, "working", NOW - 60);
        w.pr_unread(sql);
        escaped(&mut w);
        let said = pressed(&mut w, "pause");
        assert!(said.ok, "{sql}: {}", said.message);
        assert_eq!(state(&mut w).as_deref(), Some("paused"), "{sql}");

        w.sessions.checkpoint();
        sent(&mut w, "continue");
        let said = pressed(&mut w, "resume");
        assert!(said.ok, "{sql}: {}", said.message);
        assert_eq!(state(&mut w).as_deref(), Some("running"), "{sql}");
    }
}

#[test]
fn a_teammates_draft_is_still_refused() {
    let mut w = World::new("read-draft");
    w.watched();
    w.running(ID);
    let mut draft = picture(&w, false);
    draft.flags.draft = true;
    w.picture(&draft);
    for word in ["pause", "resume", "now"] {
        refused(&pressed(&mut w, word), "is a draft: nothing to review yet");
    }
}

#[test]
fn auto_review_is_not_switched_for_a_pr_that_cannot_be_read() {
    let mut w = World::new("unread-auto-off");
    w.watched();
    w.queued();
    w.pr_unread(PICTURE_UNREAD);
    says_it_cannot_read(&pressed(&mut w, "auto-off"));
    assert_eq!(state(&mut w).as_deref(), Some("queued"));
    assert_eq!(
        keep::Keep::on(&w.conn).switch(KEY, PrAuto::SWITCH).unwrap(),
        None
    );
}

#[test]
fn a_stopped_review_stays_stopped_when_no_worker_is_free_and_its_pr_cannot_be_read() {
    let mut w = World::new("unread-resume-busy");
    setup_stopped(&mut w);
    Settings::put(&w.state_dir(), &["auto_review", "at_once", "prs"], json!(1)).unwrap();
    w.other_runs();
    w.pr_unread(PICTURE_UNREAD);
    says_it_cannot_read(&pressed(&mut w, "resume"));
    assert_eq!(state(&mut w).as_deref(), Some("ended"));
    assert_eq!(stopped_note(&w).unwrap().head, HEAD);
}
