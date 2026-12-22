use prw_answers::queue::{QueueOutcome, Raise};
use prw_window::busyask::BusyQuestion;
use prw_window::minepress::MinePress;
use prw_window::pending::{Control, Heard, Intent, Listed, Pending};
use prw_window::prw::{CardAction, TicketPress};
use prw_window::queue::Way;
use prw_window::queuepress::QueuePress;
use prw_window::reviewnow::Pressed;
use std::sync::mpsc::{self, Receiver, Sender};

type Answer = Result<String, String>;

fn auto_fix(key: &str, on: bool) -> CardAction {
    CardAction::AutoFix {
        key: key.into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(221),
        on,
    }
}

fn rebase(keys: &[&str]) -> CardAction {
    CardAction::Mine {
        key: keys[0].into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(221),
        press: MinePress::Rebase {
            keys: keys.iter().map(std::string::ToString::to_string).collect(),
        },
    }
}

fn press(pending: &mut Pending, action: CardAction) -> Option<Sender<Answer>> {
    let (send, receive): (Sender<Answer>, Receiver<Answer>) = mpsc::channel();
    pending.press(action, |_| Box::new(receive)).then_some(send)
}

#[test]
fn a_press_holds_its_key_until_its_list_is_read() {
    let mut pending = Pending::default();
    let send = press(&mut pending, auto_fix("api#221", true)).expect("sent");
    let key = (Control::AutoFix, "api#221");
    assert_eq!(pending.intent(&key.0, key.1), Some(Intent::On(true)));
    assert!(pending.waits(&key.0, key.1));
    send.send(Ok(String::new())).unwrap();
    assert_eq!(pending.poll().len(), 1);
    assert!(!pending.waits(&key.0, key.1), "answered: not dim");
    assert_eq!(
        pending.intent(&key.0, key.1),
        Some(Intent::On(true)),
        "the old state does not flash back before the list is read"
    );
    pending.listed(Listed::Tickets);
    assert!(pending.intent(&key.0, key.1).is_some(), "another list");
    pending.listed(Listed::MyPrs);
    assert_eq!(pending.intent(&key.0, key.1), None);
}

#[test]
fn a_picked_mark_shows_until_its_list_is_read() {
    let mut pending = Pending::default();
    let mark = CardAction::Mine {
        key: "api#221".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(221),
        press: MinePress::Mark {
            id: "f1".into(),
            mark: "done".into(),
        },
    };
    let control = Control::Word("mark:f1".into());
    let send = press(&mut pending, mark).expect("sent");
    let picked = Some(Intent::Picked("done".into()));
    assert_eq!(pending.intent(&control, "api#221"), picked);
    assert!(pending.waits(&control, "api#221"));
    send.send(Ok(String::new())).unwrap();
    pending.poll();
    assert_eq!(pending.intent(&control, "api#221"), picked);
    pending.listed(Listed::MyPrs);
    assert_eq!(pending.intent(&control, "api#221"), None);
}

#[test]
fn an_answer_clears_the_mark() {
    let mut pending = Pending::default();
    let send = press(&mut pending, rebase(&["api#221"])).expect("sent");
    assert!(pending.take_fresh(), "the next frame draws it at once");
    assert!(!pending.take_fresh());
    assert!(pending.is_waiting());
    send.send(Ok("Rebased".into())).unwrap();
    let ended = pending.poll();
    assert_eq!(ended[0].result, Ok(Heard::Words("Rebased".into())));
    assert!(!pending.is_waiting());
    assert!(!pending.waits(&Control::Rebase, "api#221"));
}

#[test]
fn a_failure_clears_it_and_keeps_the_reason() {
    let mut pending = Pending::default();
    let send = press(&mut pending, rebase(&["api#221"])).expect("sent");
    send.send(Err("push refused".into())).unwrap();
    pending.poll();
    assert_eq!(pending.intent(&Control::Rebase, "api#221"), None);
    assert!(!pending.waits(&Control::Rebase, "api#221"));
    assert_eq!(
        pending.reason(&Control::Rebase, "api#221"),
        Some("push refused")
    );
    press(&mut pending, rebase(&["api#221"])).expect("pressed again");
    assert_eq!(pending.reason(&Control::Rebase, "api#221"), None);
}

#[test]
fn a_dropped_sender_is_a_failure() {
    let mut pending = Pending::default();
    drop(press(&mut pending, auto_fix("api#221", true)));
    let ended = pending.poll();
    assert!(ended[0].result.is_err());
    assert!(pending.reason(&Control::AutoFix, "api#221").is_some());
}

#[test]
fn a_second_press_of_a_key_is_refused() {
    let mut pending = Pending::default();
    let _first = press(&mut pending, auto_fix("api#221", true)).expect("sent");
    assert!(press(&mut pending, auto_fix("api#221", false)).is_none());
    assert_eq!(
        pending.intent(&Control::AutoFix, "api#221"),
        Some(Intent::On(true)),
        "the first press stands"
    );
}

#[test]
fn two_keys_do_not_touch() {
    let mut pending = Pending::default();
    let one = press(&mut pending, auto_fix("api#221", true)).expect("sent");
    let _two = press(&mut pending, auto_fix("api#214", true)).expect("another target");
    let _repo = press(
        &mut pending,
        CardAction::RepoAutoReview {
            repo: "api".into(),
            on: true,
        },
    )
    .expect("another control");
    one.send(Err("no".into())).unwrap();
    pending.poll();
    assert!(pending.waits(&Control::AutoFix, "api#214"));
    assert!(pending.waits(&Control::RepoAutoReview, "api"));
    assert_eq!(pending.reason(&Control::AutoFix, "api#214"), None);
}

#[test]
fn rebase_all_holds_each_pr() {
    let mut pending = Pending::default();
    let _send = press(&mut pending, rebase(&["api#221", "api#214"])).expect("sent");
    for key in ["api#221", "api#214"] {
        assert_eq!(
            pending.intent(&Control::Rebase, key),
            Some(Intent::Words("Rebasing\u{2026}"))
        );
    }
    assert!(press(&mut pending, rebase(&["api#214"])).is_none());
    assert!(press(&mut pending, rebase(&["api#300"])).is_some());
}

#[test]
fn a_failure_marks_fresh() {
    let mut pending = Pending::default();
    let _send = press(&mut pending, rebase(&["api#221"])).expect("sent");
    assert!(pending.take_fresh());
    assert!(!pending.take_fresh());
    pending.fail(
        &[(Control::Rebase, "api#221".into())],
        "cannot reach GitHub",
    );
    assert!(pending.take_fresh());
}

#[test]
fn a_reason_stays_for_the_list_after_the_press_and_goes_with_the_next() {
    let mut pending = Pending::default();
    let send = press(&mut pending, auto_fix("api#221", true)).expect("sent");
    send.send(Err("no".into())).unwrap();
    pending.poll();
    pending.listed(Listed::MyPrs);
    assert_eq!(pending.reason(&Control::AutoFix, "api#221"), Some("no"));
    pending.listed(Listed::MyPrs);
    assert_eq!(pending.reason(&Control::AutoFix, "api#221"), None);
}

#[test]
fn a_new_ask_clears_the_old_reason() {
    let mut pending = Pending::default();
    pending.fail(&[(Control::Rebase, "api#221".into())], "push refused");
    pending.clear_reasons(&Control::Rebase, &["api#221".to_string()]);
    assert_eq!(pending.reason(&Control::Rebase, "api#221"), None);
}

#[test]
fn rebase_all_with_one_refused_marks_only_that_pr() {
    let mut pending = Pending::default();
    let send = press(&mut pending, rebase(&["api#221", "api#214"])).expect("sent");
    send.send(Ok("Rebased api #221; api #214: push refused".into()))
        .unwrap();
    pending.poll();
    assert_eq!(pending.reason(&Control::Rebase, "api#221"), None);
    assert_eq!(
        pending.reason(&Control::Rebase, "api#214"),
        Some("api #214: push refused")
    );
    assert_eq!(pending.intent(&Control::Rebase, "api#214"), None);
    assert!(pending.intent(&Control::Rebase, "api#221").is_some());
}

fn holds_until_listed(
    action: CardAction,
    control: &Control,
    target: &str,
    words: &'static str,
    list: Listed,
) {
    let mut pending = Pending::default();
    let send = press(&mut pending, action).expect("sent");
    send.send(Ok(String::new())).unwrap();
    pending.poll();
    pending.listed(Listed::MyPrs);
    assert_eq!(
        pending.intent(control, target),
        Some(Intent::Words(words)),
        "My PRs does not clear it"
    );
    pending.listed(list);
    assert_eq!(pending.intent(control, target), None);
}

#[test]
fn a_review_press_holds_until_pr_reviews_is_read() {
    let approve = CardAction::Approve {
        key: "api#220".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(220),
        head: "5baf4e2".into(),
    };
    holds_until_listed(
        approve,
        &Control::Review("approve".into()),
        "api#220",
        "Approving\u{2026}",
        Listed::Reviews,
    );
}

#[test]
fn a_session_press_holds_until_sessions_is_read() {
    let end = CardAction::Session {
        id: "s1".into(),
        repo: None,
        pr: None,
        key: String::new(),
        word: "review-close".into(),
    };
    holds_until_listed(
        end,
        &Control::Session("review-close".into()),
        "s1",
        "Ending\u{2026}",
        Listed::Sessions,
    );
}

fn ticket_press(key: &str, press: TicketPress) -> CardAction {
    CardAction::Ticket {
        key: key.into(),
        version: Some(prw_types::StateVersion::new(11)),
        press,
    }
}

#[test]
fn a_ticket_press_holds_until_my_tickets_is_read() {
    holds_until_listed(
        ticket_press("API-203", TicketPress::Unclaim),
        &Control::Ticket("unclaim".into()),
        "API-203",
        "Claiming\u{2026}",
        Listed::Tickets,
    );
}

#[test]
fn a_tickets_stop_holds_on_my_prs_until_my_prs_is_read() {
    let mut pending = Pending::default();
    let send = press(&mut pending, ticket_press("API-12", TicketPress::Stop)).expect("sent");
    send.send(Ok(String::new())).unwrap();
    pending.poll();
    let on_my_tickets = Control::Ticket("stop".into());
    let on_my_prs = Control::Word("ticket-stop".into());
    pending.listed(Listed::Tickets);
    assert_eq!(pending.intent(&on_my_tickets, "API-12"), None);
    assert_eq!(
        pending.intent(&on_my_prs, "API-12"),
        Some(Intent::Words("Stopping\u{2026}"))
    );
    pending.listed(Listed::MyPrs);
    assert_eq!(pending.intent(&on_my_prs, "API-12"), None);
}

#[test]
fn a_review_press_holds_in_each_list_until_that_list_is_read() {
    let mut pending = Pending::default();
    let pause = CardAction::Press {
        key: "web#77".into(),
        repo: "web".into(),
        number: prw_types::PrNumber::new(77),
        word: "review-pause".into(),
        auto: false,
        ask: prw_types::AskFor::Full,
    };
    let send = press(&mut pending, pause).expect("sent");
    send.send(Ok(String::new())).unwrap();
    pending.poll();
    let word = Control::Word("review-pause".into());
    let review = Control::Review("review-pause".into());
    let queue = Control::Queue("review-pause".into());
    let holds = |pending: &Pending| {
        [&word, &review, &queue].map(|control| pending.intent(control, "web#77").is_some())
    };
    assert_eq!(holds(&pending), [true, true, true]);
    pending.listed(Listed::MyPrs);
    assert_eq!(holds(&pending), [false, true, true]);
    pending.listed(Listed::Reviews);
    assert_eq!(holds(&pending), [false, false, true]);
    pending.listed(Listed::Queue);
    assert_eq!(holds(&pending), [false, false, false]);
}

fn review_now() -> CardAction {
    CardAction::ReviewNow {
        key: "api#212".into(),
        repo: "api".into(),
        number: prw_types::PrNumber::new(212),
        auto: false,
        ask: prw_types::AskFor::Full,
    }
}

#[test]
fn review_now_holds_its_key_and_says_queuing() {
    let mut pending = Pending::default();
    let _first = press(&mut pending, review_now()).expect("sent");
    let control = Control::Review("review-now".into());
    assert_eq!(
        pending.intent(&control, "api#212"),
        Some(Intent::Words("Queuing\u{2026}"))
    );
    assert!(pending.waits(&control, "api#212"));
    assert!(press(&mut pending, review_now()).is_none());
}

#[test]
fn a_busy_answer_comes_back_whole() {
    let mut pending = Pending::default();
    let (send, receive) = mpsc::channel::<Result<Pressed, String>>();
    assert!(pending.press(review_now(), |_| Box::new(receive)));
    let question = BusyQuestion {
        key: "api#212".into(),
        title: "All 2 PR-review workers are busy".into(),
        ..BusyQuestion::default()
    };
    send.send(Ok(Pressed {
        message: "api #212: waits at the front".into(),
        busy: Some(question.clone()),
    }))
    .unwrap();
    assert_eq!(
        pending.poll()[0].result,
        Ok(Heard::Busy(Box::new(question)))
    );
}

fn press_queue(
    pending: &mut Pending,
    press: QueuePress,
) -> Option<Sender<Result<QueueOutcome, String>>> {
    let (send, receive) = mpsc::channel::<Result<QueueOutcome, String>>();
    let action = CardAction::Queue { press };
    pending.press(action, |_| Box::new(receive)).then_some(send)
}

fn workers(n: u32) -> QueuePress {
    QueuePress::Workers {
        queue: "prs".into(),
        n,
        ack: false,
    }
}

#[test]
fn a_move_holds_the_order_and_its_row() {
    let mut pending = Pending::default();
    let order = QueuePress::Order {
        key: "web#79".into(),
        way: Way::Down,
    };
    press_queue(&mut pending, order).expect("sent");
    let row = Control::Queue("move".into());
    assert_eq!(
        pending.intent(&row, "web#79"),
        Some(Intent::Words("Moving\u{2026}"))
    );
    assert!(pending.waits(&Control::Queue("order".into()), "order"));
    assert!(
        press_queue(&mut pending, QueuePress::Reset).is_none(),
        "one order goes out at a time"
    );
}

#[test]
fn a_workers_press_holds_its_new_count() {
    let mut pending = Pending::default();
    press_queue(&mut pending, workers(3)).expect("sent");
    assert_eq!(
        pending.intent(&Control::Queue("workers".into()), "prs"),
        Some(Intent::Picked("3".into()))
    );
}

#[test]
fn a_raise_question_lands_as_raise() {
    let mut pending = Pending::default();
    let send = press_queue(&mut pending, workers(3)).expect("sent");
    send.send(Ok(QueueOutcome::Raise(Raise {
        queue: "prs".into(),
        n: 3,
        ..Raise::default()
    })))
    .unwrap();
    let ended = pending.poll();
    let Ok(Heard::Raise(ask)) = &ended[0].result else {
        panic!("not a raise question: {:?}", ended[0].result);
    };
    assert_eq!((ask.queue.as_str(), ask.n), ("prs", 3));
}
