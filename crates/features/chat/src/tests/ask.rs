use super::*;
use prw_sessions::lane::Direct;

#[test]
fn a_told_session_has_ten_minutes_to_answer() {
    assert!(!Ask::unanswered(1000, 1000 + NO_ANSWER - 1));
    assert!(Ask::unanswered(1000, 1000 + NO_ANSWER));
}

mod tell {
    use super::*;
    use crate::world::{hears, refuses, World, NOW};
    use prw_core::sessions::MockSessions;

    const STORY: &str = "PRJ-1-plan";

    fn state_of(w: &World, session: &str) -> String {
        w.conn
            .rx()
            .query_row(
                "SELECT group_concat(state) FROM chat_asks WHERE session = ?1",
                [session],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn a_tell_to_an_idle_session_that_answers_is_sent_once_with_how_to_reply() {
        let mut w = World::new("ask-idle");
        let story = w.session(STORY, "plan", "idle");
        let id = w.chat.id.clone();
        let sessions = hears(
            STORY,
            &format!(
                "[chat {id} · ask 1] Check the flag (reply with: ticket-workflow chat {id} ask"
            ),
            1,
        );

        let line = Ask::tell(
            &Sender::new(&w.state_dir, &sessions),
            &mut w.conn,
            &w.chat,
            &story,
            "Check the flag",
            NOW,
        );

        assert_eq!(line.unwrap(), format!("Queued for {STORY}"));
        assert_eq!(state_of(&w, STORY), "sent");
        assert_eq!(w.record(STORY).state, "working");
    }

    #[test]
    fn a_tell_to_a_working_session_waits_and_goes_once_when_it_is_idle() {
        let mut w = World::new("ask-working");
        let story = w.session(STORY, "plan", "working");

        let line = Ask::tell(
            &Sender::new(&w.state_dir, &MockSessions::new()),
            &mut w.conn,
            &w.chat,
            &story,
            "Check the flag",
            NOW,
        );
        assert_eq!(line.unwrap(), format!("Queued for {STORY}"));
        assert_eq!(state_of(&w, STORY), "queued");
        w.conn
            .write(|tx| tx.exec("UPDATE sessions SET state = 'idle' WHERE id = ?1", [STORY]))
            .unwrap();
        Ask::deliver_queued_in(
            &Sender::new(&w.state_dir, &hears(STORY, "Check the flag", 1)),
            &Direct::on(&mut w.conn),
            NOW + 60,
            |_| Some(()),
        );
        Ask::deliver_queued_in(
            &Sender::new(&w.state_dir, &MockSessions::new()),
            &Direct::on(&mut w.conn),
            NOW + 120,
            |_| Some(()),
        );

        assert_eq!(state_of(&w, STORY), "sent");
    }

    #[test]
    fn a_session_that_cannot_answer_hears_it_at_once_and_nothing_waits() {
        for (name, kind, state) in [
            ("conf-9", "conflict", "idle"),
            ("check-9", "check", "idle"),
            ("watch-9", "watch", "idle"),
            ("PRJ-1-mine", "mine", "working"),
        ] {
            let mut w = World::new(&format!("ask-{name}"));
            let told = w.session(name, kind, state);
            let id = w.chat.id.clone();
            let sessions = hears(
                name,
                &format!("[chat {id}] Pull first (no reply is expected)"),
                1,
            );

            let line = Ask::tell(
                &Sender::new(&w.state_dir, &sessions),
                &mut w.conn,
                &w.chat,
                &told,
                "Pull first",
                NOW,
            );

            assert_eq!(
                line.unwrap(),
                format!("Sent to {name}; it cannot answer here")
            );
            assert_eq!(state_of(&w, name), "replied", "{name}");
        }
    }

    #[test]
    fn a_session_that_waits_for_your_approval_gets_nothing_and_the_chat_says_so() {
        let mut w = World::new("ask-prompt");
        let story = w.session(STORY, "plan", "waits_for_approval");

        let line = Ask::tell(
            &Sender::new(&w.state_dir, &MockSessions::new()),
            &mut w.conn,
            &w.chat,
            &story,
            "Second thing",
            NOW,
        );

        assert_eq!(
            line.unwrap(),
            format!("{STORY} waits for your approval in its window; your message is sent once you answered")
        );
        assert_eq!(
            w.said("status"),
            [format!(
                "{STORY} waits for your approval in its window; it is sent once you answered"
            )]
        );
    }

    #[test]
    fn a_send_that_fails_puts_the_ask_back_as_it_was() {
        let mut w = World::new("ask-fails");
        let story = w.session(STORY, "plan", "idle");

        let line = Ask::tell(
            &Sender::new(&w.state_dir, &refuses(STORY)),
            &mut w.conn,
            &w.chat,
            &story,
            "Check the flag",
            NOW,
        );

        assert!(line.is_err());
        let open = Ask::open(&w.conn, &w.chat.id, STORY).unwrap();
        assert_eq!((open.state.as_str(), open.at), ("queued", NOW));
        assert_eq!(w.record(STORY).state, "idle");
    }

    #[test]
    fn an_answer_to_an_ended_session_closes_its_ask() {
        let mut w = World::new("ask-ended");
        w.session(STORY, "plan", "ended");
        let asked = Ask {
            chat: w.chat.id.clone(),
            session: STORY.into(),
            n: 1,
            at: NOW,
            text: "Which flag?".into(),
            state: "asked".into(),
        };

        let answered = asked.answer(
            &Sender::new(&w.state_dir, &MockSessions::new()),
            &mut w.conn,
            &w.chat,
            "The void flag",
            NOW,
        );

        assert!(answered.is_none());
        assert!(Ask::open(&w.conn, &w.chat.id, STORY).is_none());
    }
}

mod at_a_prompt {
    use super::*;
    use crate::world::{World, NOW};
    use prw_core::sessions::MockSessions;

    const STORY: &str = "PRJ-1-plan";

    fn state_of(w: &World) -> String {
        w.conn
            .rx()
            .query_row(
                "SELECT group_concat(state) FROM chat_asks WHERE session = ?1",
                [STORY],
                |row| row.get(0),
            )
            .unwrap()
    }

    #[test]
    fn an_ask_on_a_session_at_a_prompt_stays_queued_and_goes_once_after_the_prompt() {
        let mut w = World::new("ask-prompt");
        let story = w.session(STORY, "plan", "waits_for_approval");
        let silent = MockSessions::new();

        let line = Ask::tell(
            &Sender::new(&w.state_dir, &silent),
            &mut w.conn,
            &w.chat,
            &story,
            "Check the flag",
            NOW,
        );
        assert!(line.unwrap().contains("sent once you answered"));
        assert_eq!(state_of(&w), "queued");
        w.conn
            .write(|tx| tx.exec("UPDATE sessions SET state = 'idle' WHERE id = ?1", [STORY]))
            .unwrap();
        let hears = crate::world::hears(STORY, "Check the flag", 1);
        Ask::deliver_queued_in(
            &Sender::new(&w.state_dir, &hears),
            &Direct::on(&mut w.conn),
            NOW + 60,
            |_| Some(()),
        );
        Ask::deliver_queued_in(
            &Sender::new(&w.state_dir, &silent),
            &Direct::on(&mut w.conn),
            NOW + 120,
            |_| Some(()),
        );

        assert_eq!(state_of(&w), "sent");
    }
}
