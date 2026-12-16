use super::*;
use prw_types::binary::Binary;

const CHAT: &str = "0a1b2c3d";

fn flags(raw: &[&str]) -> Args {
    let raw: Vec<String> = raw.iter().map(std::string::ToString::to_string).collect();
    Args::parse(&raw).expect("the flags")
}

fn drafted<'a>(rest: &'a [&'a str]) -> Parsed<DraftWord<'a>> {
    draft(rest).expect("a chat and a word").asks
}

#[test]
fn a_post_parses_into_its_chat_its_tool_and_its_text() {
    assert_eq!(
        post(&[CHAT, "say", "done\\nnext"]),
        Ok(ChatPost {
            chat: CHAT,
            kind: Ok(ChatTool::Say),
            text: Some("done\\nnext")
        })
    );
    assert_eq!(
        post(&[CHAT, "working"]),
        Ok(ChatPost {
            chat: CHAT,
            kind: Ok(ChatTool::Working),
            text: None
        })
    );
}

#[test]
fn a_kind_that_is_no_tool_keeps_its_chat_and_names_the_tools() {
    let said = post(&[CHAT, "plan", "the plan"]).expect("a chat and a kind");
    assert_eq!(said.chat, CHAT);
    assert_eq!(
        said.kind,
        Err(usage(
            "plan is not a tool of this chat; its tools: say, ask, changed, working, widget"
        ))
    );
}

#[test]
fn a_widget_post_parses_with_its_line_and_with_none() {
    let line = r#"{"version":"1.0","deleteSurface":{"surfaceId":"draft"}}"#;
    assert_eq!(
        post(&[CHAT, "widget", line]),
        Ok(ChatPost {
            chat: CHAT,
            kind: Ok(ChatTool::Widget),
            text: Some(line)
        })
    );
    assert_eq!(
        post(&[CHAT, "widget"]),
        Ok(ChatPost {
            chat: CHAT,
            kind: Ok(ChatTool::Widget),
            text: None
        })
    );
}

#[test]
fn a_post_in_another_count_of_words_parses_into_the_usage_line() {
    for rest in [&[][..], &[CHAT], &[CHAT, "say", "one", "two"]] {
        assert_eq!(post(rest), Err(usage(Binary::said(POST_USAGE))), "{rest:?}");
    }
}

#[test]
fn a_word_to_the_sessions_of_a_card_parses_into_what_it_asks() {
    let none = flags(&[]);
    assert_eq!(talk(CHAT, &["list"], &none).asks, Ok(TalkWord::List));
    assert_eq!(
        talk(CHAT, &["read", "story"], &none).asks,
        Ok(TalkWord::Read {
            who: "story",
            last: None
        })
    );
    assert_eq!(
        talk(CHAT, &["read", "story"], &flags(&["--last", "5"])).asks,
        Ok(TalkWord::Read {
            who: "story",
            last: Some(5)
        })
    );
    assert_eq!(
        talk(CHAT, &["tell", "story", "go", "on"], &none),
        CardTalk {
            chat: CHAT,
            asks: Ok(TalkWord::Tell {
                who: "story",
                text: &["go", "on"]
            })
        }
    );
}

#[test]
fn a_wrong_word_to_the_sessions_keeps_its_chat_and_parses_into_the_usage_line() {
    let none = flags(&[]);
    for rest in [
        &[][..],
        &["list", "more"],
        &["read"],
        &["tell", "story"],
        &["stop", "story"],
    ] {
        assert_eq!(
            talk(CHAT, rest, &none),
            CardTalk {
                chat: CHAT,
                asks: Err(usage(Binary::said(TALK_USAGE)))
            },
            "{rest:?}"
        );
    }
    let many = flags(&["--last", "many"]);
    assert_eq!(
        talk(CHAT, &["read", "story"], &many).asks,
        Err(usage(Binary::said(TALK_USAGE)))
    );
    assert_eq!(talk(CHAT, &["list"], &many).asks, Ok(TalkWord::List));
}

#[test]
fn a_word_of_the_draft_parses_into_its_chat_and_what_it_asks() {
    assert_eq!(
        draft(&[CHAT, "set", "summary=One", "type=Bug"]),
        Ok(TicketDraft {
            chat: CHAT,
            asks: Ok(DraftWord::Set(&["summary=One", "type=Bug"]))
        })
    );
    assert_eq!(
        drafted(&[CHAT, "like", "SHOP-12"]),
        Ok(DraftWord::Like("SHOP-12"))
    );
    assert_eq!(
        drafted(&[CHAT, "body", "# One"]),
        Ok(DraftWord::Body(Ok("# One")))
    );
    assert_eq!(
        drafted(&[CHAT, "edit", "SHOP-12"]),
        Ok(DraftWord::Edit {
            key: "SHOP-12",
            shape: Ok(())
        })
    );
    assert_eq!(drafted(&[CHAT, "needs"]), Ok(DraftWord::Needs));
    assert_eq!(drafted(&[CHAT, "show"]), Ok(DraftWord::Show(Ok(()))));
}

#[test]
fn a_draft_word_a_ticket_chat_is_asked_about_first_keeps_its_word_in_a_wrong_shape() {
    let wrong = || usage(Binary::said(TicketDraft::USAGE));
    assert_eq!(
        drafted(&[CHAT, "edit", "SHOP-12", "more"]),
        Ok(DraftWord::Edit {
            key: "SHOP-12",
            shape: Err(wrong())
        })
    );
    assert_eq!(
        drafted(&[CHAT, "show", "more"]),
        Ok(DraftWord::Show(Err(wrong())))
    );
    for rest in [&[CHAT, "body"][..], &[CHAT, "body", "one", "two"]] {
        assert_eq!(
            drafted(rest),
            Ok(DraftWord::Body(Err(usage(
                "body takes the markdown in one quoted argument, or one file"
            )))),
            "{rest:?}"
        );
    }
}

#[test]
fn any_other_shape_of_the_draft_parses_into_the_usage_line() {
    for rest in [&[][..], &[CHAT]] {
        assert_eq!(
            draft(rest),
            Err(usage(Binary::said(TicketDraft::USAGE))),
            "{rest:?}"
        );
    }
    for rest in [
        &[CHAT, "set"][..],
        &[CHAT, "like"],
        &[CHAT, "like", "SHOP-12", "more"],
        &[CHAT, "edit"],
        &[CHAT, "needs", "more"],
    ] {
        assert_eq!(
            drafted(rest),
            Err(usage(Binary::said(TicketDraft::USAGE))),
            "{rest:?}"
        );
    }
}

#[test]
fn create_create_anyway_and_update_parse_and_a_longer_shape_is_the_usage_line() {
    assert_eq!(
        drafted(&[CHAT, "create"]),
        Ok(DraftWord::Create { anyway: false })
    );
    assert_eq!(
        drafted(&[CHAT, "create", "anyway"]),
        Ok(DraftWord::Create { anyway: true })
    );
    assert_eq!(drafted(&[CHAT, "update"]), Ok(DraftWord::Update));
    assert_eq!(drafted(&[CHAT, "discard"]), Ok(DraftWord::Discard));
    for rest in [
        &[CHAT, "create", "now"][..],
        &[CHAT, "create", "anyway", "more"],
        &[CHAT, "update", "SHOP-12"],
        &[CHAT, "discard", "now"],
    ] {
        assert_eq!(
            drafted(rest),
            Err(usage(Binary::said(TicketDraft::USAGE))),
            "{rest:?}"
        );
    }
    assert!(TicketDraft::USAGE.ends_with("| create [anyway] | update | discard"));
}
