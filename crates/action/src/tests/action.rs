use super::*;

fn parsed<'a>(words: &'a [&'a str]) -> Option<Action<'a>> {
    Action::parse(words, &Args::parse(&[]).expect("no flags"))
}

fn call(word: Word) -> (&'static [&'static str], &'static [&'static str]) {
    match word {
        Word::Version
        | Word::Db
        | Word::Paths
        | Word::Tables
        | Word::Check
        | Word::Errors
        | Word::Health
        | Word::Daily
        | Word::Serve
        | Word::Quit
        | Word::Status
        | Word::Run
        | Word::Shutdown
        | Word::PowerOn
        | Word::Reopen
        | Word::Cards
        | Word::Sessions
        | Word::SessionStart
        | Word::MacWaits
        | Word::WaitBuild
        | Word::Tickets
        | Word::Claims
        | Word::NotifyTest
        | Word::Rules
        | Word::Install
        | Word::Uninstall
        | Word::Window
        | Word::Libfile => (&[], &[]),
        Word::Events => (&[], &["--follow"]),
        Word::Logs => (&["rotate"], &[]),
        Word::Guard => (&["words", "fix"], &[]),
        Word::Writing => (&["check", "notes.md"], &[]),
        Word::Report | Word::Host | Word::Attach | Word::Screen | Word::Config => (&["one"], &[]),
        Word::PrEdit | Word::PrComment | Word::PrCreate => (&["orders#7"], &[]),
        Word::PrBase => (&["orders#7", "main"], &[]),
        Word::CommentEdit | Word::CommentDelete => (&["orders", "123"], &[]),
        Word::Send => (&["0a1b2c3d", "go on"], &[]),
        Word::Event => (&["0a1b2c3d", "stop"], &[]),
        Word::Checkout
        | Word::CheckoutKeep
        | Word::CheckoutThrow
        | Word::FixesStaged
        | Word::CheckStaged
        | Word::ConflictsSolved
        | Word::Open
        | Word::Ack
        | Word::Claim
        | Word::Unclaim
        | Word::PostReplies
        | Word::Waiting
        | Word::Threads
        | Word::Resolve
        | Word::NotMine
        | Word::Comment
        | Word::ChangeDone
        | Word::ReviewNow
        | Word::ReviewMine
        | Word::ReviewStop
        | Word::Wait
        | Word::Unwait
        | Word::Switches
        | Word::ErrorsAck => (&["orders", "7"], &[]),
        Word::PrStaged
        | Word::Ask
        | Word::Question
        | Word::TicketNeeded
        | Word::TicketNeededDone
        | Word::TicketReopen
        | Word::TicketStart
        | Word::ClaimTicket
        | Word::UnclaimTicket => (&["SHOP-12"], &[]),
        Word::Step | Word::Unask | Word::Repo | Word::Yield => (&["SHOP-12", "one"], &[]),
        Word::Decision => (&["SHOP-12", "the decision"], &[]),
        Word::Decided => (&["SHOP-12", "3", "the note"], &[]),
        Word::Review => (&["claim", "orders", "7"], &[]),
        Word::Watch => (&["log", "0a1b2c3d"], &[]),
        Word::Update => (&["check"], &[]),
        Word::State => (&["list"], &[]),
        Word::Jira => (&["login"], &[]),
        Word::ConflictsCall | Word::Change | Word::Now | Word::CheckCall => {
            (&["orders", "7", "the words"], &[])
        }
        Word::MergeAfter => (&["orders", "7", "PRJ-9"], &[]),
        Word::Settled | Word::YourCall | Word::NetFailed => {
            (&["orders", "7", "12", "the words"], &[])
        }
        Word::QueueOrder => (&["orders#7", "orders#8"], &[]),
        Word::Reply => (&["orders", "7", "12", "done"], &[]),
        Word::Switch => (&["orders#7", "auto-fix", "on"], &[]),
        Word::Press => (&["pr-push", "orders", "7"], &[]),
        Word::Read => (&["refs", "status"], &[]),
        Word::AutoReviewHours => (&["08:00", "19:00"], &[]),
        Word::Chat => (&["0a1b2c3d", "say", "the words"], &[]),
        Word::TicketDraft => (&["0a1b2c3d", "show"], &[]),
        Word::GitCredential => (&["get"], &[]),
    }
}

fn wrong<'a>(action: &'a Action) -> Option<&'a Failure> {
    match action {
        Action::Checkout(pr)
        | Action::CheckoutKeep(pr)
        | Action::CheckoutThrow(pr)
        | Action::FixesStaged(pr)
        | Action::PrEdit(pr)
        | Action::PrComment { pr, .. }
        | Action::Reply { pr, .. }
        | Action::ReplyDrop { pr, .. } => pr.as_ref().err(),
        Action::Conflict(said) => said.as_ref().err(),
        Action::Fix(Ok(Fix::Now(doing))) => doing.as_ref().err(),
        Action::Fix(said) => said.as_ref().err(),
        Action::ReviewQueue(said) => said.as_ref().err(),
        Action::Merge(said) => said.as_ref().err(),
        Action::Review(Ok(Pass::OnPr {
            step: Ok(PassMove::Plan(said)),
            ..
        })) => said.as_ref().err(),
        Action::Review(Ok(Pass::OnPr { step, .. })) => step.as_ref().err(),
        Action::Review(said) => said.as_ref().err(),
        Action::Ticket(Ok(Ticket::Wrong { how, .. })) => Some(how),
        Action::Ticket(said) => said.as_ref().err(),
        Action::Watch(Ok(Watch { asks, .. })) => asks.as_ref().err(),
        Action::Watch(said) => said.as_ref().err(),
        Action::Update(said) => said.as_ref().err(),
        Action::State(said) => said.as_ref().err(),
        Action::Flow(said) => said.as_ref().err(),
        Action::Jira(said) => said.as_ref().err(),
        Action::ReadRefs(said) => said.as_ref().err(),
        Action::AutoReviewHours(said) => said.as_ref().err(),
        Action::Button(said) => said.as_ref().err(),
        Action::TicketButton(said) => said.as_ref().err(),
        Action::Chat(Ok(ChatPost { kind, .. })) => kind.as_ref().err(),
        Action::Chat(said) => said.as_ref().err(),
        Action::ChatSessions(CardTalk { asks, .. }) => asks.as_ref().err(),
        Action::TicketDraft(Ok(TicketDraft { asks, .. })) => match asks {
            Ok(DraftWord::Body(text)) => text.as_ref().err(),
            Ok(DraftWord::Edit { shape, .. } | DraftWord::Show(shape)) => shape.as_ref().err(),
            Ok(
                DraftWord::Set(_)
                | DraftWord::Like(_)
                | DraftWord::Needs
                | DraftWord::Create { .. }
                | DraftWord::Update
                | DraftWord::Discard,
            ) => None,
            Err(how) => Some(how),
        },
        Action::TicketDraft(said) => said.as_ref().err(),
        _ => None,
    }
}

#[test]
fn every_word_parses_into_an_action_and_no_two_share_a_text() {
    for word in Word::ALL {
        assert_eq!(Word::parse(word.as_str()), Some(*word));
        let (rest, flags) = call(*word);
        let mut words = vec![word.as_str()];
        words.extend(rest);
        let flags: Vec<String> = flags.iter().map(std::string::ToString::to_string).collect();
        let action = Action::parse(&words, &Args::parse(&flags).expect("the flags"));
        assert_eq!(action.is_some(), *word != Word::Libfile, "prw {word}");
        let line = action.as_ref().and_then(wrong);
        assert_eq!(line, None, "prw {word} {rest:?}");
    }
}

#[test]
fn a_call_parses_once_into_its_action_and_a_shape_no_action_takes_into_none() {
    assert_eq!(parsed(&["version"]), Some(Action::Version));
    assert_eq!(parsed(&["version", "more"]), None);
    assert_eq!(
        parsed(&["logs", "open", "prw"]),
        Some(Action::LogsOpen("prw"))
    );
    assert_eq!(
        parsed(&["power-on"]),
        Some(Action::Press(LoopButton::PowerOn))
    );
    assert_eq!(
        parsed(&["check-staged", "orders", "7"]),
        Some(Action::FixesStaged(Ok(PrKey::new(
            "orders".parse().unwrap(),
            prw_types::PrNumber::new(7)
        ))))
    );
    assert_eq!(
        parsed(&["sessions", "0a1b2c3d", "list"]),
        Some(Action::ChatSessions(CardTalk {
            chat: "0a1b2c3d",
            asks: Ok(TalkWord::List)
        }))
    );
    assert_eq!(
        parsed(&["not-mine", "orders", "7"]),
        Some(Action::Fix(Ok(Fix::Gone(Word::NotMine))))
    );

    assert_eq!(
        parsed(&["read", "prs"]),
        Some(Action::Read(Some(Read::Prs {
            which: None,
            state: None,
            search: None
        })))
    );
    assert_eq!(parsed(&["read", "cards"]), Some(Action::Read(None)));
    assert_eq!(parsed(&["read"]), Some(Action::Read(None)));

    assert_eq!(
        parsed(&["window"]),
        Some(Action::Window {
            app: false,
            relaunched: None
        })
    );
    assert_eq!(
        parsed(&["window", "icon", "AppIcon.icns"]),
        Some(Action::WindowIcon {
            path: "AppIcon.icns",
            size: None,
        })
    );
    let with_size = Args::parse(&[
        "window".into(),
        "icon".into(),
        "icon.png".into(),
        "--size".into(),
        "512".into(),
    ])
    .expect("valid --size flag");
    assert_eq!(
        Action::parse(&with_size.words(), &with_size),
        Some(Action::WindowIcon {
            path: "icon.png",
            size: Some(512),
        })
    );
    let bad_size = Args::parse(&[
        "window".into(),
        "icon".into(),
        "icon.png".into(),
        "--size".into(),
        "big".into(),
    ])
    .expect("flag parses");
    assert_eq!(Action::parse(&bad_size.words(), &bad_size), None);
    assert_eq!(parsed(&["window", "icon"]), None);

    assert_eq!(parsed(&["auto-fix-on"]), None);
    assert_eq!(parsed(&[]), None);
}

#[test]
fn the_window_runs_as_the_app_and_says_how_it_was_opened_again() {
    let args = |flags: &[&str]| {
        let flags: Vec<String> = flags.iter().map(std::string::ToString::to_string).collect();
        Args::parse(&flags).expect("flags")
    };
    let window = |flags: &[&str]| {
        let args = args(flags);
        Action::parse(&["window"], &args).map(|action| match action {
            Action::Window { app, relaunched } => (app, relaunched),
            other => panic!("not the window: {other:?}"),
        })
    };
    assert_eq!(window(&["--app"]), Some((true, None)));
    assert_eq!(
        window(&["--app", "--relaunched", "shown"]),
        Some((true, Some(prw_types::window::Window::Shown)))
    );
    assert_eq!(
        window(&["--relaunched", "hidden"]),
        Some((false, Some(prw_types::window::Window::Hidden)))
    );
    assert_eq!(window(&["--relaunched", "sideways"]), None);
}

#[test]
fn the_notification_word_takes_one_json_text() {
    assert_eq!(
        parsed(&["window", "notify", r#"{"title":"T"}"#]),
        Some(Action::WindowNotify(r#"{"title":"T"}"#))
    );
    assert_eq!(parsed(&["window", "notify"]), None);
}

#[test]
fn press_is_a_word_of_prw() {
    assert_eq!(
        parsed(&["press", "pr-push", "orders", "7"]),
        Some(Action::Button(Ok(Button::Fix(FixButton::Push(
            PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7))
        )))))
    );
    assert!(matches!(parsed(&["press"]), Some(Action::Button(Err(_)))));
}

#[test]
fn press_takes_a_ticket_word() {
    assert_eq!(
        parsed(&["press", "build", "PRJ-1"]),
        Some(Action::TicketButton(Ok(TicketButton::Build("PRJ-1"))))
    );
}

#[test]
fn review_now_takes_auto() {
    let words = ["review-now", "orders", "7"];
    let pr = prw_types::prkey::PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(7));
    for (flags, auto) in [(vec![], false), (vec!["--auto".to_string()], true)] {
        let args = Args::parse(&flags).expect("the flags");
        assert_eq!(
            Action::parse(&words, &args),
            Some(Action::ReviewQueue(Ok(ReviewQueue::Now {
                pr: pr.clone(),
                auto
            })))
        );
    }
}

#[test]
fn logs_spans_is_a_word_of_prw() {
    assert_eq!(parsed(&["logs", "spans"]), Some(Action::LogsSpans));
    assert_eq!(parsed(&["logs", "spans", "more"]), None);
}

#[test]
fn facts_is_a_flag_of_jira_text_and_leaves_the_keys_alone() {
    let said = Args::parse(&["jira".into(), "text".into(), "all".into(), "--facts".into()])
        .expect("the flags");
    assert!(said.has("--facts"));
    assert_eq!(said.words(), vec!["jira", "text", "all"]);
}
