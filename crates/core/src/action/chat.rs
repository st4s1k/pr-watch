//! The words of a chat's session, `prw chat`, `prw sessions <chat>` and `prw ticket-draft`, typed. Each is parsed
//! once, by `Action::parse`. A call in a shape its word does not take parses into its line (`Parsed`). The chat is
//! checked before most of these lines are said, so what names the chat is parsed apart from what it asks.
use super::Parsed;
use crate::wire::{usage, Args};

crate::worded! {
    /// A kind of message a chat's own session shows with `prw chat <id> <kind>`.
    ChatTool {
        Say = "say",
        Ask = "ask",
        Changed = "changed",
        Working = "working",
    }
}

/// `chat <id> <kind> ["<text>"]`: what a session shows in a chat's thread.
#[derive(Debug, PartialEq, Eq)]
pub struct ChatPost<'a> {
    pub chat: &'a str,
    /// A kind that is no tool of a chat is said after the chat and the session are checked.
    pub kind: Parsed<ChatTool>,
    pub text: Option<&'a str>,
}

const POST_USAGE: &str = "usage: prw chat <id> say|ask|changed|working \"<text>\" [--file <path>] [--old <before> --new <after> --undo <token>] [--source <label>=<link>]...";

/// The words after `chat`.
pub(super) fn post<'a>(rest: &'a [&'a str]) -> Parsed<ChatPost<'a>> {
    let (chat, kind, text) = match rest {
        [chat, kind] => (chat, kind, None),
        [chat, kind, text] => (chat, kind, Some(*text)),
        _ => return Err(usage(POST_USAGE)),
    };
    let kind = ChatTool::parse(kind).ok_or_else(|| {
        let tools: Vec<&str> = ChatTool::ALL.iter().map(|tool| tool.as_str()).collect();
        usage(format!(
            "{kind} is not a tool of this chat; its tools: {}",
            tools.join(", ")
        ))
    });
    Ok(ChatPost { chat, kind, text })
}

/// `sessions <chat> ...`: a chat talks to the sessions of its card. What it asks in a wrong shape is said after the
/// chat is checked against the session, so it is parsed apart.
#[derive(Debug, PartialEq, Eq)]
pub struct CardTalk<'a> {
    pub chat: &'a str,
    pub asks: Parsed<TalkWord<'a>>,
}

/// What a chat asks of the sessions of its card.
#[derive(Debug, PartialEq, Eq)]
pub enum TalkWord<'a> {
    List,
    /// `read <who> [--last <n>]`: the newest of a session's history.
    Read {
        who: &'a str,
        last: Option<usize>,
    },
    Tell {
        who: &'a str,
        text: &'a [&'a str],
    },
}

const TALK_USAGE: &str =
    "usage: prw sessions <chat> list | read <who> [--last <n>] | tell <who> \"<text>\"";

/// The words after `sessions <chat>`.
pub(super) fn talk<'a>(chat: &'a str, rest: &'a [&'a str], args: &Args) -> CardTalk<'a> {
    let asks = match rest {
        ["list"] => Ok(TalkWord::List),
        ["read", who] => args
            .flag("--last")
            .map(str::parse)
            .transpose()
            .map(|last| TalkWord::Read { who, last })
            .map_err(|_| usage(TALK_USAGE)),
        ["tell", who, text @ ..] if !text.is_empty() => Ok(TalkWord::Tell { who, text }),
        _ => Err(usage(TALK_USAGE)),
    };
    CardTalk { chat, asks }
}

/// `ticket-draft <chat> ...`: how a chat's session builds its draft. What it asks in a wrong shape is said after the
/// chat is checked, so it is parsed apart.
#[derive(Debug, PartialEq, Eq)]
pub struct TicketDraft<'a> {
    pub chat: &'a str,
    pub asks: Parsed<DraftWord<'a>>,
}

/// What a chat's session does to its draft. A Ticket chat may say only some of these, and it is asked before a
/// shape is refused. So `Body`, `Edit` and `Show` keep their word in a wrong shape, with its line.
#[derive(Debug, PartialEq, Eq)]
pub enum DraftWord<'a> {
    /// `set <field>=<value>...`
    Set(&'a [&'a str]),
    Like(&'a str),
    /// `body "<markdown>"`, or one file: any other count of arguments is its line.
    Body(Parsed<&'a str>),
    /// `edit <KEY>`: more words after the key are the line of `shape`.
    Edit {
        key: &'a str,
        shape: Parsed<()>,
    },
    Needs,
    /// `show`: more words after it are its line.
    Show(Parsed<()>),
}

impl TicketDraft<'_> {
    /// How `ticket-draft` is written. Its owner says it too, for an `edit` whose key is not written as one.
    pub const USAGE: &'static str = "usage: prw ticket-draft <chat> set <field>=<value>... | body \"<markdown, line breaks as \\n>\" | edit <KEY> | needs | like <KEY> | show";
}

/// The words after `ticket-draft`.
pub(super) fn draft<'a>(rest: &'a [&'a str]) -> Parsed<TicketDraft<'a>> {
    let wrong = || usage(TicketDraft::USAGE);
    let [chat, word, rest @ ..] = rest else {
        return Err(wrong());
    };
    let shape = |more: &[&str]| {
        if more.is_empty() {
            Ok(())
        } else {
            Err(wrong())
        }
    };
    let asks = match (*word, rest) {
        ("set", pairs) if !pairs.is_empty() => Ok(DraftWord::Set(pairs)),
        ("like", [key]) => Ok(DraftWord::Like(key)),
        ("body", [text]) => Ok(DraftWord::Body(Ok(text))),
        ("body", _) => Ok(DraftWord::Body(Err(usage(
            "body takes the markdown in one quoted argument, or one file",
        )))),
        ("edit", [key, more @ ..]) => Ok(DraftWord::Edit {
            key,
            shape: shape(more),
        }),
        ("needs", []) => Ok(DraftWord::Needs),
        ("show", more) => Ok(DraftWord::Show(shape(more))),
        _ => Err(wrong()),
    };
    Ok(TicketDraft { chat, asks })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = "0a1b2c3d";

    fn flags(raw: &[&str]) -> Args {
        let raw: Vec<String> = raw.iter().map(|one| one.to_string()).collect();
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
                "plan is not a tool of this chat; its tools: say, ask, changed, working"
            ))
        );
    }

    #[test]
    fn a_post_in_another_count_of_words_parses_into_the_usage_line() {
        for rest in [&[][..], &[CHAT], &[CHAT, "say", "one", "two"]] {
            assert_eq!(post(rest), Err(usage(POST_USAGE)), "{rest:?}");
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
                    asks: Err(usage(TALK_USAGE))
                },
                "{rest:?}"
            );
        }
        // a count that is no number is the same line; only `read` takes the flag
        let many = flags(&["--last", "many"]);
        assert_eq!(
            talk(CHAT, &["read", "story"], &many).asks,
            Err(usage(TALK_USAGE))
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
        let wrong = || usage(TicketDraft::USAGE);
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
            assert_eq!(draft(rest), Err(usage(TicketDraft::USAGE)), "{rest:?}");
        }
        for rest in [
            &[CHAT, "set"][..],
            &[CHAT, "like"],
            &[CHAT, "like", "SHOP-12", "more"],
            &[CHAT, "edit"],
            &[CHAT, "needs", "more"],
            &[CHAT, "create"],
        ] {
            assert_eq!(drafted(rest), Err(usage(TicketDraft::USAGE)), "{rest:?}");
        }
    }
}
